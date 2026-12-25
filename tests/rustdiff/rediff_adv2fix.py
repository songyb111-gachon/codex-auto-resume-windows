"""Re-diff seat adv2fix's fix (REVIEW-adv2 P1: MSWAP's account read that raises, carried out of `swap.switch` and
`swap.read_answer` as the tag carries it) against a tag.

    python -X utf8 tests/rustdiff/rediff_adv2fix.py --reference v0.6.26

Says which of the Python files the fix follows differ between v0.6.26 and the tag (`git diff --stat v0.6.26 TAG`), then
runs the swap diffs (`diffs_advaccount_swap.py`, whose `test_switch_with_a_read_that_raises` is this seat's) and the
`read_answer` cases of the pure family (`test_other_engines`) with the tag as the reference, on the bundled Python
(`run.py --build --reference TAG --reference-python bundled`). Exit 0 only when the diffs are equal. Never runs a real
Codex: every read is a script.
"""
from __future__ import annotations

import argparse
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = ["src/advanced/src/codex_auto_resume_advanced/%s.py" % name for name in ("codex/swap", "measure", "codex/restart")]
BASE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
FAMILIES = ("diffs_advaccount_swap", "test_other_engines")


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=BASE)
    parser.add_argument("--reference-python", metavar="bundled|system|PATH", default="bundled")
    args = parser.parse_args(argv)
    tag = args.reference
    changed = subprocess.run(["git", "diff", "--stat", BASE, tag, "--", *FOLLOWED], cwd=ROOT, capture_output=True,
                             encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("followed files changed from %s to %s:\n%s" % (BASE, tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    command = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--build", "--reference", tag,
               "--reference-python", args.reference_python]
    for family in FAMILIES:
        command += ["-k", family]
    diffs = subprocess.run(command, cwd=ROOT, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
    print("rediff against %s: diffs %s" % (tag, "equal" if diffs == 0 else "DIFFER"))
    return 0 if diffs == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
