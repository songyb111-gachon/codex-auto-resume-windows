"""Re-diff seat portfixa's fixes (the runtime's Gil and SQLite's wait, gh's and `communicate`'s one time limit, the
state's creating open, the courier's host name and Date, the real transport's pooled sends) against a tag.

    python -X utf8 tests/rustdiff/rediff_portfixa.py --reference v0.6.26

Says which of the Python files these fixes follow differ between v0.6.26 and the tag (`git diff --stat v0.6.26 TAG`), then
runs `diffs_portfixa.py` and the courier's loopback API diff (whose Date the seat made tell the clock) with the tag as the
reference (`run.py --build --reference TAG -k PortFixA -k test_loopback_api`). Exit 0 only when the diffs are equal. Never
runs a real Codex; PING asks loopback only.
"""
from __future__ import annotations

import argparse
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = ["src/advanced/src/codex_auto_resume_advanced/%s.py" % name for name in (
    "runtime", "plug", "surfaces", "ledger", "state/session", "report/github", "engine/updatecheck", "engine/anchor",
    "courier/api")] + ["src/codex_auto_resume/config.py", "src/codex_auto_resume/codex/transport.py",
                       "src/codex_auto_resume/engine/delivery.py", "src/codex_auto_resume/engine/launches.py"]
BASE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
FAMILIES = ("PortFixA", "test_loopback_api")


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=BASE)
    args = parser.parse_args(argv)
    tag = args.reference
    changed = subprocess.run(["git", "diff", "--stat", BASE, tag, "--", *FOLLOWED], cwd=ROOT, capture_output=True,
                             encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("followed files changed from %s to %s:\n%s" % (BASE, tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    command = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--build", "--reference", tag]
    for family in FAMILIES:
        command += ["-k", family]
    diffs = subprocess.run(command, cwd=ROOT, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
    print("rediff against %s: diffs %s" % (tag, "equal" if diffs == 0 else "DIFFER"))
    return 0 if diffs == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
