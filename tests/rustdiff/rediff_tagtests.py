"""Re-check v0.6.26's own test files against a tag and the Rust twins of the checks they lost (seat gate2twin).

    python -X utf8 tests/rustdiff/rediff_tagtests.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_tagtests.py --reference v0.6.26 --cargo      # and the twins cargo runs

Not a diff of Rust beside the reference: what holds the tag's tests is the amendment list (tests/tag_amendments.json).
In order: every tag file under tests/ and src/advanced/tests/ (tests/rustdiff left out) that was edited, deleted or renamed
since the tag (`git diff --stat --diff-filter=MDR`, so a new difference shows before it is judged); then
test_tag_amendments (each is the tag's, dev's, amended by a named decision, restored by its seat, or retired by D8)
and test_rust_launcher_twins, standard lane; with
`--cargo`, the twins' cargo tests (car-bin's mcp_launcher_image, car-legacy's no_interpreter). The hook launcher's
two-builds twin is src/advanced/rust/tools/check_rebuild.sh, a release build of every workspace: run it on its own.
Exit 0 only when every part passes; a changed file is listed, not judged.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
MODULES = ["test_tag_amendments", "test_rust_launcher_twins"]
CARGO = (("car-bin", "mcp_launcher_image"), ("car-legacy", "no_interpreter"))
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default="v0.6.26")
    parser.add_argument("--cargo", action="store_true", help="also run the twins' cargo tests in src/rust/")
    args = parser.parse_args(argv)
    changed = subprocess.run(["git", "diff", "--stat", "--diff-filter=MDR", args.reference, "--", "tests",
                              "src/advanced/tests", ":(exclude)tests/rustdiff"], cwd=ROOT, capture_output=True, encoding="utf-8",
                             errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("tag test files changed since %s:\n%s" % (args.reference, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    environment = dict(os.environ, PYTHONPATH=os.pathsep.join(("src", "tests")))
    environment.pop("CODEX_AR_EDITION", None)
    answers = {"tests": subprocess.run([sys.executable, "-X", "utf8", "-m", "unittest", *MODULES], cwd=ROOT,
                                       stdin=subprocess.DEVNULL, creationflags=NO_WINDOW, env=environment).returncode}
    if args.cargo:
        bash = shutil.which("bash")
        packages = " ".join("-p %s --test %s" % pair for pair in CARGO)
        answers["cargo"] = subprocess.run([bash, "-c", ". tools/rustflags.sh && cargo test --locked " + packages],
                                          cwd=ROOT / "src" / "rust", stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
    print("rediff against %s: %s" % (args.reference, ", ".join("%s %s" % (name, "clean" if code == 0 else "DIFFERS")
                                                                for name, code in answers.items())))
    return 0 if not any(answers.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
