"""Re-diff seat nu2 against a tag: the per-engine local evidence store (v0.6.27 beta; NO-UPKEEP-PLAN NU2,
NARROW-TRY-DESIGN section 3's `engine/localproof.rs`).

    python -X utf8 tests/rustdiff/rediff_nu2.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_nu2.py --reference v0.6.26 --no-build

The store has no reference (v0.6.26 keeps no local evidence and narrows every part a measurement has not passed on the
engine in force). What the seat must leave EQUAL is everything else: the statement and every advanced answer in every
world that keeps no evidence, and in the product's where nothing was seen. So it says, in order: which reference files
the narrowing and the statement follow changed between v0.6.26 and the tag (`git diff --stat`: arming's verdict,
warnings and statement, the registry's parts, the seven narrowed capabilities' code, the measured table and the data's
overlay), then reruns on the bundled 3.14.10, through run.py, every advanced family (`diffs_adv*`: arming, the
statement and listing, the surfaces, the plug, the turns, the store) and the intended-difference rails, then the Rust
tests of the store (car-adv's `localproof` units and `tests/localproof_statement.rs`). Exit 0 only when all pass; a
changed file is printed, not failed on.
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
    "arming.py", "registry.py", "statement.py", "measured.py", "compatdata.py", "autocheck.py",
    "engine/credits.py", "engine/keepgoing.py", "engine/parallel.py", "engine/subagent.py", "engine/analytics.py",
    "control/prompts.py", "control/account.py", "control/analytics.py", "engine/goal.py", "state/scoped.py"))
BASE = "v0.6.26"
DIFFS = ("diffs_adv", "ntended")
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
GUARDS = ("CAR_NO_REAL_ENGINE", "CAR_NO_REAL_POWER", "CAR_NO_POWER_ACTION", "CAR_NO_REAL_LAUNCH",
          "CAR_NO_REAL_PROCESSES", "CAR_NO_REAL_SECRETS", "CAR_NO_REAL_NETWORK", "CAR_NO_REAL_REGISTRY",
          "CAR_NO_REAL_TOAST", "CAR_NO_REAL_IPC")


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
    results["car-adv localproof"] = run(
        ["cargo", "test", "--locked", "-p", "car-adv", "--lib", "localproof"], cwd=ROOT / "src" / "advanced" / "rust",
        env=environment)
    results["car-adv statement"] = run(
        ["cargo", "test", "--locked", "-p", "car-adv", "--test", "localproof_statement"],
        cwd=ROOT / "src" / "advanced" / "rust", env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
