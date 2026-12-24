"""Re-diff seat O3's rows (the maintainer's audit answer O3: every probe's prerequisites, car-adv evidence.rs) against a tag.

    python -X utf8 tests/rustdiff/rediff_o3.py --reference v0.6.26

Says which of the Python files the rows follow differ between v0.6.26 and the tag (`git diff --stat v0.6.26 TAG`): the
probes whose asking branches the rows are read from (measure.py) and the completion they guard (evidence.py). A probe
that changed its branches wants its row read again (docs/rust/GROUNDWORK.md "Seat O3"). Then it runs the families that hold
the rows with the tag as the reference, on the bundled Python (`run.py --build --reference TAG --reference-python
bundled`): diffs_audit0's O3Diff (a record per row family, contradicted and allowed), diffs_advmeasure's
MeasureEvidenceDiff (audit0's M1 completions) and diffs_intended. Exit 0 only when every other case is equal and no
entry is stale. Never runs a real Codex: every record is the run's scratch folder's.
"""
from __future__ import annotations

import argparse
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = ["src/advanced/src/codex_auto_resume_advanced/%s.py" % name for name in ("measure", "evidence", "vocabulary")]
BASE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
FAMILIES = ("O3Diff", "MeasureEvidenceDiff", "diffs_intended")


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
