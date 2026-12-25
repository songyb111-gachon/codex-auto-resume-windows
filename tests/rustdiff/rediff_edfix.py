"""Re-diff seat edfix against a tag: the edition an uninstall notes (car-bin `note_edition_left`).

    python -X utf8 tests/rustdiff/rediff_edfix.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_edfix.py --reference v0.6.26 --no-build

It says, in order: which of the files the fix follows changed between v0.6.26 and the tag (`git diff --stat`):
commands/install.py (`_note_edition_left`, `cmd_uninstall`), edition.py (`name`, the package's presence), both
installers' reading of `config\edition-left.txt` (src/setup/python/install.ps1 and the Rust one's twin lines) and
plugin_setup.py's uninstall; then runs diffs_edfix (the uninstall on a standard and an advanced tree, the note's bytes and
the lines) and diffs_cli (the uninstall's other cases) against the tag (`run.py --build`, unless --no-build), the Rust
tests of the note (car-bin `edition_note_tests`), and the installer proof against the real advanced core
(tests/test_rust_edition_left.py, which skips with the build command where the proof core is not built). Exit 0
only when all of them pass; a changed file is printed, not failed on.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = ("src/codex_auto_resume/commands/install.py", "src/codex_auto_resume/edition.py",
            "src/setup/python/install.ps1", "scripts/plugin_setup.py")
BASE = "v0.6.26"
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
    environment["CODEX_AUTO_RESUME_CODEX_EXE"] = r"C:\car-no-such-folder\codex.exe"
    results = {}
    results["diffs"] = run([sys.executable, "-X", "utf8", str(HERE / "run.py"), *([] if args.no_build else ["--build"]),
                            "--reference", tag, "-k", "diffs_edfix", "-k", "diffs_cli"], env=environment)
    results["car-bin note tests"] = run(["cargo", "test", "--locked", "-p", "car-bin", "--lib", "edition_note"],
                                        cwd=ROOT / "src" / "rust", env=environment)
    environment["PYTHONPATH"] = os.pathsep.join((str(ROOT / "src"), str(ROOT / "tests")))
    results["installer proof"] = run([sys.executable, "-X", "utf8", "-m", "unittest", "test_rust_edition_left"],
                                     env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
