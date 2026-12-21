"""Re-run seat R2 (stage 3: car-platform's owned handles, safe calls and blocking waits) against a tag.

    python -X utf8 tests/rustdiff/rediff_r2.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_r2.py                        # v0.6.26

The seat changes structure only, so this says which of the reference's Windows files differ between v0.6.26 and the
tag (`git diff --stat v0.6.26 TAG -- src/codex_auto_resume/win ...`), then reruns every diff family that reaches
car-platform's changed modules (run.py, the reference on the bundled Python: the platform diffs and the families of
seats corefix, coreport, coreport2, the Codex homes and the launchers) and car-platform's own tests - the guarded ones
with every guard set, then `tests/inherit.rs` and `tests/waits.rs`, which start programs on purpose, without
CAR_NO_REAL_LAUNCH (as CI runs them). Exit 0 only when all pass. Every run keeps CODEX_AUTO_RESUME_CODEX_EXE at a
missing path, CAR_NO_REAL_ENGINE and CAR_NO_POWER_ACTION; the diffs also CAR_NO_REAL_POWER and CAR_NO_REAL_LAUNCH,
each naming a file of a scratch folder.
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
FOLLOWED = ["src/codex_auto_resume/win", "src/codex_auto_resume/pwsh.py", "src/codex_auto_resume/startup.py",
            "src/codex_auto_resume/shortcut.py", "src/codex_auto_resume/addremove.py", "scripts/watcher_launcher.py",
            "src/advanced/src/codex_auto_resume_advanced/codex/ipc.py",
            "src/advanced/src/codex_auto_resume_advanced/report/flow.py"]
FAMILIES = ["platform_", "coreport", "corefix", "codex_homes", "watcher_launcher", "stdfix_launcher"]


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=BASE)
    parser.add_argument("--no-cargo", action="store_true", help="the diffs only")
    args = parser.parse_args(argv)
    tag = args.reference
    changed = subprocess.run(["git", "diff", "--stat", BASE, tag, "--", *FOLLOWED], cwd=ROOT, capture_output=True,
                             encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("reference files changed from %s to %s:\n%s" % (BASE, tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    with tempfile.TemporaryDirectory(prefix="car-rediff-r2-") as scratch:
        base = dict(os.environ, CAR_NO_REAL_ENGINE="1", CAR_NO_POWER_ACTION="1",
                    CODEX_AUTO_RESUME_CODEX_EXE=str(Path(scratch) / "no-codex" / "codex.exe"))
        base.pop("CODEX_AR_CORE", None)
        base.pop("PYTHONPATH", None)
        guarded = dict(base, CAR_NO_REAL_POWER=str(Path(scratch) / "power.txt"),
                       CAR_NO_REAL_LAUNCH=str(Path(scratch) / "launches.txt"))
        command = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag, "--reference-python",
                   "bundled"]
        for family in FAMILIES:
            command += ["-k", family]
        outcomes = {"diffs": subprocess.run(command, cwd=ROOT, env=guarded, stdin=subprocess.DEVNULL,
                                            creationflags=NO_WINDOW).returncode}
        if not args.no_cargo:
            tests = sorted(path.stem for path in (ROOT / "src/rust/crates/car-platform/tests").glob("*.rs"))
            plain = [each for each in tests if each not in ("inherit", "waits")]
            cargo = ["cargo", "test", "--locked", "--no-fail-fast", "-p", "car-platform"]
            outcomes["car-platform guarded"] = subprocess.run(
                cargo + ["--lib"] + [part for each in plain for part in ("--test", each)], cwd=ROOT / "src" / "rust",
                env=dict(guarded, CARGO_BUILD_JOBS=guarded.get("CARGO_BUILD_JOBS", "4")), stdin=subprocess.DEVNULL,
                creationflags=NO_WINDOW).returncode
            unguarded = dict(guarded)
            unguarded.pop("CAR_NO_REAL_LAUNCH")
            outcomes["car-platform inherit and waits"] = subprocess.run(
                cargo + ["--test", "inherit", "--test", "waits"], cwd=ROOT / "src" / "rust",
                env=dict(unguarded, CARGO_BUILD_JOBS=unguarded.get("CARGO_BUILD_JOBS", "4")),
                stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
        reached = [name for name in ("power.txt", "launches.txt") if (Path(scratch) / name).exists()]
    print("rediff against %s: %s%s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                      for name, code in outcomes.items()),
                                       "; the guards recorded %s" % ", ".join(reached) if reached else ""))
    return 0 if all(code == 0 for code in outcomes.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
