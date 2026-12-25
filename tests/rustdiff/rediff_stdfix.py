"""Re-diff seat stdfix against a tag: the standard review's findings at Integration 13 (REVIEW-std F1, F2, F3, N2, N3).

    python -X utf8 tests/rustdiff/rediff_stdfix.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_stdfix.py --reference v0.6.26 --no-build

It says, in order: which of the reference files these fixes follow changed between v0.6.26 and the tag (`git diff --stat`:
the logger the icon is handed, the launcher's _note/_complain/_why_held/_relaunch_once, the MCP launcher), then reruns
the seat's diffs on the bundled 3.14.10 (HostLogDiff, HostNoteDiff, HeldWordDiff, McpStartDiff and the reference's
OSError text, through run.py), the host's contract test, and the Rust tests that hold the rest: the two harnesses'
power-action guard (car-host host_watcher, car-watcher watcher_api), car-watcher's refused-start text and car-bin's
launcher table. Exit 0 only when all of them pass; a changed file is printed, not failed on.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = ("src/codex_auto_resume/logbook.py", "src/codex_auto_resume/runtime/app.py", "scripts/watcher_launcher.py",
            "gui/McpLauncher.cs", "gui/RuntimeChoice.cs")
BASE = "v0.6.26"
DIFFS = ("HostLogDiff", "HostNoteDiff", "HeldWordDiff", "McpStartDiff")
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def run(command, cwd=ROOT, env=None) -> int:
    return subprocess.run(command, cwd=cwd, env=env, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=None)
    parser.add_argument("--no-build", action="store_true", help="run the diffs on the binaries already built")
    args = parser.parse_args(argv)
    tag = args.reference
    if tag is None:
        sys.path[:0] = [str(ROOT / "src"), str(ROOT / "tests")]
        from rustdiff import reference
        tag = reference.TAG
    changed = subprocess.run(["git", "diff", "--stat", BASE, tag, "--", *FOLLOWED], cwd=ROOT, capture_output=True,
                             encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("followed files changed from %s to %s:\n%s" % (BASE, tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    environment = {key: value for key, value in os.environ.items() if key != "CODEX_AR_EDITION"}
    environment.setdefault("CAR_NO_REAL_ENGINE", "1")
    environment.setdefault("CAR_NO_POWER_ACTION", "1")
    diffs = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag, "--reference-python", "bundled"]
    if not args.no_build:
        diffs.append("--build")
    for pattern in DIFFS + ("test_pythons_oserror",):
        diffs += ["-k", pattern]
    results = {"diffs": run(diffs, env=environment)}
    environment["PYTHONPATH"] = os.pathsep.join((str(ROOT / "src"), str(ROOT / "tests")))
    results["contract"] = run([sys.executable, "-X", "utf8", "-m", "unittest", "test_host_contract"], env=environment)
    # The guard tests start their own child with the variable removed; the runner's own environment is left as it is.
    for name, command in (("host guard", ["-p", "car-host", "--test", "host_watcher"]),
                          ("watcher api", ["-p", "car-watcher", "--test", "watcher_api"]),
                          ("refused start", ["-p", "car-watcher", "--lib", "a_refused_start"]),
                          ("launcher table", ["-p", "car-bin", "--test", "table"])):
        results[name] = run(["cargo", "test", "--locked", *command], cwd=ROOT / "src" / "rust", env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
