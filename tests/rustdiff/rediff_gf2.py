"""Re-diff seat GF2 against a tag: #70's Goal try, verify and fall back in car-adv (v0.6.27 beta).

    python -X utf8 tests/rustdiff/rediff_gf2.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_gf2.py --reference v0.6.26 --no-build

It says, in order: which of the reference files the try follows changed between v0.6.26 and the tag (`git diff --stat`:
goal_continuation's code, the runtime's ask and P14, the plug, the registry, the journal, M2b's verdict and the automatic
check's grade), then reruns on the bundled 3.14.10, through run.py, the diffs that must stay the tag's with goal
continuation off or measured - the advanced turns (the goal corpus: every send, resume, gate and unloaded step, `sender`
with M2b PASS on the view's engine and with FAIL), the plug, the registry's tables and words, the state's journal, the
codes made, the intended-difference rails - then the Rust tests of the try (car-adv's `goaltry` and `goal` units and the
scenario world `tests/goaltry_world.rs`, F1-F16). The advanced proxy files the try reaches are rerun with
`advproxy/ledger.py --run` (named at the end; run them apart, one process at a time). Exit 0 only when all pass; a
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
    "engine/goal.py", "runtime.py", "plug.py", "registry.py", "state/journal.py", "arming.py", "autocheck.py",
    "measured.py", "engine/foropen.py", "engine/sessions.py"))
BASE = "v0.6.26"
DIFFS = ("diffs_advturns", "diffs_advplug", "diffs_advpolicy", "diffs_advstore", "diffs_advmake", "ntended",
         "ChannelTakeBack")
PROXY = ("test_advanced_goal_set_race.py", "test_advanced_goal_verified_resets.py", "test_advanced_registry.py",
         "test_advanced_other_sessions.py", "test_advanced_queue_for_open.py", "test_advanced_keep_on_every.py",
         "test_advanced_arming.py")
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
    environment.setdefault("CAR_NO_POWER_ACTION", "1")
    environment.setdefault("CODEX_AUTO_RESUME_CODEX_EXE", str(ROOT / "no-such-folder" / "codex.exe"))
    diffs = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag, "--reference-python", "bundled"]
    if not args.no_build:
        diffs.append("--build")
    for pattern in DIFFS:
        diffs += ["-k", pattern]
    results = {"diffs": run(diffs, env=environment)}
    results["car-adv try"] = run(["cargo", "test", "--locked", "-p", "car-adv", "--lib", "--test", "goaltry_world"],
                                 cwd=ROOT / "src" / "advanced" / "rust", env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    print("the advanced proxy files the try reaches (run apart): python -X utf8 tests/rustdiff/advproxy/ledger.py "
          "--run " + " ".join(PROXY))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
