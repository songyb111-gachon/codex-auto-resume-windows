"""Re-diff seat nu-b against a tag: the no-upkeep answers NU7 (the advanced data's expiry is a label) and NU9 (a capability
not kept on stays on across a Codex update the automatic check found clean) - v0.6.27 beta.2, DECISIONS.md "The no-upkeep
plan's questions" Q4 and Q7.

    python -X utf8 tests/rustdiff/rediff_nub.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_nub.py --reference v0.6.26 --no-build

It says, in order: which reference files the two answers follow changed between v0.6.26 and the tag (`git diff --stat`:
the data's reading and adoption, arming's standing and its tripwires, the automatic check's record, the page's turn-on
words), then reruns on the bundled 3.14.10, through run.py, the seat's own diffs (`diffs_nub`: every difference an
intended entry, every neighbouring case equal), the families those answers sit in (the data: CompatDataDiff and
diffs_audit0's O1; arming: ArmingPureDiff and diffs_advpolicy_arming; the surfaces and Diagnostics: diffs_advsurface)
and the intended-difference rails, then the seat's Rust tests (car-adv's compatdata and nu9 units and
tests/nub_upkeep.rs). Exit 0 only when all pass; a changed file is printed, not failed on.

Every run keeps CODEX_AUTO_RESUME_CODEX_EXE at a missing path and the CAR_NO_REAL_* guards ENGINE, POWER, LAUNCH,
PROCESSES, SECRETS and NETWORK set; REGISTRY, TOAST and IPC are the shim's to set (car-platform's own guard tests want
them unset at their start).
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PACKAGE = "src/advanced/src/codex_auto_resume_advanced/"
FOLLOWED = tuple(PACKAGE + name for name in (
    "compatdata.py", "arming.py", "autocheck.py", "surfaces.py", "vocabulary.py", "locales/en.json")) + (
    "src/advanced/gui/AdvancedPage.cs", "src/advanced/gui/AdvancedKeepOn.cs", "scripts/bootstrap.ps1")
BASE = "v0.6.26"
DIFFS = ("diffs_nub", "ntended", "CompatDataDiff", "diffs_audit0", "ArmingPureDiff", "diffs_advpolicy_arming",
         "diffs_advsurface")
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
GUARDS = ("CAR_NO_REAL_ENGINE", "CAR_NO_REAL_POWER", "CAR_NO_REAL_LAUNCH", "CAR_NO_REAL_PROCESSES",
          "CAR_NO_REAL_SECRETS", "CAR_NO_REAL_NETWORK")
RUST = (("car-adv-codex compatdata", ["-p", "car-adv-codex", "--lib", "compatdata"]),
        ("car-adv-policy nu9", ["-p", "car-adv-policy", "--lib", "nu9"]),
        ("car-adv nub_upkeep", ["-p", "car-adv", "--test", "nub_upkeep"]))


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
    for guard in GUARDS:
        environment.setdefault(guard, "1")
    environment.setdefault("CODEX_AUTO_RESUME_CODEX_EXE", str(ROOT / "no-such-folder" / "codex.exe"))
    diffs = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag, "--reference-python", "bundled"]
    if not args.no_build:
        diffs.append("--build")
    for pattern in DIFFS:
        diffs += ["-k", pattern]
    results = {"diffs": run(diffs, env=environment)}
    for name, target in RUST:
        results[name] = run(["cargo", "test", "--locked", *target], cwd=ROOT / "src" / "advanced" / "rust",
                            env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    raise SystemExit(main())
