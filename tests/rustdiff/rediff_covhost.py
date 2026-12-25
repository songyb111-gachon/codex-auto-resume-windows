"""Re-diff seat covhost against a tag: the T4 bridge and host code its cases reach.

    python -X utf8 tests/rustdiff/rediff_covhost.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_covhost.py --reference v0.6.26 --no-build

It says, in order: which of the files the cases follow changed between v0.6.26 and the tag (`git diff --stat`): the
once-words file (oncewords.py), the app's list of homes (homefind.py), the plug's MCP tools and calls (mcp/tools.py,
mcp/server.py), the diagnostics' plug fields (diagnostics.py), the power file's writers (control/poweraction.py,
poweraction.py); then runs diffs_covhost and the families that share those files - diffs_bridge_acting (the power
writers, the bundles), diffs_mcp, diffs_settings_homefind - against the tag (`run.py --build`, unless --no-build) on the
bundled runtime, and car-bin's cargo test of the setup, link and proof programs (tests/setup_link_programs.rs: no tag
has those programs). Exit 0 only when all of them pass; a changed file is printed, not failed on.

Every run has the guards: CODEX_AUTO_RESUME_CODEX_EXE at a missing path and CAR_NO_REAL_ENGINE, POWER_ACTION, POWER,
IPC, PROCESSES, SECRETS, NETWORK and LAUNCH set (the cargo test sets LAUNCH per program itself, and lifts it for the one
start it makes on purpose).
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = ("src/codex_auto_resume/oncewords.py", "src/codex_auto_resume/homefind.py",
            "src/codex_auto_resume/mcp/tools.py", "src/codex_auto_resume/mcp/server.py",
            "src/codex_auto_resume/diagnostics.py", "src/codex_auto_resume/control/poweraction.py",
            "src/codex_auto_resume/poweraction.py")
BASE = "v0.6.26"
FAMILIES = ("diffs_covhost", "diffs_bridge_acting", "diffs_mcp", "diffs_settings_homefind")
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def run(command, cwd=ROOT, env=None) -> int:
    return subprocess.run(command, cwd=cwd, env=env, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode


def guarded(scratch: Path) -> dict:
    environment = {key: value for key, value in os.environ.items() if key != "CODEX_AR_EDITION"}
    environment["CODEX_AUTO_RESUME_CODEX_EXE"] = str(scratch / "no-codex.exe")
    for name in ("CAR_NO_REAL_ENGINE", "CAR_NO_POWER_ACTION", "CAR_NO_REAL_POWER", "CAR_NO_REAL_IPC",
                 "CAR_NO_REAL_PROCESSES", "CAR_NO_REAL_SECRETS", "CAR_NO_REAL_NETWORK"):
        environment[name] = "1"
    environment["CAR_NO_REAL_LAUNCH"] = str(scratch / "launch.txt")
    environment["CAR_NO_REAL_REGISTRY"] = str(scratch / "hives")
    environment["CAR_NO_REAL_TOAST"] = str(scratch / "toasts.txt")
    return environment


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
    with tempfile.TemporaryDirectory(prefix="car-rediff-covhost-") as scratch:
        environment = guarded(Path(scratch))
        (Path(scratch) / "hives").mkdir()
        results = {}
        pattern = [part for family in FAMILIES for part in ("-k", family)]
        results["diffs"] = run([sys.executable, "-X", "utf8", str(HERE / "run.py"),
                                *([] if args.no_build else ["--build"]), "--reference", tag,
                                "--reference-python", "bundled", *pattern], env=environment)
        results["car-bin programs"] = run(["cargo", "test", "--locked", "-p", "car-bin", "--test",
                                           "setup_link_programs"], cwd=ROOT / "src" / "rust", env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
