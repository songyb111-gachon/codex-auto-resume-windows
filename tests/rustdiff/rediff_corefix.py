"""Re-run seat corefix (v0.6.26's standard suite on the Rust core: the lane's own machine and the proxies' gaps) against a
tag: the final's one command.

    python -X utf8 tests/rustdiff/rediff_corefix.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_corefix.py                        # v0.6.26

This says which of the reference files the seat's fixes stand in for differ between v0.6.26 and the tag (`git diff --stat
v0.6.26 TAG`): the engine's constructor and the methods the proxy now forwards, a plug channel's guard, P17's facts,
the toast, the startup writers, and the test helpers that patch them (callrecord, neutral, released, no_real_toast,
wiregolden). Then it runs the seat's own tests on the Python lane (tests/test_rust_stub_machine.py) and, on the Rust
core (tests/rustdiff/rust_lanes.py --files, both workspaces' release builds needed), the files the seat made pass.
Exit 0 only when all pass. CODEX_AUTO_RESUME_CODEX_EXE is kept at a missing path and CAR_NO_REAL_ENGINE=1, as every
Rust seat's run.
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
STOOD_FOR = ["src/codex_auto_resume/engine/__init__.py", "src/codex_auto_resume/engine/options.py",
             "src/codex_auto_resume/engine/freshness.py", "src/codex_auto_resume/engine/detect.py",
             "src/codex_auto_resume/engine/compaction.py", "src/codex_auto_resume/engine/relaxed.py",
             "src/codex_auto_resume/engine/dispatch.py", "src/codex_auto_resume/domain/plughands.py",
             "src/codex_auto_resume/domain/plug.py", "src/codex_auto_resume/notify.py", "src/codex_auto_resume/pwsh.py",
             "src/codex_auto_resume/startup.py", "tests/callrecord.py", "tests/neutral.py", "tests/released.py",
             "tests/no_real_toast.py", "tests/wiregolden.py"]
# What the seat made pass on the Rust core (docs/rust/GROUNDWORK.md "Seat corefix").
PASSING = ["test_wire_goldens", "test_conversation_message", "test_rescan_usage", "test_compaction_core",
           "test_eligibility", "test_queue_for_open", "test_record_channel", "test_srcscan", "test_no_real_toast",
           "test_released_calls_1", "test_released_calls_2", "test_released_calls_3", "test_released_calls_4",
           "test_neutral_plug", "test_neutral_plug_1", "test_neutral_plug_2", "test_neutral_plug_3",
           "test_rust_stub_machine", "test_engine", "test_recovery", "test_outcomes", "test_rust_release"]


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
    with tempfile.TemporaryDirectory(prefix="car-rediff-corefix-") as scratch:
        environment = dict(os.environ, CAR_NO_REAL_ENGINE="1",
                           CODEX_AUTO_RESUME_CODEX_EXE=str(Path(scratch) / "no-codex" / "codex.exe"))
        environment.pop("CODEX_AR_CORE", None)
        python = subprocess.run([sys.executable, "-X", "utf8", "-m", "unittest", "test_rust_stub_machine"], cwd=ROOT,
                                env=dict(environment, PYTHONPATH=os.pathsep.join(("src", "tests"))),
                                stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
        environment.pop("PYTHONPATH", None)
        rust = subprocess.run([sys.executable, "-X", "utf8", str(HERE / "rust_lanes.py"), "--lane", "standard", "--files",
                               *("tests/%s.py" % name for name in PASSING)], cwd=ROOT, env=environment,
                              stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
    print("rediff against %s: python lane %s, rust core %s" % (tag, "OK" if python == 0 else "FAILED",
                                                               "OK" if rust == 0 else "FAILED"))
    return 0 if python == 0 and rust == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
