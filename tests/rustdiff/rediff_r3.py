"""Re-diff R3's store and scheduler seams against the released reference.

    python -X utf8 tests/rustdiff/rediff_r3.py

The default rebuilds current release binaries and uses the bundled reference. A focused local run can
select named tests with repeated -k and reuse binaries already built in that worktree with --no-build.
The ordinary runner decides every intended difference; this driver adds none of its own.
"""
from __future__ import annotations

import argparse
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FAMILIES = ("diffs_store", "diffs_advstore", "diffs_engine", "diffs_watcher", "diffs_legacy",
            "advledger_", "diffs_advtime_anchor_claim", "diffs_advhook_claim", "diffs_advreport_records")
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", default="v0.6.26")
    parser.add_argument("--reference-python", default="bundled")
    parser.add_argument("--no-build", action="store_true")
    parser.add_argument("-k", dest="patterns", action="append")
    parser.add_argument("--report", metavar="FILE")
    args = parser.parse_args(argv)
    command = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", args.reference,
               "--reference-python", args.reference_python]
    if not args.no_build:
        command.append("--build")
    for pattern in args.patterns or FAMILIES:
        command.extend(("-k", pattern))
    if args.report:
        command.extend(("--report", str(Path(args.report).resolve())))
    return subprocess.run(command, cwd=ROOT, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode


if __name__ == "__main__":
    sys.exit(main())
