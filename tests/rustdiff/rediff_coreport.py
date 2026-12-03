"""Re-run seat coreport (the command line's engine calls, `run --once`, the cancel's toast and PlanProbe's non-finite
numbers on the Rust core) against a tag: the final's one command.

    python -X utf8 tests/rustdiff/rediff_coreport.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_coreport.py                        # v0.6.26

This says which of the reference files the seat ports differ between v0.6.26 and the tag (`git diff --stat v0.6.26
TAG`), runs the seat's diffs (tests/rustdiff/diffs_coreport.py through run.py, the reference on the bundled Python),
and on the Rust core (CODEX_AR_CORE=rust, both workspaces' release builds needed) the tests the seat made pass:
test_cli's `run --once` with no engine and test_notice_stay (through plans/proof/gui_lock.sh where it is there).
Exit 0 only when all pass. CODEX_AUTO_RESUME_CODEX_EXE is kept at a missing path and CAR_NO_REAL_ENGINE=1.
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
BASE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
STOOD_FOR = ["src/codex_auto_resume/runtime/app.py", "src/codex_auto_resume/runtime/loop.py",
             "src/codex_auto_resume/commands/status.py", "src/codex_auto_resume/commands/watcher.py",
             "src/codex_auto_resume/commands/base.py", "src/codex_auto_resume/compat/views.py",
             "src/codex_auto_resume/compat/cache.py", "src/codex_auto_resume/compat/probes.py",
             "src/codex_auto_resume/config.py", "src/codex_auto_resume/notifier.py", "src/codex_auto_resume/notify.py",
             "src/codex_auto_resume/notice_kinds.py", "src/codex_auto_resume/notice_card.py"]
RUST_CORE = ["test_cli.CliTests.test_run_once_without_engine_fails_closed", "test_notice_stay"]
GUI_LOCK = ROOT.parent / "plans" / "proof" / "gui_lock.sh"


def git_bash():
    """Git's bash.exe from PATH (never System32's, which is WSL's and cannot read a C:/ path), or None."""
    for folder in os.environ.get("PATH", "").split(os.pathsep):
        found = Path(folder) / "bash.exe"
        if folder and "system32" not in folder.lower() and found.is_file():
            return str(found)
    return None


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=BASE)
    args = parser.parse_args(argv)
    tag = args.reference
    changed = subprocess.run(["git", "diff", "--stat", BASE, tag, "--", *STOOD_FOR], cwd=ROOT, capture_output=True,
                             encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("reference files changed from %s to %s:\n%s" % (BASE, tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    with tempfile.TemporaryDirectory(prefix="car-rediff-coreport-") as scratch:
        environment = dict(os.environ, CAR_NO_REAL_ENGINE="1", CAR_NO_POWER_ACTION="1",
                           CODEX_AUTO_RESUME_CODEX_EXE=str(Path(scratch) / "no-codex" / "codex.exe"))
        environment.pop("CODEX_AR_CORE", None)
        environment.pop("PYTHONPATH", None)
        diffs = subprocess.run([sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag,
                                "--reference-python", "bundled", "-k", "coreport"], cwd=ROOT, env=environment,
                               stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
        rust = dict(environment, CODEX_AR_CORE="rust", PYTHONPATH=os.pathsep.join(("src", "tests")))
        command = [sys.executable, "-X", "utf8", "-m", "unittest", *RUST_CORE]
        bash = git_bash()
        if GUI_LOCK.is_file() and bash is not None:
            command = [bash, GUI_LOCK.as_posix(), *command]
        core = subprocess.run(command, cwd=ROOT, env=rust, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
    print("rediff against %s: diffs %s, rust core %s" % (tag, "OK" if diffs == 0 else "FAILED",
                                                        "OK" if core == 0 else "FAILED"))
    return 0 if diffs == 0 and core == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
