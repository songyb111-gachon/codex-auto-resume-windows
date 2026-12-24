"""Re-run seat guardfix (REVIEW-gate2's FIX and NOTE findings: the Rust lane's guards, and the parity gaps review10 and
coreport2 named) against a tag: the final's one command.

    python -X utf8 tests/rustdiff/rediff_guardfix.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_guardfix.py                        # v0.6.26

This says which of the reference files the seat's work stands for differ between v0.6.26 and the tag (`git diff
--stat v0.6.26 TAG`): the watcher's loop and its icon (`run` without --once), the pairing's served-elsewhere rule, the
advanced edition's Credential Manager, report runner and courier transport, the Dashboard's and the watcher's starts.
Then it runs the seat's tests: car-platform's guards (launch, power, secrets, network; car-platform's own tests start
their test programs on purpose and run without CAR_NO_REAL_LAUNCH), car-watcher's `run` handed to the host and its
served-elsewhere fallback, car-adv's gh runner guard, and the Python lane's harness tests (the stub's guards and their
failing route, the advanced stub's world, run.py's authoring refusal). Exit 0 only when all pass.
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
STOOD_FOR = ["src/codex_auto_resume/runtime/loop.py", "src/codex_auto_resume/runtime/app.py",
             "src/codex_auto_resume/commands/watcher.py", "src/codex_auto_resume/commands/status.py",
             "src/codex_auto_resume/ui/tray", "src/codex_auto_resume/codex/transport.py",
             "src/codex_auto_resume/startup.py", "src/codex_auto_resume/control/lifecycle.py",
             "src/advanced/src/codex_auto_resume_advanced/credentials.py",
             "src/advanced/src/codex_auto_resume_advanced/report", "src/advanced/src/codex_auto_resume_advanced/courier",
             "tests/no_real_toast.py"]
CARGO = [("rust", ["-p", "car-platform", "--test", "realworld_guard", "--test", "review10_launch_guard",
                   "--test", "review10_marker_check", "--test", "secrets_network_guard"], False),
         ("rust", ["-p", "car-watcher", "--test", "run_host_guard"], True),
         ("rust", ["-p", "car-watcher", "--lib", "--", "cliengine::tests", "served_tests"], True),
         ("src/advanced/rust", ["-p", "car-adv", "--test", "network_guard"], True)]
PYTHON = ["test_rust_stub_machine", "test_rust_proxy_harness", "test_rust_lanes", "test_rustdiff_run_authoring"]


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
    with tempfile.TemporaryDirectory(prefix="car-rediff-guardfix-") as scratch:
        base = {name: value for name, value in os.environ.items()
                if not name.startswith("CAR_NO_REAL_") and name not in ("CODEX_AR_CORE", "CODEX_AR_EDITION",
                                                                          "CAR_INTENDED_COLLECT")}
        base.update(CAR_NO_REAL_ENGINE="1", CAR_NO_POWER_ACTION="1",
                    CODEX_AUTO_RESUME_CODEX_EXE=str(Path(scratch) / "no-codex" / "codex.exe"))
        for workspace, words, guarded in CARGO:
            environment = dict(base)
            if guarded:
                environment.update(CAR_NO_REAL_POWER=str(Path(scratch) / "power.txt"),
                                   CAR_NO_REAL_LAUNCH=str(Path(scratch) / "launches.txt"))
            code = subprocess.run(["cargo", "test", "--locked", *words], cwd=ROOT / workspace, env=environment,
                                  stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
            if code:
                failed.append("cargo test %s (%s)" % (" ".join(words), workspace))
        environment = dict(base, PYTHONPATH=os.pathsep.join([str(ROOT / "src"), str(ROOT / "tests")]))
        code = subprocess.run([sys.executable, "-m", "unittest", *PYTHON], cwd=ROOT, env=environment,
                              stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
        if code:
            failed.append("python -m unittest %s" % " ".join(PYTHON))
    print("rediff against %s: %s" % (tag, "OK" if not failed else "FAILED: " + "; ".join(failed)))
    return 0 if not failed else 1


if __name__ == "__main__":
    sys.exit(main())
