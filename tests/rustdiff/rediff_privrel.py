"""Re-diff the release flow's repository-neutral parts (seat privrel) against a tag: the one command the v0.6.26 final is checked with.

    python -X utf8 tests/rustdiff/rediff_privrel.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_privrel.py                      # reference.TAG

The release flow is Python tooling and workflow files, with no Rust behind it, so there is no Rust side to run beside the reference. What
this holds is the port rule for the part that did change: the release notes the script writes with no `--repository` are the
tag's, byte for byte, for every entry of the tag's changelog (the public repository's links as ever), and the files that carry
the repository are listed as they changed since the tag. In order: the scope files that differ between the tag and this tree
(`git diff --stat`), then the notes of every entry of the tag's `docs/CHANGELOG.md` made by the tag's `build/release_notes.py` and by
this tree's, compared; then `tests/test_private_release.py` and the modules that read the workflows, standard lane. Exit 0 only when every notes text is equal and the tests pass.

A changed file is listed, not judged: the comparison and the tests say whether the flow still equals it.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SCOPE = [".github/workflows", "build", "scripts/build/release_notes.py", "scripts/build/make_release.py", "scripts/build/make_setup.py", "scripts/release.json",
         "scripts/bootstrap.ps1"]
MODULES = ["test_private_release", "test_release_notes_bound", "test_build_tooling_audit", "test_workflow_privilege",
           "test_convergence"]
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, encoding="utf-8", errors="replace",
                          creationflags=NO_WINDOW)


def notes_function(source: str, folder: str = "scripts/build"):
    """`notes` of a release_notes.py's text, run as the file it was in `folder` (its root is this tree, its imports this tree's tools)."""
    path = ROOT / folder / "release_notes.py"
    namespace = {"__name__": "release_notes_compared", "__file__": str(path)}
    exec(compile(source, str(path), "exec"), namespace)
    return namespace["notes"]


def made(notes, changelog: str, version: str):
    """What `notes` makes for `version`: its text, or the way it refuses, so a refusal is compared too."""
    try:
        return "ok", notes(changelog, version)
    except (ValueError, SystemExit) as refused:
        return type(refused).__name__, str(refused)


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=None)
    args = parser.parse_args(argv)
    tag = args.reference
    if tag is None:
        sys.path[:0] = [str(ROOT / "src"), str(ROOT / "tests")]
        from rustdiff import reference
        tag = reference.TAG
    changed = git("diff", "--stat", tag, "--", *SCOPE)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("release-flow files changed since %s:\n%s" % (tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()

    old_script = git("show", "%s:build/release_notes.py" % tag)
    old_log = git("show", "%s:docs/CHANGELOG.md" % tag)
    if old_script.returncode != 0 or old_log.returncode != 0:
        print("%s has no build/release_notes.py or docs/CHANGELOG.md: %s" % (tag, (old_script.stderr or old_log.stderr).strip()))
        return 2
    sys.path[:0] = [str(ROOT / "scripts" / "build")]
    old = notes_function(old_script.stdout, "build")
    new = notes_function((ROOT / "scripts" / "build" / "release_notes.py").read_text(encoding="utf-8"))
    versions = re.findall(r"(?m)^## v(\d+\.\d+\.\d+(?:-[\w.]+)?)" + chr(92) + "b", old_log.stdout)
    results = {version: (made(old, old_log.stdout, version), made(new, old_log.stdout, version)) for version in versions}
    differing = [version for version, (was, now) in results.items() if was != now]
    produced = sum(1 for was, _ in results.values() if was[0] == "ok" and was[1])
    if produced < 40:
        print("only %d of %d entries made notes with the tag's script: the comparison proves too little" % (produced, len(versions)))
        return 1
    print("release notes of %d entries (%d made), the tag's script and this tree's: %s"
          % (len(versions), produced, "equal" if not differing else "DIFFER at " + ", ".join(differing)))
    if differing:
        return 1

    tests = subprocess.run([sys.executable, "-X", "utf8", "-m", "unittest", *MODULES], cwd=ROOT, stdin=subprocess.DEVNULL,
                           env=dict(os.environ, PYTHONPATH="src%stests" % os.pathsep),
                           creationflags=NO_WINDOW).returncode
    print("rediff against %s: tests %s" % (tag, "pass" if tests == 0 else "FAIL"))
    return 0 if tests == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
