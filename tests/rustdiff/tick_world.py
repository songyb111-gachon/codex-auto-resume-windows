"""T0: exercise real scalar source observations inside one product Engine.tick on both engines.

Each world begins with two already-waiting recoveries. The first projection is
returned by the real reader, then a deterministic mutation happens before the
second projection. Collection and dispatch continue on the same Engine and
LocalSource. No real backend is invoked. The corpus records each engine's own
ordered observations, journal effects and final records, including differences.
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
if str(ROOT / "tests") not in sys.path:
    sys.path.insert(0, str(ROOT / "tests"))
from rustdiff import bench_reference as bench

SCENARIOS = ("generation", "replacement", "column", "table", "split", "owner", "growth", "pause", "retry", "cancel",
             "retry-usage", "pause-after-failures", "cancel-after-failures", "retry-usage-after-failures")
CORPUS = bench.HERE / "baseline" / "t0-changing-world.json"

WORLD_SCRIPT = r'''
import sqlite3, shutil

scenario = sys.argv[5]
wal = "--wal" in sys.argv[6:]
if wal:
    start_writers()
action = scenario.removesuffix("-after-failures")
late = action != scenario
fixture = json.loads((folder / "fixture.json").read_text(encoding="utf-8"))
first, second = sorted(fixture["threads"])
store = Store(folder / "state", clock=lambda: CLOCK)
backend = Backend(fixture["threads"])
trace = []
failure = []
applied = []
events_before = len(store.events(limit=500))
split_id = "0a1b2c3d-0000-7000-8000-00000000000a"


def sql(path, statement, params=()):
    db = (writers.get(path) or hold(path)) if wal else sqlite3.connect(path)
    try:
        db.execute(statement, params)
        db.commit()
    finally:
        if not wal:
            db.close()


def change():
    home = folder / "codex-home"
    history = home / "thread_history_1.sqlite"
    state = home / "state_5.sqlite"
    rollout = home / "sessions" / f"rollout-{second}.jsonl"
    if action in ("generation", "replacement"):
        next_path = home / ("thread_history_2.sqlite" if action == "generation" else "replacement.sqlite")
        if wal and writers[history].execute("PRAGMA wal_checkpoint(TRUNCATE)").fetchone()[0]:
            raise RuntimeError("fixture checkpoint busy")
        shutil.copyfile(history, next_path)
        sql(next_path, "UPDATE thread_history_projection_state SET next_rollout_byte_offset=-1 WHERE thread_id=?", (second,))
        sql(next_path, "UPDATE thread_turns SET status='completed' WHERE thread_id=?", (second,))
        if action == "replacement":
            if wal:
                writers.pop(history).close()
                writers.pop(next_path).close()
            history.rename(home / "replaced.sqlite")
            next_path.rename(history)
            if wal:
                hold(history)
    elif action == "column":
        sql(history, "ALTER TABLE thread_turns DROP COLUMN error_json")
    elif action == "table":
        sql(history, "DROP TABLE thread_history_projection_state")
    elif action == "split":
        split = rollout.with_name(f"rollout-{second}_{split_id}.jsonl")
        shutil.copyfile(rollout, split)
        sql(state, "UPDATE threads SET rollout_path=? WHERE id=?", (str(split), second))
        for table in ("thread_turns", "thread_items", "thread_history_projection_state"):
            sql(history, f"UPDATE {table} SET thread_id=? WHERE thread_id=?", (split_id, second))
    elif action == "owner":
        sql(state, "UPDATE threads SET rollout_path=? WHERE id=?", (str(home / "sessions" / f"rollout-{first}.jsonl"), second))
    elif action == "growth":
        with rollout.open("ab") as stream:
            stream.write(b"{}\n")
    elif action == "pause":
        store.set_enabled(False, CLOCK)
    elif action in ("retry", "retry-usage", "cancel"):
        record = next(row for row in store.all_records() if row["thread_id"] == second)
        if action != "cancel":
            accepted, why = store.request_retry_now(record["interruption_id"], CLOCK, actor="gui")
            trace.append(["retry-answer", accepted, why])
            if action == "retry-usage":
                trace.append(["usage-asked", store.ask_usage_check(record["interruption_id"], CLOCK)])
        else:
            result = store.cancel_interruption(record["interruption_id"], CLOCK, actor="gui")
            trace.append(["cancel-answer", result is not None])
    else:
        raise ValueError(action)


def change_once():
    if not applied:
        applied.append(True)
        trace.append(["change", scenario])
        try:
            change()
        except Exception as error:
            failure.append(str(error))
            raise


class ChangingSource(LocalSource):
    def __init__(self, home):
        super().__init__(home)
        self.projections = []

    def projection(self, thread_id):
        try:
            result = super().projection(thread_id)
        except Exception as error:
            self.observed(thread_id, {"raised": type(error).__name__})
            raise
        self.observed(thread_id, result)
        return result

    def observed(self, thread_id, result):
        trace.append(["projection", thread_id, result])
        self.projections.append(thread_id)
        if len(self.projections) == 1 and not late:
            change_once()
        if len(self.projections) == 2 and set(self.projections) != {first, second}:
            failure.append("initial projections did not observe both fixture conversations")

    def latest_failures(self, *args, **kwargs):
        try:
            rows = super().latest_failures(*args, **kwargs)
        except Exception as error:
            trace.append(["latest_failures", {"raised": type(error).__name__}])
            raise
        trace.append(["latest_failures", [[row.get(k) for k in ("thread_id", "turn_id", "ordinal")] for row in rows]])
        if late:
            change_once()
        return rows


source = ChangingSource(folder / "codex-home")
for thread_id in fixture["threads"]:
    if source._eligibility(thread_id, strict=True)[0] is None:
        raise RuntimeError("changing world has an ineligible starting conversation")
check_waiting(store, fixture)
engine = Engine(store, source, backend, clock=lambda: CLOCK, log=lambda thread, event, detail: trace.append(["log", thread, event]),
                options={}, notify=lambda event, payload: None, home_key="", engine_state=lambda: "verified",
                home_lock=lambda: True, connectivity=lambda: None)
engine._random = random.Random(7)
engine.tick()
if failure or len(source.projections) < 2 or not applied:
    raise RuntimeError(f"changing-world action failed: {failure}")
fields = ("thread_id", "state", "last_error", "cancel_requested", "next_retry_at", "retry_now_count", "usage_probe_at", "attempt_count")
event_fields = ("interruption_id", "code", "from_state", "to_state", "reason", "actor")
records = [[row.get(k) for k in fields] for row in sorted(store.all_records(), key=lambda row: row["thread_id"])]
events = [[row.get(k) for k in event_fields] for row in store.events(limit=500)[events_before:]]
print(json.dumps({"trace": trace, "records": records, "events": events, "enabled": store.settings()["enabled"],
                  "calls": backend.calls, "sends": backend.sends}))
store.close()
close_writers()
'''


def measure_worlds(exe: Path, fixture_dir: Path, tag: str = bench.REFERENCE, collect_orders: bool = False,
                   wal: bool = False) -> dict:
    """One fresh copy per engine and action, with exactly one in-tick mutation."""
    prefix, separator, _ = bench.SCRIPT.partition('\nif mode == "make":')
    if not separator:
        raise RuntimeError("reference benchmark setup anchor moved")
    journal = ["--wal"] if wal else []
    observations = {}
    for action in SCENARIOS:
        with tempfile.TemporaryDirectory(prefix="car-v0629-tick-world-") as scratch:
            root = Path(scratch)
            profile = root / "profile"
            profile.mkdir()
            env = bench.environment(profile, bench.ROOT / "src")
            env.update(TEMP=str(root), TMP=str(root))
            done = subprocess.run([str(exe), "bench", "tick", "--fixtures", str(fixture_dir), "--changing-world", action, *journal],
                                  env=env, capture_output=True, creationflags=bench.NO_WINDOW, timeout=120, check=True)
            lines = [line[6:] for line in done.stdout.decode("utf-8").splitlines() if line.startswith("WORLD ")]
            if len(lines) != 1:
                raise RuntimeError(f"Rust changing-world result missing: {action}")
            rust = json.loads(lines[0])
            # v0.6.26 iterates a Python set, whose order varies with hash randomization.
            # Record both reference orders without modifying the released engine.
            reference = {}
            for attempt in range(16 if collect_orders else 1):
                work = root / f"work-{attempt}"
                bench.copy_fixture(fixture_dir / "records-2", work)
                bench.rebase_rollouts(work, 2)
                python = bench.run_reference(tag, root, "world", work, action, *journal, script=prefix + WORLD_SCRIPT)
                first = next(item[1] for item in python["trace"] if item[0] == "projection")
                if first in reference and reference[first] != python:
                    raise RuntimeError(f"same reference projection order gave different observations: {action}")
                reference[first] = python
                if len(reference) == 2:
                    break
            if collect_orders and len(reference) != 2:
                raise RuntimeError(f"did not observe both released projection orders: {action}")
            observations[action] = {"rust": rust, "reference": reference}
    return observations


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--harness", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True, help="write observed answers to this explicitly named file")
    parser.add_argument("--wal", action="store_true", help="keep live Codex WAL writers in both worlds")
    args = parser.parse_args()
    bench.refpython.select("bundled")
    with tempfile.TemporaryDirectory(prefix="car-v0629-tick-corpus-") as scratch:
        fixtures = Path(scratch) / "fixtures"
        bench.make_fixtures(fixtures, (2,), bench.REFERENCE)
        observations = measure_worlds(args.harness.resolve(), fixtures, collect_orders=True, wal=args.wal)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    lines = ["  " + json.dumps(action) + ": " + json.dumps(value, ensure_ascii=False, separators=(",", ":"))
             for action, value in observations.items()]
    args.out.write_text("{\n" + ",\n".join(lines) + "\n}\n", encoding="utf-8")
    print(f"Recorded {len(observations)} changing worlds from both engines")


if __name__ == "__main__":
    main()
