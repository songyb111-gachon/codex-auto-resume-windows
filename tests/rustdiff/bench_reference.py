"""The reference's side of the baseline (RUSTIFY-DESIGN 3.3 "Baseline (R0)", seat R0): v0.6.26's `Engine.tick` timed on the
same fixtures `car-harness bench tick` times, with the same row shape, so the two compare row by row.

    python -X utf8 tests/rustdiff/bench_reference.py fixtures --out DIR [--records 10,100,1000]
    python -X utf8 tests/rustdiff/bench_reference.py tick --fixtures DIR [--records 10,100,1000] [--samples 200] [--json FILE]
    python -X utf8 tests/rustdiff/bench_reference.py smoke                  (a tiny fixture and a few ticks: proves the tool)
    python -X utf8 tests/rustdiff/bench_reference.py compare REFERENCE.json RUST.json

    car-harness bench tick --fixtures DIR --records 10,100,1000 --samples 200 --json FILE      (the Rust side)

A fixture is a folder `DIR/records-N/` of a scratch Codex home (`codex-home/`, the real tables, tests/codexsim.py of the
tag) and a state folder (`state/state.sqlite`) in which N conversations each failed on a usage limit whose reset is an hour
away, and one tick has already recorded them: N recoveries WAITING for their reset. `fixture.json` names the clock every
tick runs at (ten seconds after the failures, so nothing is ever due) and the conversations. The fixture is made by the
reference (the tag's Store, Engine and codexsim, on the bundled Python 3.14.10 behind refguard) and read by both sides:
each run starts from its own COPY, so a fixture is never changed and either side can be run again.

What a sample is: one `Engine.tick()` (the reference) or `Engine::tick()` (Rust) at that fixed clock, on the same store and
Codex home, after `warmup` ticks that are not counted. Each tick reads Codex's history for new failures, asks the store for
the waiting records and decides none is due; it sends nothing (the stand-in backend counts a send and the run fails on one).
The clock is read with `perf_counter_ns` here and `Instant` in Rust: wall time of one tick, in the same process, with no
process start in it. p50 and p99 are nearest-rank over the samples (`percentile`, the same rule in Rust).

The row, the same keys on both sides (`car-bench/1`):
    {"measure": "tick", "records": N, "samples": S, "unit": "ms", "p50": .., "p90": .., "p99": .., "min": .., "max": .., "mean": ..,
     "allocs": null | allocations per tick, "alloc_bytes": null | bytes allocated per tick, "backend_calls": per tick,
     "waiting": the waiting recoveries after the run}
The reference counts no allocations (CPython has no counting allocator to put in): `allocs` is null on its side.

Safety: scratch folders only; the reference runs behind refguard (no real codex.exe, no real home); no network, no window.
Rule 3 of the brief: nothing here reads or writes the real install, the real CODEX_HOME or the registry.
"""
from __future__ import annotations

import argparse
import json
import math
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
for _folder in (str(ROOT / "tests"), str(ROOT / "src")):
    if _folder not in sys.path:
        sys.path.insert(0, _folder)

import released  # noqa: E402
from rustdiff import reference, refpython  # noqa: E402

SCHEMA = "car-bench/1"
# The reference of every baseline (the brief: the v0.6.26 FINAL tag; `--reference` or CODEX_AR_REFERENCE name another).
REFERENCE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
SIZES = (10, 100, 1000)
# The same clock on every sample: BASE (the failures' time, codexsim.BASE) plus ten seconds.
CLOCK = 1788628010.0
# The keys of one tick row, in the order both sides write them.
ROW_KEYS = ("measure", "records", "samples", "unit", "p50", "p90", "p99", "min", "max", "mean", "allocs", "alloc_bytes",
            "backend_calls", "waiting")


def percentile(sorted_values: list, percent: float) -> float:
    """Nearest rank: the value at ceil(percent / 100 * n) (1-based) of the sorted list; the first of an empty one is 0."""
    if not sorted_values:
        return 0.0
    rank = max(1, math.ceil(percent / 100.0 * len(sorted_values)))
    return sorted_values[min(rank, len(sorted_values)) - 1]


