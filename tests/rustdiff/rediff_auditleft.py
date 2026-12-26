"""Re-diff seat auditleft against a tag: the maintainer's audit answers O4 (the power card's line and its words), O1 (an
expired document's fail said so) and O2 (a failed pick over watcher-running 1).

    python -X utf8 tests/rustdiff/rediff_auditleft.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_auditleft.py --reference v0.6.26 --no-build

It says which reference files these follow changed between v0.6.26 and the tag (the bootstrap, the power card, the
catalogs, the compatibility data, plugin_setup), then reruns through run.py on the bundled 3.14.10 O4WordsDiff, SetupDiff
(O2's failed pick), the bridge families (which take out only the word's bytes), diffs_audit0 and the intended file's own
rails; then the Rust tests (car-words' beta words, car-adv's O1 tests). Exit 0 only when all pass; a changed file is
printed, not failed on.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = ("scripts/bootstrap.ps1", "scripts/plugin_setup.py", "src/gui/SettingsPower.cs", "src/codex_auto_resume/locales",
            "src/codex_auto_resume/control/poweraction.py",
            "src/advanced/src/codex_auto_resume_advanced/compatdata.py",
            "src/advanced/src/codex_auto_resume_advanced/arming.py",
            "src/advanced/src/codex_auto_resume_advanced/locales")
BASE = "v0.6.26"
DIFFS = ("O4WordsDiff", "SetupDiff", "diffs_bridge", "diffs_audit0", "Intended")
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
    diffs = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag, "--reference-python", "bundled"]
    if not args.no_build:
        diffs.append("--build")
    for pattern in DIFFS:
        diffs += ["-k", pattern]
    results = {"diffs": run(diffs, env=environment)}
    for name, command, workspace in (("words beta", ["-p", "car-words", "--lib", "beta"], "rust"),
                                     ("adv o1", ["-p", "car-adv-codex", "-p", "car-adv-policy", "--lib", "o1_"], "src/advanced/rust")):
        results[name] = run(["cargo", "test", "--locked", *command], cwd=ROOT / workspace, env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
