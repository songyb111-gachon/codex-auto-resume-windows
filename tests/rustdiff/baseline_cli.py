"""The command line's start (RUSTIFY-DESIGN 5, row 2; seat R0): the bridge's `status` round trip and the MCP server's first
reply, N runs each, median and p90, for the Rust core or for v0.6.26's Python on the bundled 3.14.10.

    python -X utf8 tests/rustdiff/baseline_cli.py --engine rust   --exe src/rust/target/release/codex-auto-resume.exe --runs 50
    python -X utf8 tests/rustdiff/baseline_cli.py --engine python --reference v0.6.26 --runs 50

What is timed, each from just before the process is created:

    bridge status   `codex-auto-resume.exe bridge --home H status` (Python: `controlcli.main(["--home", H, "status"])`) to the
                    process's end, with the answer checked (`"ok": true`) - what the Dashboard pays for one bridge call
                    that is not served by a running watcher
    mcp first reply `codex-auto-resume.exe mcp --home H` (Python: `mcpserver.main(["--home", H])`) given one `initialize`
                    request line on stdin, to the first line it writes - what Codex waits for when it starts the server
    (python only) boot   the same interpreter and the same guard program with nothing to run: the floor the Python
                    numbers stand on, so the product's own part can be read off

The Python side runs behind refguard.py (a reference run never reaches this PC's Codex), which adds the import of two of the
tag's modules to every Python number: `boot` is that cost, stated. Every run is on a scratch home with the engine named where
no codex.exe is; `--exe` may be any program that takes the same words after its name (the harness's `car-core-stub`).

The goal (RUSTIFY-DESIGN 5): at most a tenth of v0.6.26's and at most 50 ms median.
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import threading
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import baseline_common as common  # noqa: E402

ROOT = common.ROOT
INITIALIZE = {"jsonrpc": "2.0", "id": 1, "method": "initialize",
              "params": {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "baseline"}}}
MCP_SCRIPT = ("import sys\nfrom codex_auto_resume import mcpserver\nsys.exit(mcpserver.main(sys.argv[1:]))\n")
BOOT_SCRIPT = "import sys\n"


def rust_commands(exe: Path, home: Path) -> dict:
    """The argv of each measurement of the Rust core (or a stand-in that takes the same words)."""
    return {"bridge": [str(exe), "bridge", "--home", str(home), "status"],
            "mcp": [str(exe), "mcp", "--home", str(home)]}


def python_commands(home: Path, tag: str) -> tuple:
    """(the argv of each measurement of v0.6.26's Python, the environment): the bundled runtime behind refguard."""
    import released
    from rustdiff import reference
    source = released.package(tag)
    commands = {"bridge": reference.command(reference.BRIDGE, "--home", str(home), "status", paths=[source]),
                "mcp": reference.command(MCP_SCRIPT, "--home", str(home), paths=[source]),
                "boot": reference.command(BOOT_SCRIPT, paths=[source])}
    return commands, source


def run_bridge(argv: list, environment: dict, cwd: Path, timeout: float = 120.0) -> float:
    """Seconds from before the process is created to its end; raises if it failed or did not answer ok."""
    t0 = time.perf_counter()
    done = subprocess.run(argv, capture_output=True, env=environment, cwd=str(cwd), creationflags=common.NO_WINDOW,
                          stdin=subprocess.DEVNULL, timeout=timeout)
    elapsed = time.perf_counter() - t0
    if done.returncode != 0:
        raise RuntimeError("%s ended %d: %s" % (argv[0], done.returncode, done.stderr.decode("utf-8", "replace")[-500:]))
    if b'"ok": true' not in done.stdout and b'"ok":true' not in done.stdout:
        raise RuntimeError("the bridge's answer was not ok: %s" % done.stdout.decode("utf-8", "replace")[:300])
    return elapsed


def run_boot(argv: list, environment: dict, cwd: Path, timeout: float = 120.0) -> float:
    t0 = time.perf_counter()
    done = subprocess.run(argv, capture_output=True, env=environment, cwd=str(cwd), creationflags=common.NO_WINDOW,
                          stdin=subprocess.DEVNULL, timeout=timeout)
    if done.returncode != 0:
        raise RuntimeError("the boot ended %d: %s" % (done.returncode, done.stderr.decode("utf-8", "replace")[-500:]))
    return time.perf_counter() - t0


def run_mcp(argv: list, environment: dict, cwd: Path, limit: float = 60.0) -> float:
    """Seconds from before the process is created to its first output line, after one `initialize` on its stdin."""
    t0 = time.perf_counter()
    process = subprocess.Popen(argv, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                               env=environment, cwd=str(cwd), creationflags=common.NO_WINDOW)
    watchdog = threading.Timer(limit, process.kill)
    watchdog.start()
    try:
        process.stdin.write((json.dumps(INITIALIZE) + "\n").encode("utf-8"))
        process.stdin.flush()
        line = process.stdout.readline()
        elapsed = time.perf_counter() - t0
        if not line:
            raise RuntimeError("the MCP server ended without a reply (%s)" % process.poll())
        reply = json.loads(line)
        if "result" not in reply:
            raise RuntimeError("the first reply is no result: %s" % line[:300])
        return elapsed
    finally:
        watchdog.cancel()
        try:
            process.stdin.close()
        except OSError:
            pass
        try:
            process.wait(timeout=15)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()
        process.stdout.close()


RUNNERS = {"bridge": run_bridge, "mcp": run_mcp, "boot": run_boot}
LABELS = {"bridge": "bridge status round trip", "mcp": "MCP server first reply",
          "boot": "python boot + refguard only (the floor)"}


def measure(engine: str, runs: int, warmup: int, exe: Path | None, reference: str | None,
            work: Path | None = None) -> dict:
    base = Path(tempfile.mkdtemp(prefix="car-baseline-cli-", dir=work))
    try:
        home = base / "home"
        home.mkdir()
        if engine == "rust":
            if exe is None or not Path(exe).is_file():
                raise SystemExit("no program at %s: build it, or name --exe" % exe)
            commands = rust_commands(Path(exe), home)
            environment = common.scratch_environment(base)
        else:
            from rustdiff import reference as ref
            commands, source = python_commands(home, common.reference_tag(reference))
            (base / "profile").mkdir(exist_ok=True)
            environment = ref.scratch_environment(base / "profile", PYTHONPATH=str(source), **common.guards(base))
        rows = {}
        for name, argv in commands.items():
            for _ in range(warmup):
                RUNNERS[name](argv, environment, base)
            taken = [RUNNERS[name](argv, environment, base) for _ in range(runs)]
            rows[name] = common.summary([each * 1000.0 for each in taken])
    finally:
        shutil.rmtree(base, ignore_errors=True)
    return {"engine": engine, "reference": common.reference_tag(reference) if engine == "python" else None,
            "exe": None if exe is None else str(exe), "runs": runs, "warmup": warmup, "unit": "ms", "rows": rows}


def show(found: dict) -> str:
    label = "Rust core" if found["engine"] == "rust" else "Python %s (bundled runtime, behind refguard)" % found["reference"]
    rows = [[LABELS[name], each["n"], "%.1f" % each["median"], "%.1f" % each["p90"], "%.1f" % each["min"],
             "%.1f" % each["max"]] for name, each in found["rows"].items()]
    return common.table("command line start, %s: %d runs after %d warm-up" % (label, found["runs"], found["warmup"]),
                        ["measure", "n", "median ms", "p90 ms", "min ms", "max ms"], rows)


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--engine", choices=("rust", "python"), required=True)
    parser.add_argument("--runs", type=int, default=50)
    parser.add_argument("--warmup", type=int, default=3)
    parser.add_argument("--exe", default=str(ROOT / "src" / "rust" / "target" / "release" / "codex-auto-resume.exe"))
    parser.add_argument("--reference", default=None, help="the tag of the Python product (default v0.6.26)")
    parser.add_argument("--json", default=None)
    args = parser.parse_args(argv)
    found = measure(args.engine, args.runs, args.warmup, Path(args.exe) if args.engine == "rust" else None,
                    args.reference)
    print(show(found))
    if args.json:
        common.write_report(args.json, found)
    return 0


if __name__ == "__main__":
    sys.exit(main())
