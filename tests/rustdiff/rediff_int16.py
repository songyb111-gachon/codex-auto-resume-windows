"""Re-run Integration 16's named fixes against a tag: the final's one command for them.

    python -X utf8 tests/rustdiff/rediff_int16.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_int16.py                        # v0.6.26

This says which of the reference files the fixes stand for differ between v0.6.26 and the tag (`git diff --stat v0.6.26
TAG`): the command line's cancel and its plug (commands/records.py), the edition's name (edition.py) and setup's Apps
entry (scripts/plugin_setup.py), the bridge's set-aside sweep (controlcli.py), the engine's constructor
(engine/options.py) and the notifier's wiring (app.py). Then it runs the fixes' tests: car-bin's cancel twin,
car-control's edition name, the version resources of every release program (built first: `run.py --build`), refguard's
discovery subjects, the deep-thread, placement, script-command and proxy-seam rules, and the two engine diffs that the
proxy's constructor broke (EnginePoolDiff, diffs_engine_panics, through run.py on the bundled reference). Exit 0 only
when all pass. Through gui_lock.sh, one at a time, also: `rust_lanes.py --lane standard --files tests/test_notice_card.py`
(the app proxy's notifier) and test_no_console_windows (the amended make_gui line).
CODEX_AUTO_RESUME_CODEX_EXE is kept at a missing path, CAR_NO_REAL_ENGINE=1 and CAR_NO_POWER_ACTION=1 throughout.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BASE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
STOOD_FOR = ["src/codex_auto_resume/commands/records.py", "src/codex_auto_resume/edition.py",
             "scripts/plugin_setup.py", "src/codex_auto_resume/controlcli.py",
             "src/codex_auto_resume/engine/options.py", "src/codex_auto_resume/app.py", "scripts/build/make_gui.ps1"]
CARGO = [("rust", ["-p", "car-bin", "--test", "twin_cancel_told_off"]),
         ("rust", ["-p", "car-control", "--test", "edition_name"]),
         ("rust", ["-p", "car-bin", "--test", "mcp_launcher_image"])]
PYTHON = ["test_rust_version_resources", "test_rust_launcher_twins", "test_rustdiff_refguard",
          "test_rust_deep_threads", "test_rustdiff_script_command", "test_rustdiff_engineproxy_seams",
          "test_tag_amendments", "test_rustdiff_advproxy_measure_module"]


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=BASE)
    args = parser.parse_args(argv)
    tag = args.reference
    changed = subprocess.run(["git", "diff", "--stat", BASE, tag, "--", *STOOD_FOR], cwd=ROOT, capture_output=True,
                             encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("reference files changed from %s to %s:\n%s" % (BASE, tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    failed = []
    with tempfile.TemporaryDirectory(prefix="car-rediff-int16-") as scratch:
        base = {name: value for name, value in os.environ.items()
                if not name.startswith("CAR_NO_REAL_") and name not in ("CODEX_AR_CORE", "CODEX_AR_EDITION",
                                                                          "CAR_INTENDED_COLLECT")}
        base.update(CAR_NO_REAL_ENGINE="1", CAR_NO_POWER_ACTION="1",
                    CODEX_AUTO_RESUME_CODEX_EXE=str(Path(scratch) / "no-codex" / "codex.exe"))
        for workspace, words in CARGO:
            code = subprocess.run(["cargo", "test", "--locked", *words], cwd=ROOT / workspace, env=dict(base),
                                  stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
            if code:
                failed.append("cargo test %s (%s)" % (" ".join(words), workspace))
        environment = dict(base, PYTHONPATH=os.pathsep.join([str(ROOT / "src"), str(ROOT / "tests")]))
        code = subprocess.run([sys.executable, "-m", "unittest", *PYTHON], cwd=ROOT, env=environment,
                              stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
        if code:
            failed.append("python -m unittest %s" % " ".join(PYTHON))
        advanced = dict(base, CODEX_AR_EDITION="advanced",
                        PYTHONPATH=os.pathsep.join([str(ROOT / "src"), str(ROOT / "src" / "advanced" / "src")]))
        code = subprocess.run([sys.executable, "-m", "unittest", "discover", "-s", "src/advanced/tests",
                               "-p", "test_advanced_rust_placement.py"], cwd=ROOT, env=advanced,
                              stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
        if code:
            failed.append("test_advanced_rust_placement (advanced)")
        code = subprocess.run([sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag,
                               "--reference-python", "bundled", "-k", "EnginePoolDiff", "-k", "diffs_engine_panics",
                               "-k", "AdvSurfaceDiff", "-k", "LegacyShapesDiff"],
                              cwd=ROOT, env=dict(base), stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
        if code:
            failed.append("run.py -k EnginePoolDiff -k diffs_engine_panics -k AdvSurfaceDiff -k LegacyShapesDiff")
    print("rediff against %s: %s" % (tag, "OK" if not failed else "FAILED: " + "; ".join(failed)))
    return 0 if not failed else 1


if __name__ == "__main__":
    sys.exit(main())
