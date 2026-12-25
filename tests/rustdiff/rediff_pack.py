"""Re-diff the Rust payload's packaging (seat pack) against a tag: the edition audit's (d) on the Rust binaries, the release run.

    python -X utf8 tests/rustdiff/rediff_pack.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_pack.py --reference v0.6.26 --dist build/dist/rust --version 0.6.27-alpha

The packaging is Python tooling and a workflow, with no Rust behind it to run beside the reference: what holds it to the tag
is what the audit is told apart by. In order: the files the audit and the release run follow that differ between the tag and
this tree (`git diff --stat`): the advanced window's sources (its names and literals are what (d) looks for), the standard
catalogs and the core's Python (what the Rust core ports, and so declares), the audit, the builder and the workflow; then,
where both archives are built (`--dist`), (d) on the standard one read twice - by edition_audit's C# rule alone and by the
Rust audit's `Core` - with how many findings each gives (the second must be none; the first is the count the core's own
declarations account for); then the tests: test_rust_release's AuditTests, test_release_rust_payload, test_private_release
and test_edition_audit, standard lane. Exit 0 only when (d) finds nothing and the tests pass; a changed file is listed, not
judged.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SCOPE = ["src/advanced/gui", "src/codex_auto_resume/locales", "src/codex_auto_resume", "src/gui/host.sources", "src/gui/window.sources",
         "scripts/build/edition_audit.py", "scripts/build/rust_edition_audit.py", "scripts/build/rust_release.py", ".github/workflows/release.yml"]
MODULES = ["test_rust_release.AuditTests", "test_release_rust_payload", "test_private_release", "test_edition_audit"]
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


class _NothingDeclared:
    """A core that declares nothing: (d) as it read the Rust binaries before this seat."""

    def rust_all(self, literals):
        return set()

    def csharp(self, entry, literal):
        return False


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default="v0.6.26")
    parser.add_argument("--dist", default=None, help="a folder with both Rust archives (scripts/build/rust_release.py's)")
    parser.add_argument("--version", default=None)
    args = parser.parse_args(argv)
    changed = subprocess.run(["git", "diff", "--stat", args.reference, "--", *SCOPE], cwd=ROOT, capture_output=True,
                             encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("followed files changed since %s:\n%s" % (args.reference, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    answers = {}
    if args.dist:
        sys.path[:0] = [str(ROOT / "scripts" / "build")]
        import rust_edition_audit
        import rust_release
        audit = rust_edition_audit.audit
        version = args.version or rust_release.version()
        standard = Path(args.dist) / rust_release.archive_name("standard", version)
        if not standard.is_file():
            print("missing %s" % standard)
            return 2
        tree, entries = audit.inventory(ROOT), audit.entries(standard)
        before, _ = rust_edition_audit.check_executables(entries, tree, _NothingDeclared())
        now, _ = rust_edition_audit.check_executables(entries, tree)
        print("(d) on %s: %d findings with no core declaration read, %d with the core's (rust_edition_audit.Core)"
              % (standard.name, len(before), len(now)))
        for line in now:
            print("  " + line)
        answers["(d)"] = 1 if now else 0
    answers["tests"] = subprocess.run([sys.executable, "-X", "utf8", "-m", "unittest", *MODULES], cwd=ROOT,
                                      stdin=subprocess.DEVNULL, creationflags=NO_WINDOW,
                                      env=dict(os.environ, PYTHONPATH=os.pathsep.join(("src", "tests")))).returncode
    print("rediff against %s: %s" % (args.reference, ", ".join("%s %s" % (name, "clean" if code == 0 else "DIFFERS")
                                                                for name, code in answers.items())))
    return 0 if not any(answers.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
