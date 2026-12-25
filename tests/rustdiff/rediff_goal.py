"""Re-diff seat GF4 against a tag: #70's diffs and ledger - goal_continuation on a Codex M2b was not made on (v0.6.27 beta).

    python -X utf8 tests/rustdiff/rediff_goal.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_goal.py --reference v0.6.26 --no-build
    python -X utf8 tests/rustdiff/rediff_goal.py --reference v0.6.26 --ledger

It says, in order: which of the files the Goal try is judged against changed between v0.6.26 and the tag (`git diff --stat`:
goal_continuation's code and the code it asks - the runtime's ask and P14, the plug, the registry, the journal, M2b's
verdict, the automatic check's grade, the other continuations' P5 and P16 - and the tests whose lines the ledger holds:
test_advanced_goal.py and its neighbours), then reruns on the bundled 3.14.10, through run.py, the goal try's diffs
(`diffs_advturns_goaltry`: every step, call and journal row of F1-F13 judged EQUAL or INTENDED, every other table equal),
the goal corpus of `diffs_advturns_cont` that must stay the tag's, the intended-difference rails, and then car-adv's own
tests of the try (`goaltry_world`, F1-F16, and `goaltry_claim`, the try after a recovery claim attached advanced.sqlite).
`--ledger` also runs the advanced proxy ledger for the goal files, one process at a time. Exit 0 only when all pass; a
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
    "engine/goal.py", "engine/markerfree.py", "engine/foropen.py", "engine/sessions.py", "runtime.py", "plug.py",
    "registry.py", "state/journal.py", "arming.py", "autocheck.py", "measured.py", "measure.py",
    "codex/goals.py", "codex/protocol.py")) + (
    "src/advanced/tests/test_advanced_goal.py", "src/advanced/tests/test_advanced_goal_set_race.py",
    "src/advanced/tests/test_advanced_goal_verified_resets.py", "src/advanced/tests/test_advanced_p16_where.py",
    "src/advanced/tests/test_advanced_channel_consent.py")
BASE = "v0.6.26"
DIFFS = ("goaltry", "AdvTurnsContDiff", "ntended")
LEDGER = ("test_advanced_goal.py", "test_advanced_goal_set_race.py", "test_advanced_goal_verified_resets.py",
          "test_advanced_p16_where.py", "test_advanced_channel_consent.py")
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def run(command, cwd=ROOT, env=None) -> int:
    return subprocess.run(command, cwd=cwd, env=env, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=None)
    parser.add_argument("--no-build", action="store_true", help="run the diffs on the binaries already built")
    parser.add_argument("--ledger", action="store_true", help="also run the goal files' advanced proxy ledger lines")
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
    print("files the Goal try is judged against, changed from %s to %s:\n%s" % (
        BASE, tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    environment = {key: value for key, value in os.environ.items() if key != "CODEX_AR_EDITION"}
    environment.setdefault("CAR_NO_REAL_ENGINE", "1")
    environment.setdefault("CAR_NO_REAL_POWER", "1")
    environment.setdefault("CAR_NO_REAL_LAUNCH", "1")
    environment.setdefault("CAR_NO_POWER_ACTION", "1")
    environment.setdefault("CODEX_AUTO_RESUME_CODEX_EXE", str(ROOT / "no-such-folder" / "codex.exe"))
    diffs = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag, "--reference-python", "bundled"]
    if not args.no_build:
        diffs.append("--build")
    for pattern in DIFFS:
        diffs += ["-k", pattern]
    results = {"diffs": run(diffs, env=environment)}
    results["car-adv try"] = run(["cargo", "test", "--locked", "-p", "car-adv", "--test", "goaltry_world", "--test",
                                  "goaltry_claim"], cwd=ROOT / "src" / "advanced" / "rust", env=environment)
    if args.ledger:
        results["ledger"] = run([sys.executable, "-X", "utf8", str(HERE / "advproxy" / "ledger.py"), "--run", *LEDGER],
                                env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    if not args.ledger:
        print("the goal files' advanced proxy ledger lines (run apart, one process at a time): python -X utf8 "
              "tests/rustdiff/advproxy/ledger.py --run " + " ".join(LEDGER))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
