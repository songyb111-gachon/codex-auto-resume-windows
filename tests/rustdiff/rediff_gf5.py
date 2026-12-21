"""Re-diff seat GF5's probe m2b-try (v0.6.27 beta, #70; car-adv measure.rs, vocabulary.rs) against a tag.

    python -X utf8 tests/rustdiff/rediff_gf5.py --reference v0.6.26

The reference has no m2b-try, so there is nothing of the probe itself to diff: what can differ from the tag is where the
beta's member shows - the measurement listing (`vocab.enums`), the measurements' methods (`pr.tables`), each an intended
difference citing DECISIONS.md "Goal continuation on unmeasured engines" - and the M2b probe, the completions and the
vocabulary it sits beside, which must stay the tag's. Says which of the Python files those follow differ between
v0.6.26 and the tag (`git diff --stat v0.6.26 TAG`), then runs the families with the tag as the reference on the bundled
Python (`run.py --build --reference TAG --reference-python bundled`): diffs_advpolicy_words' VocabularyDiff,
diffs_advcodex_inuse's test_protocol, diffs_advmeasure (every probe, M2b's among them, and the completions),
diffs_audit0's O3Diff and diffs_intended. Exit 0 only when every other case is equal and no entry is stale. Never runs
a real Codex.
"""
from __future__ import annotations

import argparse
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = ["src/advanced/src/codex_auto_resume_advanced/%s.py" % name
            for name in ("measure", "evidence", "vocabulary", "codex/protocol", "engine/goal")]
BASE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
FAMILIES = ("VocabularyDiff", "test_protocol", "diffs_advmeasure", "O3Diff", "diffs_intended")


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
