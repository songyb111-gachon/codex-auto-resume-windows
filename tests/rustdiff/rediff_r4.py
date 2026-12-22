"""R4 differential gate for policy, compiled words, brand and configuration."""

from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
GENERATORS = ("vocab", "catalogs", "policy", "brand", "logbook", "tables")
FAMILIES = ("diffs_settings", "diffs_classify", "diffs_leaves", "diffs_advpolicy", "diffs_advplug",
            "diffs_policy_hive", "diffs_config_text", "diffs_unicode16")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference", default="v0.6.26")
    parser.add_argument("--reference-python", default="bundled")
    parser.add_argument("--no-build", action="store_true")
    parser.add_argument("--report")
    parser.add_argument("-v", "--verbose", action="store_true")
    args = parser.parse_args(argv)
    env = dict(os.environ)
    env.setdefault("CARGO_BUILD_JOBS", "4")
    status = 0
    for name in GENERATORS:
        print(f"Checking gen_{name}.py", flush=True)
        command = [sys.executable, "-X", "utf8", str(HERE / f"gen_{name}.py"), "--check"]
        result = subprocess.run(command, cwd=ROOT, env=env, stdin=subprocess.DEVNULL,
                                stdout=sys.stdout, stderr=sys.stderr,
                                creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        if result.returncode:
            status = 1
    command = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", args.reference,
               "--reference-python", args.reference_python]
    if not args.no_build:
        command.append("--build")
    if args.verbose:
        command.append("--verbose")
    if args.report:
        command.extend(("--report", args.report))
    for family in FAMILIES:
        command.extend(("-k", family))
    result = subprocess.run(command, cwd=ROOT, env=env, stdin=subprocess.DEVNULL,
                            stdout=sys.stdout, stderr=sys.stderr,
                            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    return int(bool(status or result.returncode))


if __name__ == "__main__":
    sys.exit(main())
