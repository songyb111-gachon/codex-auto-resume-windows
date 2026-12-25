"""Re-run seat coreport2 (the command line's SystemOutside seams: the app's pairing, whether the app runs, the Restart
Manager, the history, the engine's signature, the power stop and the Dashboard's openers, `run`'s stderr) against a
tag: the final's one command.

    python -X utf8 tests/rustdiff/rediff_coreport2.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_coreport2.py                        # v0.6.26

This says which of the reference files the seat ports differ between v0.6.26 and the tag (`git diff --stat v0.6.26
TAG`), then runs the seat's diffs (tests/rustdiff/diffs_coreport2.py through run.py, the reference on the bundled
Python). Exit 0 only when they pass. Every run keeps CODEX_AUTO_RESUME_CODEX_EXE at a missing path, CAR_NO_REAL_ENGINE,
CAR_NO_POWER_ACTION, and the seat's two guards: CAR_NO_REAL_POWER and CAR_NO_REAL_LAUNCH, each naming a file of a
scratch folder (car-platform realworld: a power action or a window of ours is refused there and recorded).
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
STOOD_FOR = ["src/codex_auto_resume/commands/status.py", "src/codex_auto_resume/commands/watcher.py",
             "src/codex_auto_resume/commands/base.py", "src/codex_auto_resume/runtime/app.py",
             "src/codex_auto_resume/codex/pairing.py", "src/codex_auto_resume/codex/transport.py",
             "src/codex_auto_resume/codex/source.py", "src/codex_auto_resume/codex/schema.py",
             "src/codex_auto_resume/win/inventory.py", "src/codex_auto_resume/win/authenticode.py",
             "src/codex_auto_resume/notifier.py", "src/codex_auto_resume/notice_uris.py",
             "src/codex_auto_resume/control/poweraction.py", "src/codex_auto_resume/ui/tray/dashboard.py",
             "src/codex_auto_resume/logbook.py", "src/setup/python/install.ps1"]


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
    with tempfile.TemporaryDirectory(prefix="car-rediff-coreport2-") as scratch:
        environment = dict(os.environ, CAR_NO_REAL_ENGINE="1", CAR_NO_POWER_ACTION="1",
                           CAR_NO_REAL_POWER=str(Path(scratch) / "power.txt"),
                           CAR_NO_REAL_LAUNCH=str(Path(scratch) / "launches.txt"),
                           CODEX_AUTO_RESUME_CODEX_EXE=str(Path(scratch) / "no-codex" / "codex.exe"))
        environment.pop("CODEX_AR_CORE", None)
        environment.pop("PYTHONPATH", None)
        diffs = subprocess.run([sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag,
                                "--reference-python", "bundled", "-k", "coreport2"], cwd=ROOT, env=environment,
                               stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
        reached = [name for name in ("power.txt", "launches.txt") if (Path(scratch) / name).exists()]
    print("rediff against %s: diffs %s%s" % (tag, "OK" if diffs == 0 else "FAILED",
                                            "; the guards recorded %s" % ", ".join(reached) if reached else ""))
    return 0 if diffs == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