def row_of(records: int, nanoseconds: list, calls: float, waiting: int) -> dict:
    """The tick row of `nanoseconds` (one entry per sample), in milliseconds rounded to 6 places."""
    ordered = sorted(nanoseconds)
    ms = lambda value: round(value / 1e6, 6)
    return {"measure": "tick", "records": records, "samples": len(ordered), "unit": "ms",
            "p50": ms(percentile(ordered, 50)), "p90": ms(percentile(ordered, 90)), "p99": ms(percentile(ordered, 99)),
            "min": ms(ordered[0]) if ordered else 0.0, "max": ms(ordered[-1]) if ordered else 0.0,
            "mean": ms(sum(ordered) / len(ordered)) if ordered else 0.0,
            "allocs": None, "alloc_bytes": None, "backend_calls": calls, "waiting": waiting}


# ---------------------------------------------------------------------------------------------- the reference's script
# Run in the tag's own Python (PYTHONPATH the tag's src): argv = mode, codexsim path, folder, then the mode's own.
SCRIPT = r'''
import importlib.util, json, random, sys, time
from pathlib import Path
mode, sim_path, folder = sys.argv[1], sys.argv[2], Path(sys.argv[3])
loaded = importlib.util.spec_from_file_location("codexsim", sim_path)
codexsim = importlib.util.module_from_spec(loaded)
loaded.loader.exec_module(codexsim)
from codex_auto_resume.codex import LocalSource
from codex_auto_resume.engine import Engine
from codex_auto_resume.store import Store
CLOCK = float(sys.argv[4])


class Counter:
    """codexsim's ids as a counter, so the two builds of one fixture are the same bytes."""
    def __init__(self):
        self.count = 0
    def __call__(self):
        self.count += 1
        return "00000000-0000-4000-8000-%012x" % self.count


class Backend:
    """SimBackend's answers for a loaded app and every conversation loaded; a send is never expected."""
    def __init__(self, threads):
        self.threads, self.calls, self.sends = set(threads), 0, 0
    def app_identity(self):
        self.calls += 1
        return dict(codexsim.APP)
    def loaded(self, thread_id, app_identity):
        self.calls += 1
        if not app_identity or app_identity != codexsim.APP:
            return "unknown"
        return "loaded" if thread_id in self.threads else "notLoaded"
    def usage(self):
        self.calls += 1
        return {"available": True, "reset_at": None, "limit_type": "exposed_windows", "reason": "ok"}
    def send(self, thread_id, prompt, *, launch_guard=None):
        self.sends += 1
        return {"outcome": "unknown", "error_code": "queue_timeout"}
    def delete_queue(self, thread_id, queue_id):
        self.calls += 1
        return False


def thread(index):
    return "%08x-0000-7000-8000-%012x" % (index + 1, index + 1)


def engine_of(root, threads):
    store = Store(root / "state", clock=lambda: CLOCK)
    backend = Backend(threads)
    engine = Engine(store, LocalSource(root / "codex-home"), backend, clock=lambda: CLOCK, log=lambda *a: None,
                    options={}, notify=lambda event, payload: None, home_key="", engine_state=lambda: "verified",
                    home_lock=lambda: True, connectivity=lambda: None)
    engine._random = random.Random(7)
    return store, backend, engine


def waiting(store):
    from codex_auto_resume import machine
    return sum(1 for row in store.all_records() if row["state"] in machine.WAITING)


if mode == "make":
    count = int(sys.argv[5])
    codexsim.new_id = Counter()
    home = codexsim.CodexHome(folder / "codex-home")
    home.clock = lambda: CLOCK
    threads = [thread(index) for index in range(count)]
    for one in threads:
        home.fail_usage(one, completed=int(codexsim.BASE), reset=codexsim.RESET)
    (folder / "state").mkdir(parents=True, exist_ok=True)
    store, backend, engine = engine_of(folder, threads)
    store.set_enabled(True, CLOCK)
    engine.tick()
    found = {"records": count, "clock": CLOCK, "threads": threads, "waiting": waiting(store),
             "states": sorted({row["state"] for row in store.all_records()}), "sends": backend.sends}
    store.close()
    (folder / "fixture.json").write_text(json.dumps(found), encoding="utf-8")
    print(json.dumps(found))
else:
    samples, warmup, budget = int(sys.argv[5]), int(sys.argv[6]), float(sys.argv[7])
    fixture = json.loads((folder / "fixture.json").read_text(encoding="utf-8"))
    store, backend, engine = engine_of(folder, fixture["threads"])
    began = time.perf_counter()
    for number in range(warmup):
        engine.tick()
        if time.perf_counter() - began > budget:
            break
    backend.calls = 0
    taken = []
    began = time.perf_counter()
    for _ in range(samples):
        started = time.perf_counter_ns()
        engine.tick()
        taken.append(time.perf_counter_ns() - started)
        # A tick of a big fixture takes long: the budget (seconds) ends the run once three samples are in.
        if len(taken) >= 3 and time.perf_counter() - began > budget:
            break
    found = {"records": fixture["records"], "nanoseconds": taken, "backend_calls": backend.calls / max(len(taken), 1),
             "waiting": waiting(store), "sends": backend.sends}
    store.close()
    print(json.dumps(found))
'''


