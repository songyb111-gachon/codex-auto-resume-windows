"""Compare selected R7 surfaces against the released reference, or all R7 families."""
from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
FAMILIES = ("diffs_bridge", "diffs_bridge_acting", "diffs_bridge_commands",
            "diffs_mcp", "diffs_cli", "diffs_host_checks",
            "diffs_surface_card", "diffs_surface_notifier", "diffs_surface_notify",
            "diffs_surface_popup", "diffs_surface_review8", "diffs_surface_uris",
            "diffs_watcher_check", "diffs_watcher_launcher", "diffs_watcher_loop",
            "diffs_watcher_nu5", "diffs_watcher_pieces", "diffs_watcher_reload")


def selection(pattern: str) -> str:
    family, _, case = pattern.partition(".")
    if family not in FAMILIES:
        raise argparse.ArgumentTypeError("expected an R7 family or a test within it")
    return family + "." + case


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference", default="v0.6.26")
    parser.add_argument("--no-build", action="store_true", help="reuse current release binaries")
    parser.add_argument("-k", dest="families", action="append", type=selection, metavar="FAMILY[.TEST]")
    args = parser.parse_args()
    command = [sys.executable, "-X", "utf8", str(HERE / "run.py"),
               "--reference", args.reference, "--reference-python", "bundled", "--no-skips"]
    if not args.no_build:
        command.append("--build")
    for pattern in args.families or map(selection, FAMILIES):
        command.extend(("-k", pattern))
    return subprocess.run(command, cwd=HERE.parents[1], stdin=subprocess.DEVNULL,
                          creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0)).returncode


if __name__ == "__main__":
    sys.exit(main())
