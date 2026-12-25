"""Re-diff seat fix72 against a tag: issue #72, core's errand guard after a claim attached advanced.sqlite.

    python -X utf8 tests/rustdiff/rediff_fix72.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_fix72.py --reference v0.6.26 --no-build

It says, in order: which of the reference files the fix follows changed between v0.6.26 and the tag (`git diff --stat`:
core's errand guard, transaction and ledger, the advanced state's attach and transaction, the claim ledger, the anchor's
start, the forced stop's launch and the resets' carry), then reruns on the bundled 3.14.10, through run.py, the anchor's
diffs (its whole path on the tag's stand-in guard, and on core's real errand guard before a claim, after one - the
INTENDED difference fix72-anchor-after-claim - and after one with a Pause) and the intended differences' rails; then the
Rust tests of the fix (car-store's errand guard with a file attached, car-adv's anchor and the reset message's launch
inside core's guard after a claim). Exit 0 only when all of them pass; a changed file is printed, not failed on.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = ("src/codex_auto_resume/store/plugclaims.py", "src/codex_auto_resume/store/session.py",
            "src/codex_auto_resume/store/ledger.py", "src/codex_auto_resume/engine/__init__.py",
            "src/advanced/src/codex_auto_resume_advanced/state/session.py",
            "src/advanced/src/codex_auto_resume_advanced/ledger.py",
            "src/advanced/src/codex_auto_resume_advanced/engine/anchor.py",
            "src/advanced/src/codex_auto_resume_advanced/engine/usagestop.py",
            "src/advanced/src/codex_auto_resume_advanced/state/resets.py")
BASE = "v0.6.26"
DIFFS = ("AnchorClaimDiff", "AnchorCodeDiff", "Intended")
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
    environment.setdefault("CAR_NO_REAL_POWER", "1")
    environment.setdefault("CAR_NO_REAL_LAUNCH", "1")
    environment.setdefault("CAR_NO_POWER_ACTION", "1")
    environment.setdefault("CODEX_AUTO_RESUME_CODEX_EXE", str(ROOT / "no-such-codex" / "codex.exe"))
    diffs = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag, "--reference-python", "bundled"]
    if not args.no_build:
        diffs.append("--build")
    for pattern in DIFFS:
        diffs += ["-k", pattern]
    results = {"diffs": run(diffs, env=environment)}
    for name, command, folder in (
            ("store errand guard", ["-p", "car-store", "--lib", "plugclaims"], ROOT / "src" / "rust"),
            ("anchor after a claim", ["-p", "car-adv", "--test", "fix72_anchor"], ROOT / "src" / "advanced" / "rust"),
            ("reset message after a claim", ["-p", "car-adv", "--test", "fix72_carry"], ROOT / "src" / "advanced" / "rust")):
        results[name] = run(["cargo", "test", "--locked", *command], cwd=folder, env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
