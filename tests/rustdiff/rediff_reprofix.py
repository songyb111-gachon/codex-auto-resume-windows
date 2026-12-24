"""Re-check that the advanced programs are the same bytes from any checkout folder (seat reprofix).

    python -X utf8 tests/rustdiff/rediff_reprofix.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_reprofix.py --reference v0.6.26 --rebuild    # and the release builds

Not a diff of Rust beside the reference: v0.6.26's C# hook launcher was the same bytes from two folders (its
test_two_builds_are_the_same_bytes_once_normalised), and the Rust programs must not do worse. In order: the scope files
changed since the reference (the build's own files: both rustflags.sh, tools/metaseed.rs, check_rebuild.sh, profile_scan.py,
both .cargo/config.toml, the workspace manifests that reach the standard crates by path), so a new difference shows before
it is judged; then profile_scan.py's planted cases, check_groundwork.py, and the wrapper's cargo test (car-adv-bin's
metaseed); with `--rebuild`, check_rebuild.sh with CAR_REBUILD_ADVANCED_ELSEWHERE=1 - every workspace built in release,
the advanced one in three folders, an hour or more: run it detached. Exit 0 only when every part passes.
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
SCOPE = ["src/rust/tools/rustflags.sh", "src/advanced/rust/tools", "src/rust/.cargo/config.toml", "src/advanced/rust/.cargo/config.toml",
         "src/rust/Cargo.toml", "src/advanced/rust/Cargo.toml", "src/advanced/rust/crates/*/Cargo.toml",
         "src/advanced/rust/crates/car-adv-bin/tests/metaseed.rs"]
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def run(command, cwd, **extra) -> int:
    return subprocess.run(command, cwd=cwd, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW, **extra).returncode


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default="v0.6.26")
    parser.add_argument("--rebuild", action="store_true", help="also run check_rebuild.sh with the advanced build elsewhere")
    args = parser.parse_args(argv)
    changed = subprocess.run(["git", "diff", "--stat", args.reference, "--", *SCOPE], cwd=ROOT, capture_output=True,
                             encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("scope files changed since %s:\n%s" % (args.reference, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    bash = shutil.which("bash")
    answers = {
        "profile scan": run([sys.executable, "src/advanced/rust/tools/profile_scan.py", "--self-test"], ROOT),
        "groundwork": run([sys.executable, "-X", "utf8", "src/rust/tools/check_groundwork.py"], ROOT),
        "metaseed": run(["cargo", "test", "--locked", "-p", "car-adv-bin", "--test", "metaseed"], ROOT / "src" / "advanced" / "rust"),
    }
    if args.rebuild:
        answers["rebuild"] = run([bash, "src/advanced/rust/tools/check_rebuild.sh", "HEAD"], ROOT,
                                 env=dict(os.environ, CAR_REBUILD_ADVANCED_ELSEWHERE="1"))
    print("rediff against %s: %s" % (args.reference, ", ".join("%s %s" % (name, "clean" if code == 0 else "DIFFERS")
                                                                for name, code in answers.items())))
    return 0 if not any(answers.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
