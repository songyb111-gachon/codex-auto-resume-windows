"""Host start (RUSTIFY-DESIGN 5, row 1; seat R0): how long from the process's start to the watcher's first words and its
first heartbeat, on a scratch home, N times, for the Rust host (the C# `CodexAutoResume.exe` over `car_core.dll`) or for
v0.6.26's Python watcher on the bundled 3.14.10.

    python -X utf8 tests/rustdiff/baseline_host.py --engine rust   --runs 20 --core-dir src/rust/target/release --json OUT.json
    python -X utf8 tests/rustdiff/baseline_host.py --engine python --runs 20 --reference v0.6.26

One scratch tree (soak.py's `World`: profile, local app data, a Codex home with the real tables, the stand-in app and
engine of SoakWorld.cs, an installation whose settings keep every surface off), one watcher at a time:

    t0           just before the process is created
    started      the log's first new "watcher started" line (the file is polled every 5 ms from the size it had at t0)
    heartbeat    the state file's `watcher_status` row, written by the first tick - the moment the host emits the first
                 `snapshot` event, which nothing outside the process shows (the core's own share of that is
                 `car-harness bench host`: `car_start` to the first snapshot)

`--warmup` starts (default 2) are made and not counted: the first one creates the state and every first file read is
cold. A start is ended by the stop event the product itself names (soak's `signal_stop`), by pid after `--stop-seconds`.
RUSTIFY-DESIGN asks for 20 cold starts and a median and p90; the goal is 0.9 s median for Rust (S6.2b measured 1.02 s for
Rust against 3.65 s for the Python watcher). A PC that is busy does not give a baseline: the table says how many CPUs
were idle only by the numbers it prints, so run it through plans/proof/quiet.sh.

Nothing real is touched: the world is a scratch folder (soak.py's own rules), CAR_NO_REAL_ENGINE=1, ProgramW6432 and
LOCALAPPDATA name the scratch tree, no codex.exe of this PC and no window (the tray and notifications are off).
"""
from __future__ import annotations

import argparse
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import baseline_common as common  # noqa: E402
import soak  # noqa: E402  (its World, compile_host, compile_world and State are this tool's world)

ROOT = common.ROOT
STARTED = "watcher started"
POLL_SECONDS = 0.005
BEAT_SECONDS = 0.02


class GuardedWorld(soak.World):
    """soak.py's scratch world with seat corefix's guards in every environment it hands a process: the registry a private
    hive, no toast, no Desktop pipe (`baseline_common.guards`), over the scratch profile and home it already names."""

    def environment(self) -> dict:
        found = super().environment()
        found.update(common.guards(self.base))
        return found


def make_world(engine: str, core_dir: Path, reference: str | None, work: Path | None):
    """(world, base): the soak's scratch world for `engine`, with the stand-ins installed and the app open."""
    base = soak.long_path(tempfile.mkdtemp(prefix="car-baseline-", dir=work))
    tools = base / "tools"
    tools.mkdir()
    source = None
    if engine == "python":
        from rustdiff.reference import raw
        source = raw(common.reference_tag(reference))
    elif not (Path(core_dir) / "car_core.dll").is_file():
        shutil.rmtree(base, ignore_errors=True)
        raise SystemExit("no car_core.dll in %s: build it with `cargo build --release --locked` in src/rust/ (or name --core-dir)"
                         % core_dir)
    world = GuardedWorld(base, engine, Path(core_dir), source)
    world.install_stand_ins(soak.compile_world(tools))
    if engine == "rust":
        world.install_rust(soak.compile_host(tools))
    if not world.app_open():
        world.end_all()
        shutil.rmtree(base, ignore_errors=True)
        raise SystemExit("the stand-in app did not start")
    return world, base


def log_size(world) -> int:
    path = world.home / "logs" / "auto-resume.log"
    return path.stat().st_size if path.is_file() else 0


def new_log(world, offset: int) -> str:
    path = world.home / "logs" / "auto-resume.log"
    try:
        with open(path, "rb") as stream:
            stream.seek(offset)
            return stream.read().decode("utf-8", "replace")
    except OSError:
        return ""