def environment(profile: Path, source: Path) -> dict:
    """The reference's environment: every home in `profile`, no real engine, UTC (quiet hours and a reset's time)."""
    # And seat corefix's guards (the registry a private hive, no toast, no Desktop pipe): the reference writes none of them.
    guards = {"CAR_NO_REAL_REGISTRY": str(profile / "registry"), "CAR_NO_REAL_TOAST": str(profile / "toasts.txt"),
              "CAR_NO_REAL_IPC": "1", "CAR_NO_REAL_ENGINE": "1", "CODEX_AUTO_RESUME_DESKTOP": str(profile / "Desktop")}
    return reference.scratch_environment(profile, PYTHONPATH=str(source), TZ="UTC0", **guards)


def tag_codexsim(tag: str, folder: Path) -> Path:
    """The tag's own tests/codexsim.py, taken out of git (as diffs_engine does)."""
    found = subprocess.run(["git", "-C", str(ROOT), "show", "%s:tests/codexsim.py" % tag], capture_output=True,
                           check=True, creationflags=NO_WINDOW)
    path = folder / "codexsim.py"
    path.write_bytes(found.stdout)
    return path


def run_reference(tag: str, scratch: Path, *arguments, timeout: float = 3600) -> dict:
    """SCRIPT on the tag's package with `arguments`; the one JSON line it printed."""
    source = released.package(tag)
    profile = scratch / "profile"
    profile.mkdir(parents=True, exist_ok=True)
    sim = tag_codexsim(tag, scratch)
    done = subprocess.run(reference.command(SCRIPT, *map(str, (arguments[0], sim, arguments[1], CLOCK, *arguments[2:])),
                                            paths=[source]),
                          capture_output=True, env=environment(profile, source), cwd=str(profile),
                          creationflags=NO_WINDOW, timeout=timeout)
    if done.returncode != 0:
        raise SystemExit("the reference failed:\n" + done.stderr.decode("utf-8", "replace")[-3000:])
    return json.loads(done.stdout.decode("utf-8").strip().splitlines()[-1])


def make_fixtures(out: Path, sizes, tag: str) -> list:
    """`records-N/` under `out` for each N, made by the reference. A fixture that is already whole is kept."""
    made = []
    for count in sizes:
        folder = out / ("records-%d" % count)
        if (folder / "fixture.json").is_file():
            made.append(json.loads((folder / "fixture.json").read_text(encoding="utf-8")))
            continue
        if folder.exists():
            shutil.rmtree(folder)
        folder.mkdir(parents=True)
        with tempfile.TemporaryDirectory(prefix="car-bench-ref-") as scratch:
            made.append(run_reference(tag, Path(scratch), "make", folder, count))
    return made


def tick_rows(fixtures: Path, sizes, samples: int, warmup: int, tag: str, budget: float = 60.0) -> list:
    """One tick row per size, each from a copy of its fixture in a scratch folder."""
    rows = []
    for count in sizes:
        source = fixtures / ("records-%d" % count)
        if not (source / "fixture.json").is_file():
            raise SystemExit("no fixture %s: run `bench_reference.py fixtures --out %s` first" % (source, fixtures))
        with tempfile.TemporaryDirectory(prefix="car-bench-ref-") as scratch:
            work = Path(scratch) / "work"
            shutil.copytree(source, work)
            found = run_reference(tag, Path(scratch), "time", work, samples, warmup, budget)
        if found["sends"]:
            raise SystemExit("a tick of the fixture sent (%d): the fixture is not waiting" % found["sends"])
        rows.append(row_of(found["records"], found["nanoseconds"], found["backend_calls"], found["waiting"]))
    return rows


