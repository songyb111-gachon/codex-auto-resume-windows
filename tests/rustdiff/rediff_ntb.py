"""Re-diff seat nt-b against a tag: reset_credit, parallel_dispatch and account_switch on a Codex their measurement
did not pass on (v0.6.27 beta.2; NARROW-TRY-DESIGN 2.1, 2.2, 2.7; DECISIONS.md "The seven narrowed capabilities").

    python -X utf8 tests/rustdiff/rediff_ntb.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_ntb.py --reference v0.6.26 --no-build

It says which reference files the three narrowings follow changed between v0.6.26 and the tag (`git diff --stat`:
the three capabilities' code, arming's verdict, the measured table and the data's overlay, the advanced locales),
then reruns on the bundled 3.14.10, through run.py, the seat's family (`diffs_advnarrow_b`: every difference an entry
of intended.json, every other case EQUAL), the families that drive the same three codes in v0.6.26's world
(`diffs_advusage`, `diffs_advturns_small`, `diffs_advsurface`, `diffs_advfixb`) and the intended-difference rails,
then the seat's Rust tests (`narrowtry_credit`, `narrowtry_parallel`, `narrowtry_account`, car-adv's `narrowed`
units). Exit 0 only when all pass; a changed file is printed, not failed on. The guards are set as the seat's runs
set them; CAR_NO_REAL_REGISTRY, CAR_NO_REAL_TOAST and CAR_NO_REAL_IPC are left to the shim (an absolute folder and a
file, which "1" is not).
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
    "arming.py", "measured.py", "compatdata.py", "engine/credits.py", "engine/resetwatch.py", "engine/parallel.py",
    "control/account.py", "codex/account.py", "codex/restart.py", "state/scoped.py", "locales/en.json"))
BASE = "v0.6.26"
DIFFS = ("advnarrow_b", "diffs_advusage", "advturns_small", "diffs_advsurface", "diffs_advfixb", "ntended")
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
    for name, target in (("narrowed", ["--lib", "narrowed"]), ("credit", ["--test", "narrowtry_credit"]),
                         ("parallel", ["--test", "narrowtry_parallel"]), ("account", ["--test", "narrowtry_account"])):
        results["car-adv " + name] = run(["cargo", "test", "--locked", "-p", "car-adv", *target],
                                         cwd=ROOT / "src" / "advanced" / "rust", env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
