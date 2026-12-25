"""Re-diff seat migundo against a tag: a failed migration's Undo gives the Python version a state it reads.

    python -X utf8 tests/rustdiff/rediff_migundo.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_migundo.py --reference v0.6.26 --no-build

It says, in order: which of the reference files the put-back follows changed between v0.6.26 and the tag (`git diff
--stat`): the bootstrap whose tables and Convert-StateForOlder it copies, the store's schema and downgrade, the advanced
state's form, v0.6.26's installer; then reruns the conversion the put-back asks of the core (DowngradeDiff, through
run.py, on the bundled 3.14.10) and the installer proofs that hold the put-back (test_rust_install_undo_state, beside
test_review9_install and test_rust_install, whose stand-ins it uses; the release binaries must be built). Exit 0 only
when all of them pass; a changed file is printed, not failed on.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = ("scripts/bootstrap.ps1", "src/setup/python/install.ps1", "src/codex_auto_resume/store/schema.py",
            "src/codex_auto_resume/store/downgrade.py", "src/codex_auto_resume/store/session.py",
            "src/advanced/src/codex_auto_resume_advanced/state/schema.py")
BASE = "v0.6.26"
DIFFS = ("DowngradeDiff",)
PROOFS = ("test_rust_install_undo_state", "test_review9_install", "test_rust_install")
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
    diffs = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag, "--reference-python", "bundled"]
    if not args.no_build:
        diffs.append("--build")
    for pattern in DIFFS:
        diffs += ["-k", pattern]
    results = {"diffs": run(diffs, env=environment)}
    environment["PYTHONPATH"] = os.pathsep.join((str(ROOT / "src"), str(ROOT / "tests")))
    results["installer proofs"] = run([sys.executable, "-X", "utf8", "-m", "unittest", *PROOFS], env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
