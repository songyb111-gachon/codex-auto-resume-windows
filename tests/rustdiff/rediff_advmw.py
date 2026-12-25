"""Re-diff seat mwhelper (MW's helper and heartbeat: `codex/wmi_escape.py`'s `_role`, `_helper_main`, `_heartbeat_main`
and the chain on the Rust route) against a tag: the final's one command.

    python -X utf8 tests/rustdiff/rediff_advmw.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_advmw.py                        # the advcodex diffs' own default, v0.6.26

This says which of the ported Python files differ between v0.6.26 and the tag (`git diff --stat v0.6.26 TAG`), then runs
diffs_advmw.py's MwRouteDiff, MwRoleDiff and MwProgramDiff and diffs_advcodex_wmi.py's WmiDiff with the tag as the
reference (`run.py --build --reference TAG -k ...`; the build makes the `advcodex` example and car-adv-bin's
`codex-auto-resume-measure.exe`). Exit 0 only when all are clean. Nothing is started through WMI unless
CODEX_AR_LIVE_WMI=1 is set, as the reference's own live test (then MwLiveTests runs too).
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PORTED = ["src/advanced/src/codex_auto_resume_advanced/codex/wmi_escape.py", "src/codex_auto_resume/pwsh.py",
          "src/codex_auto_resume/win/kernel.py", "src/codex_auto_resume/startup.py"]
BASE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
FAMILIES = ("MwRouteDiff", "MwRoleDiff", "MwProgramDiff", "WmiDiff")


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=BASE)
    args = parser.parse_args(argv)
    tag = args.reference
    changed = subprocess.run(["git", "diff", "--stat", BASE, tag, "--", *PORTED], cwd=ROOT, capture_output=True,
                             encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("ported files changed from %s to %s:\n%s" % (BASE, tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    command = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--build", "--reference", tag]
    families = FAMILIES + (("MwLiveTests",) if os.environ.get("CODEX_AR_LIVE_WMI") == "1" else ())
    for family in families:
        command += ["-k", family]
    diffs = subprocess.run(command, cwd=ROOT, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
    print("rediff against %s: diffs %s" % (tag, "equal" if diffs == 0 else "DIFFER"))
    return 0 if diffs == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
