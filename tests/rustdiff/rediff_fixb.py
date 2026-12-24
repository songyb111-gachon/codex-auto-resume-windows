"""Re-diff seat fixb's fixes (stage 2, the audit's FIX groups in car-adv: F8, F16, F17, F18, F20, F21, F22) against a tag.

    python -X utf8 tests/rustdiff/rediff_fixb.py --reference v0.6.26

Says which of the Python files the fixes follow differ between v0.6.26 and the tag (`git diff --stat v0.6.26 TAG`), then
runs the families that hold them with the tag as the reference, on the bundled Python (`run.py --build --reference TAG
--reference-python bundled`): diffs_advmeasure (F18, F21, F22), diffs_advpolicy_words' RegistryDiff (F8),
diffs_advcourier_state (F17), diffs_advfixb (F16, F20; through the advanced proxy) and diffs_intended. Each fix is an
intended entry of intended.json; exit 0 only when every other case is equal and no entry is stale. Never runs a real
Codex: every session, opener and home is a script or the run's scratch folder.
"""
from __future__ import annotations

import argparse
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = ["src/advanced/src/codex_auto_resume_advanced/%s.py" % name for name in (
    "registry", "runtime", "courier/http", "evidence", "measure", "codex/goals", "control/resets", "control/steer",
    "control/chat", "control/conversations", "control/follow", "control/prompts", "surfaces", "codex/inuse")]
BASE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
FAMILIES = ("diffs_advmeasure", "RegistryDiff", "diffs_advcourier_state", "diffs_advfixb", "diffs_intended")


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
    print("rediff against %s: diffs %s" % (tag, "equal but the intended entries" if diffs == 0 else "DIFFER"))
    return 0 if diffs == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