def report(rows: list, tag: str) -> dict:
    return {"schema": SCHEMA, "side": "reference", "reference": tag, "python": refpython.version(),
            "clock": CLOCK, "rows": rows}


# --------------------------------------------------------------------------------------------------------- the table
def table(found: dict) -> str:
    """The rows as a text table (the same layout `car-harness bench` prints)."""
    lines = ["%s %s%s" % (found["side"], found.get("reference") or "", " (python %s)" % found["python"]
                           if found.get("python") else ""),
             "%-8s %8s %8s %12s %12s %12s %12s %14s %10s" % (
                 "measure", "records", "samples", "p50 ms", "p99 ms", "mean ms", "max ms", "allocs/tick", "calls")]
    for row in found["rows"]:
        lines.append("%-8s %8s %8s %12.4f %12.4f %12.4f %12.4f %14s %10s" % (
            row["measure"], row["records"], row["samples"], row["p50"], row["p99"], row["mean"], row["max"],
            "-" if row["allocs"] is None else "%.1f" % row["allocs"], "%.1f" % row["backend_calls"]))
    return "\n".join(lines)


def compare(reference_report: dict, rust_report: dict) -> str:
    """Row by row: records, both p50 and p99, and the ratio reference / Rust (how many times faster Rust is)."""
    by_records = {row["records"]: row for row in rust_report["rows"] if row["measure"] == "tick"}
    lines = ["%8s %14s %14s %8s %14s %14s %8s" % ("records", "ref p50 ms", "rust p50 ms", "x", "ref p99 ms",
                                                    "rust p99 ms", "x")]
    ratio = lambda a, b: "-" if not b else "%.1f" % (a / b)
    for row in reference_report["rows"]:
        other = by_records.get(row["records"])
        if other is None:
            lines.append("%8d %14.4f %14s" % (row["records"], row["p50"], "no row"))
            continue
        lines.append("%8d %14.4f %14.4f %8s %14.4f %14.4f %8s" % (
            row["records"], row["p50"], other["p50"], ratio(row["p50"], other["p50"]), row["p99"], other["p99"],
            ratio(row["p99"], other["p99"])))
    return "\n".join(lines)


def sizes_of(text: str) -> tuple:
    return tuple(int(part) for part in text.split(",") if part.strip())


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = parser.add_subparsers(dest="command", required=True)
    for name in ("fixtures", "tick", "smoke"):
        each = sub.add_parser(name)
        each.add_argument("--reference", metavar="TAG", default=None, help="the tag (default: v0.6.26)")
        if name != "smoke":
            each.add_argument("--records", default=",".join(map(str, SIZES)))
        if name == "fixtures":
            each.add_argument("--out", required=True)
        if name == "tick":
            each.add_argument("--fixtures", required=True)
            each.add_argument("--samples", type=int, default=200)
            each.add_argument("--warmup", type=int, default=20)
            each.add_argument("--budget", type=float, default=60.0,
                              help="seconds a size may take (after three samples the run stops): a tick of 1,000 records is slow")
            each.add_argument("--json", default=None)
    each = sub.add_parser("compare")
    each.add_argument("reference_json")
    each.add_argument("rust_json")
    args = parser.parse_args(argv)
    if args.command == "compare":
        print(compare(json.loads(Path(args.reference_json).read_text(encoding="utf-8")),
                      json.loads(Path(args.rust_json).read_text(encoding="utf-8"))))
        return 0
    tag = args.reference or os.environ.get("CODEX_AR_REFERENCE") or REFERENCE
    if args.command == "fixtures":
        for found in make_fixtures(Path(args.out), sizes_of(args.records), tag):
            print("records-%d: %d waiting (%s)" % (found["records"], found["waiting"], ", ".join(found["states"])))
        return 0
    if args.command == "tick":
        rows = tick_rows(Path(args.fixtures), sizes_of(args.records), args.samples, args.warmup, tag, args.budget)
    else:
        with tempfile.TemporaryDirectory(prefix="car-bench-smoke-") as scratch:
            make_fixtures(Path(scratch), (10,), tag)
            rows = tick_rows(Path(scratch), (10,), 5, 2, tag, 30.0)
    found = report(rows, tag)
    print(table(found))
    if getattr(args, "json", None):
        Path(args.json).write_text(json.dumps(found, indent=1), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
