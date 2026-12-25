"""Re-diff seat nt-a against a tag: keep_going's and subagent_parent's narrowed routes on a Codex MK or MS has no verdict
for (v0.6.27 beta.2; NARROW-TRY-DESIGN 2.4 SP and 2.5 KG, through seat nu2's local evidence).

    python -X utf8 tests/rustdiff/rediff_nta.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_nta.py --reference v0.6.26 --no-build

It says, in order: which reference files the two narrowings follow changed between v0.6.26 and the tag (`git diff
--stat`: the two engines, their state, the turn and lineage readers, arming's verdict, the registry and the catalogs),
then reruns on the bundled 3.14.10, through run.py, seat nt-a's family (`diffs_advturns_narrowtry_a`: every difference a
named intended entry), the continuation family the plain world must keep EQUAL (`diffs_advturns_cont`) and the
intended-difference rails, then the Rust tests of the two routes (car-adv's `narrowlook` units and
`tests/narrowtry_a.rs`). Every run keeps the CAR_NO_REAL_* guards and a missing codex.exe. Exit 0 only when all pass; a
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
    "engine/keepgoing.py", "engine/subagent.py", "engine/emptyreply.py", "engine/continued.py",
    "state/continuations.py", "state/scoped.py", "codex/turns.py", "codex/lineage.py", "arming.py", "registry.py",
    "measured.py", "compatdata.py", "locales/en.json"))
BASE = "v0.6.26"
DIFFS = ("narrowtry_a", "AdvTurnsContDiff", "ntended")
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
    rust = ROOT / "src" / "advanced" / "rust"
    results["car-adv narrowlook"] = run(
        ["cargo", "test", "--locked", "-p", "car-adv", "--lib", "narrowlook"], cwd=rust, env=environment)
    results["car-adv narrowtry_a"] = run(
        ["cargo", "test", "--locked", "-p", "car-adv", "--test", "narrowtry_a"], cwd=rust, env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
