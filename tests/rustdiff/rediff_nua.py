"""Re-diff seat nu-a against a tag: an error tag this version does not know, corroborated as a usage limit by the usage at
the failure's time (v0.6.27 beta; NO-UPKEEP-PLAN NU6, DECISIONS.md "The no-upkeep plan's questions" Q6).

    python -X utf8 tests/rustdiff/rediff_nua.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_nua.py --reference v0.6.26 --no-build

It says, in order: which reference files the change follows changed between v0.6.26 and the tag (`git diff --stat`: the
classifier, the turn normalizer and the failure payload, the history reader's reset hint and rollout scan, the engine's
detection and the watcher's self-check), then reruns on the bundled 3.14.10, through run.py, the unknown-tag scenarios
(`diffs_engine_nu6`: seven EQUAL to the tag trace for trace, three INTENDED), the whole engine corpus and random walks
(`diffs_engine`, every other engine family), the classifier's and the readers' diffs, the watcher's loop and the
intended-difference rails, then the seat's Rust tests (car-policy `nu6_corroboration`, car-codex `nu6_failure_snapshot`).
Exit 0 only when all pass; a changed file is printed, not failed on.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = tuple("src/codex_auto_resume/" + name for name in (
    "failures.py", "codex/values.py", "codex/payload.py", "codex/history.py", "codex/rollout.py", "codex/usage.py",
    "engine/detect.py", "runtime/loop.py"))
BASE = "v0.6.26"
DIFFS = ("diffs_engine", "diffs_classify", "diffs_codex", "diffs_watcher_loop", "ntended")
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
GUARDS = ("CAR_NO_REAL_ENGINE", "CAR_NO_REAL_POWER", "CAR_NO_POWER_ACTION", "CAR_NO_REAL_LAUNCH",
          "CAR_NO_REAL_PROCESSES", "CAR_NO_REAL_SECRETS", "CAR_NO_REAL_NETWORK")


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
    results["car-policy nu6_corroboration"] = run(
        ["cargo", "test", "--locked", "-p", "car-policy", "--test", "nu6_corroboration"], cwd=ROOT / "src" / "rust",
        env=environment)
    results["car-codex nu6_failure_snapshot"] = run(
        ["cargo", "test", "--locked", "-p", "car-codex", "--test", "nu6_failure_snapshot"], cwd=ROOT / "src" / "rust",
        env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
