"""Re-diff gate check 4's scratch half (seat updown) against a tag: v0.6.26 (Python) -> Rust -> back down.

    python -X utf8 tests/rustdiff/rediff_updown.py --reference v0.6.26

tests/test_rust_updown.py fills a v0.6.26 installation through the tag's own code (settings, a recovery in every state,
the advanced arming, schema 4 and 3 variants), updates it with the Rust installer, repairs it, takes it back with the
bootstrap's rule and v0.6.26's own installer, and reads it at each step with both sides' own readers (the bridge's
settings, pending-all, history and advanced-list, the command line's `pending --all --json`); further down it converts
the state through the Rust core for v0.6.14 and v0.6.10. This says which of the files those steps follow differ between
v0.6.26 and the tag (`git diff --stat`) - a change there is one the proofs must still hold over - then runs the module
(both editions; the cargo release build of both workspaces). Exit 0 only when it passes.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BASE = "v0.6.26"
FOLLOWED = ("src/setup/python/install.ps1", "scripts/bootstrap.ps1", "scripts/plugin_setup.py",
            "src/codex_auto_resume/store", "src/codex_auto_resume/settings.py", "src/codex_auto_resume/config.py",
            "src/codex_auto_resume/controlcli.py", "src/codex_auto_resume/control", "src/codex_auto_resume/commands",
            "src/codex_auto_resume/runtime", "src/codex_auto_resume/win/sync.py",
            "src/advanced/src/codex_auto_resume_advanced/arming.py", "src/advanced/src/codex_auto_resume_advanced/state",
            "src/advanced/src/codex_auto_resume_advanced/surfaces.py",
            "src/advanced/src/codex_auto_resume_advanced/compatdata.py")
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=BASE)
    args = parser.parse_args(argv)
    changed = subprocess.run(["git", "diff", "--stat", BASE, args.reference, "--", *FOLLOWED], cwd=ROOT,
                             capture_output=True, encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("followed files changed from %s to %s:\n%s" % (BASE, args.reference, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    tests = {name: value for name, value in os.environ.items() if name.upper() != "CODEX_AR_EDITION"}
    tests["PYTHONPATH"] = os.pathsep.join((str(ROOT / "src"), str(ROOT / "tests")))
    code = subprocess.run([sys.executable, "-X", "utf8", "-m", "unittest", "-v", "test_rust_updown"], cwd=ROOT,
                          stdin=subprocess.DEVNULL, creationflags=NO_WINDOW, env=tests).returncode
    print("rediff against %s: the round trips %s" % (args.reference, "clean" if code == 0 else "DIFFER"))
    return code


if __name__ == "__main__":
    sys.exit(main())