def watch_marks(world, state, process, t0: float, offset: int, wall0: float, limit: float, poll=POLL_SECONDS) -> dict:
    """Poll until both marks are seen, the process ended, or `limit` seconds passed: {"started": s, "heartbeat": s} in
    seconds from `t0` (a mark not seen is None)."""
    marks = {"started": None, "heartbeat": None}
    until, next_beat = t0 + limit, 0.0
    while time.perf_counter() < until:
        now = time.perf_counter()
        if marks["started"] is None and STARTED in new_log(world, offset):
            marks["started"] = now - t0
        # The state file is read at most every 20 ms: a read is a connection, and the watcher is starting beside it.
        if marks["started"] is not None and marks["heartbeat"] is None and now >= next_beat:
            next_beat = now + BEAT_SECONDS
            beat = state.beat()
            if beat and beat.get("at") and float(beat["at"]) >= wall0 - 1.0 and beat.get("pid") == process.pid:
                marks["heartbeat"] = now - t0
        if all(value is not None for value in marks.values()) or process.poll() is not None:
            break
        time.sleep(poll)
    return marks


def one_start(world, state, limit: float, stop_seconds: float) -> dict:
    offset = log_size(world)
    wall0 = time.time()
    t0 = time.perf_counter()
    process = world.start_watcher()
    marks = watch_marks(world, state, process, t0, offset, wall0, limit)
    ended = process.poll()
    if ended is None:
        world.signal_stop()
        try:
            process.wait(timeout=stop_seconds)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()
    marks["exit_code"] = process.returncode if ended is None else ended
    return marks


def measure(engine: str, runs: int, warmup: int, core_dir: Path, reference: str | None, work: Path | None,
            limit: float = 90.0, stop_seconds: float = 60.0) -> dict:
    world, base = make_world(engine, core_dir, reference, work)
    counted, left = [], []
    try:
        state = soak.State(world)
        for number in range(warmup + runs):
            found = one_start(world, state, limit, stop_seconds)
            if number >= warmup:
                counted.append(found)
    finally:
        left = world.end_all()
        shutil.rmtree(base, ignore_errors=True)
    rows = {}
    for name in ("started", "heartbeat"):
        values = [each[name] for each in counted if each[name] is not None]
        rows[name] = dict(common.summary(values), missed=len(counted) - len(values))
    return {"engine": engine, "reference": common.reference_tag(reference) if engine == "python" else None,
            "runs": runs, "warmup": warmup, "rows": rows, "starts": counted, "left_running": left}


def show(found: dict) -> str:
    label = "Rust host (CodexAutoResume.exe + car_core.dll)" if found["engine"] == "rust" else (
        "Python watcher (%s, bundled runtime)" % found["reference"])
    rows = []
    for name, each in found["rows"].items():
        rows.append([name, each["n"], "%.3f" % each["median"], "%.3f" % each["p90"], "%.3f" % each["min"],
                     "%.3f" % each["max"], each["missed"]])
    return common.table("host start, %s: %d starts after %d warm-up (seconds from the process's creation)" % (
        label, found["runs"], found["warmup"]),
        ["mark", "n", "median s", "p90 s", "min s", "max s", "unseen"], rows)


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--engine", choices=("rust", "python"), required=True)
    parser.add_argument("--runs", type=int, default=20)
    parser.add_argument("--warmup", type=int, default=2)
    parser.add_argument("--core-dir", default=str(ROOT / "src" / "rust" / "target" / "release"))
    parser.add_argument("--reference", default=None, help="the tag of the Python watcher (default v0.6.26)")
    parser.add_argument("--work", default=None, help="where the scratch tree is made (default: the temp folder)")
    parser.add_argument("--json", default=None)
    args = parser.parse_args(argv)
    found = measure(args.engine, args.runs, args.warmup, Path(args.core_dir), args.reference,
                    Path(args.work) if args.work else None)
    print(show(found))
    if found["left_running"]:
        print("STILL RUNNING: %s" % found["left_running"])
    if args.json:
        common.write_report(args.json, found)
    unseen = sum(each["missed"] for each in found["rows"].values())
    return 1 if unseen or found["left_running"] else 0


if __name__ == "__main__":
    sys.exit(main())
