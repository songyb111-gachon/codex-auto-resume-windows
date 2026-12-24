"""Re-diff seat covcases (the unreached T1 paths of COVERAGE.md, through v0.6.26's own scenarios) against a tag.

    python -X utf8 tests/rustdiff/rediff_covcases.py --reference v0.6.26            # builds first (run.py --build)
    python -X utf8 tests/rustdiff/rediff_covcases.py --reference v0.6.26 --no-build # binaries already built

Says which of the scope's Python files differ between v0.6.26 and the tag - the engine paths the groups reach and the
tests that drive them (`git diff --stat v0.6.26 TAG`) - then runs `diffs_covcases_engine.py` with the tag as the reference
(`run.py --reference TAG -k CovCasesEngineDiff`) and car-policy's `edition_load` cargo test (`edition::load`, which no diff
can ask the reference). Exit 0 only when all of it passes. Never runs a real Codex and shows no window.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BASE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
SCOPE = ["src/codex_auto_resume/engine/routes.py", "src/codex_auto_resume/engine/recordchannel.py",
         "src/codex_auto_resume/engine/plugrecords.py", "src/codex_auto_resume/engine/freshness.py",
         "src/codex_auto_resume/engine/announce.py", "src/codex_auto_resume/engine/__init__.py",
         "src/codex_auto_resume/domain/plug.py", "src/codex_auto_resume/domain/plughands.py",
         "src/codex_auto_resume/edition.py", "tests/test_route_unheld.py", "tests/test_plug_points.py",
         "tests/test_plug_records.py", "tests/test_plug_record_pause_keeps.py", "tests/test_plug_record_purposes.py",
         "tests/test_paused_residents.py", "tests/test_dispatch_lock.py", "tests/test_retry_now_usage_review.py",
         "tests/test_usage_read_rule.py", "tests/test_engine.py", "tests/codexsim.py"]


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=BASE)
    parser.add_argument("--no-build", action="store_true", help="use the binaries already built")
    args = parser.parse_args(argv)
    tag = args.reference
    changed = subprocess.run(["git", "diff", "--stat", BASE, tag, "--", *SCOPE], cwd=ROOT, capture_output=True,
                             encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("covcases scope changed from %s to %s:\n%s" % (BASE, tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    command = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag, "-k", "CovCasesEngineDiff"]
    if not args.no_build:
        command.append("--build")
    diffs = subprocess.run(command, cwd=ROOT, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
    environment = dict(os.environ, CARGO_BUILD_JOBS=os.environ.get("CARGO_BUILD_JOBS", "4"))
    cargo = subprocess.run(["cargo", "test", "--locked", "-p", "car-policy", "--test", "edition_load"], cwd=ROOT / "src" / "rust",
                           env=environment, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
    print("rediff against %s: diffs %s; edition_load %s" % (tag, "equal" if diffs == 0 else "DIFFER",
                                                           "ok" if cargo == 0 else "FAILED"))
    return 0 if diffs == 0 and cargo == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
