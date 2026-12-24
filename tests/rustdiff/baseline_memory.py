"""Private memory after start and after a given time (RUSTIFY-DESIGN 5, rows 3-5 in part; seat R0): the watcher's private
commit (`GetProcessMemoryInfo` PrivateUsage), working set, handles, threads and CPU seconds, sampled from outside, for the
Rust host or for v0.6.26's Python watcher on the bundled 3.14.10.

    python -X utf8 tests/rustdiff/baseline_memory.py --engine rust   --after 3600 --core-dir src/rust/target/release --json OUT.json
    python -X utf8 tests/rustdiff/baseline_memory.py --engine python --after 3600 --reference v0.6.26
    python -X utf8 tests/rustdiff/baseline_memory.py --engine rust --after 60 --sample-seconds 10     (a short run)

One watcher on baseline_host.py's scratch world (the stand-in app and engine beside it, every surface off, the state
the product made itself) for `--after` seconds. The first sample is taken `--first` seconds (default 10) after the log says
"watcher started" - the number S6.2b's Risk 3 table took (Rust 10.8 MiB, Python 27.8 MiB); then one every
`--sample-seconds` (default 60) until `--after`; the last is the one reported as "after". Only the pid of the process this
script started is read (`soak.sample_process`, ctypes on its own child, as the soak does); the host's children (the CLR has
none) are named. The 24-hour soak is soak.py's, which samples the same numbers every minute and judges the slope.

The goal (RUSTIFY-DESIGN 5): at most 9 MiB private after 1 h for Rust; the baselines are S6.2b's 10.8 MiB (Rust host) and
27.8 MiB (Python), taken again here with the same method.
"""
from __future__ import annotations

import argparse
from pathlib import Path
import shutil
import sys
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import baseline_common as common  # noqa: E402
import baseline_host as host  # noqa: E402
import soak  # noqa: E402

ROOT = common.ROOT


def wait_started(world, offset: int, limit: float = 90.0) -> float | None:
    """Seconds until the log's new text says the watcher started; None where it did not (or the process ended)."""
    t0 = time.perf_counter()
    while time.perf_counter() - t0 < limit:
        if host.STARTED in host.new_log(world, offset):
            return time.perf_counter() - t0
        if world.watcher.poll() is not None:
            return None
        time.sleep(0.05)
    return None


def sample(pid: int, since: float) -> dict | None:
    """One reading of `pid` (a process this script started), stamped with the seconds since `since`."""
    taken = soak.sample_process(pid)
    if taken is None:
        return None
    taken["t"] = round(time.perf_counter() - since, 1)
    return taken


def run(engine: str, after: float, first: float, every: float, core_dir: Path, reference: str | None,
        work: Path | None, clock=time.perf_counter, pause=time.sleep) -> dict:
    world, base = host.make_world(engine, core_dir, reference, work)
    samples, ended = [], None
    try:
        offset = host.log_size(world)
        process = world.start_watcher()
        if wait_started(world, offset) is None:
            raise SystemExit("the watcher did not say it started (exit %s)" % process.poll())
        since = clock()
        moments = [first]
        while moments[-1] + every < after:
            moments.append(moments[-1] + every)
        moments.append(max(after, first))
        for moment in dict.fromkeys(moments):
            while clock() - since < moment:
                pause(min(1.0, max(0.0, moment - (clock() - since))))
            taken = sample(process.pid, since)
            if taken is None:
                ended = process.poll()
                break
            samples.append(taken)
        if ended is None:
            world.signal_stop()
    finally:
        left = world.end_all()
        shutil.rmtree(base, ignore_errors=True)
    return {"engine": engine, "reference": common.reference_tag(reference) if engine == "python" else None,
            "after_seconds": after, "first_seconds": first, "samples": samples, "ended_early": ended,
            "left_running": left}


def show(found: dict) -> str:
    label = "Rust host (CodexAutoResume.exe + car_core.dll)" if found["engine"] == "rust" else (
        "Python watcher (%s, bundled runtime)" % found["reference"])
    samples = found["samples"]
    rows = []
    for number, each in enumerate(samples):
        # The first, the last and one in ten between: the JSON has them all.
        if number in (0, len(samples) - 1) or number % 10 == 0:
            rows.append(["%.0f" % each["t"], "%.2f" % (each["private"] / common.MIB),
                         "%.2f" % (each["working_set"] / common.MIB), each["handles"], each["threads"],
                         "%.2f" % each["cpu_seconds"], ",".join(each["children"]) or "-"])
    text = common.table("private memory, %s: %d samples, the last %.0f s after start" % (
        label, len(samples), samples[-1]["t"] if samples else 0),
        ["s", "private MiB", "working set MiB", "handles", "threads", "cpu s", "children"], rows)
    if found["ended_early"] is not None:
        text += "\nTHE WATCHER ENDED BY ITSELF (exit %s)" % found["ended_early"]
    return text


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--engine", choices=("rust", "python"), required=True)
    parser.add_argument("--after", type=float, default=3600.0, help="seconds after the start of the last sample")
    parser.add_argument("--first", type=float, default=10.0, help="seconds after 'watcher started' of the first sample")
    parser.add_argument("--sample-seconds", type=float, default=60.0)
    parser.add_argument("--core-dir", default=str(ROOT / "src" / "rust" / "target" / "release"))
    parser.add_argument("--reference", default=None)
    parser.add_argument("--work", default=None)
    parser.add_argument("--json", default=None)
    args = parser.parse_args(argv)
    found = run(args.engine, args.after, args.first, args.sample_seconds, Path(args.core_dir), args.reference,
                Path(args.work) if args.work else None)
    print(show(found))
    if found["left_running"]:
        print("STILL RUNNING: %s" % found["left_running"])
    if args.json:
        common.write_report(args.json, found)
    return 1 if found["ended_early"] is not None or found["left_running"] or not found["samples"] else 0


if __name__ == "__main__":
    sys.exit(main())
