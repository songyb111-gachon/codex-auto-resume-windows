"""Re-diff seat portfixc against a tag: setup with no profile and the nesting limit in owns_home / display_name / the sweep.

    python -X utf8 tests/rustdiff/rediff_portfixc.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_portfixc.py --reference v0.6.26 --no-build

It says, in order: which of the Python files the fixes follow changed between v0.6.26 and the tag (`git diff --stat`:
plugin_setup.py's runtime_home and its commands, config.py's owns_home, addremove.py's display_name, setaside.py's sweep,
the watcher loop's start); then runs the seat's diffs (`run.py --build --reference TAG -k diffs_portfixc`, which holds
NoProfile, DeepRunRecord, DeepManifest, DeepSweep and DeepReport) and the two older ones the seat extended
(`-k WatchLoopDiff`, `-k SweepDiff`), and the table and unit tests of the crates it touched (car-bin's table, car-config's
and car-platform's libraries). Exit 0 only when all are clean; a file that changed is printed, not failed on - the diffs
decide.
"""
from __future__ import annotations

import argparse
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = ("scripts/plugin_setup.py", "src/codex_auto_resume/config.py", "src/codex_auto_resume/addremove.py",
            "src/codex_auto_resume/setaside.py", "src/codex_auto_resume/runtime/loop.py", "src/codex_auto_resume/cli.py",
            "scripts/watcher_launcher.py", "src/codex_auto_resume/win/sync.py", "src/codex_auto_resume/win/homelock.py",
            "src/codex_auto_resume/shortcut.py", "src/codex_auto_resume/runtime/app.py")
BASE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
CARGO_TESTS = (("car-bin", "--test", "table"), ("car-config", "--lib"), ("car-platform", "--lib"),
               ("car-platform", "--test", "no_home"), ("car-watcher", "--lib", "without_a_profile"))


def run(*argv, cwd=ROOT) -> int:
    return subprocess.run(list(map(str, argv)), cwd=cwd, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode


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
    build = [] if args.no_build else ["--build"]
    answers = {"seat diffs": run(sys.executable, "-X", "utf8", HERE / "run.py", *build, "--reference", tag,
                                 "-k", "diffs_portfixc", "-k", "WatchLoopDiff", "-k", "SweepDiff")}
    for package, *selector in CARGO_TESTS:
        answers["%s %s" % (package, " ".join(selector))] = run("cargo", "test", "--locked", "-p", package, *selector,
                                                               cwd=ROOT / "src" / "rust")
    print("rediff against %s: %s" % (tag, ", ".join("%s %s" % (name, "clean" if code == 0 else "DIFFERS")
                                                    for name, code in answers.items())))
    return 0 if not any(answers.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
