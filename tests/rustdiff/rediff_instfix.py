"""Re-diff seat instfix against a tag: review install2's findings stay fixed (B1, B2, S1, S2, H1, notes 1-3).

    python -X utf8 tests/rustdiff/rediff_instfix.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_instfix.py --reference v0.6.26 --no-build

It says, in order: which of the reference files the fixes follow changed between v0.6.26 and the tag (`git diff
--stat`): plugin_setup.py (start_watcher's Popen and environment, runtime_home, the two registrations),
control/watcher.py (`_launch_watcher`, set_startup_enabled, await_watcher), controlcli.py, startup.py and v0.6.26's
install.ps1 (the uninstaller's words); then builds what the proofs run, unless --no-build (the release workspace, its
examples probe, standin_host and standin_console, and the proof core with car-platform's proof-registry feature in
src/rust/target/proofreg), runs the Rust proofs (car-platform tests/detached.rs, car-control tests/launch_detached.rs and
tests/rust_watcher.rs) and the installer proofs against the real core (tests/test_rust_instfix.py, then
test_rust_install, which the proof core's install stages from). Exit 0 only when all of them pass; a changed file is
printed, not failed on.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = ("scripts/plugin_setup.py", "src/codex_auto_resume/control/watcher.py", "src/codex_auto_resume/controlcli.py",
            "src/codex_auto_resume/startup.py", "src/setup/python/install.ps1")
BASE = "v0.6.26"
RUST_TESTS = (("car-platform", "detached"), ("car-control", "launch_detached"), ("car-control", "rust_watcher"))
PROOFS = ("test_rust_instfix", "test_rust_install")
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
BASH = r"C:\Program Files\Git\bin\bash.exe"
BUILD = ("cd src/rust && . tools/rustflags.sh release && cargo build --release --locked && "
         "cargo build --release --locked -p car-platform --example probe --example standin_host "
         "--example standin_console && CAR_PROOF_REGISTRY_BUILD=1 cargo build --release --locked -p car-bin "
         "--bin codex-auto-resume --features car-platform/proof-registry --target-dir target/proofreg")


def run(command, cwd=ROOT, env=None) -> int:
    return subprocess.run(command, cwd=cwd, env=env, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=None)
    parser.add_argument("--no-build", action="store_true", help="run the proofs on the binaries already built")
    args = parser.parse_args(argv)
    tag = args.reference
    if tag is None:
        sys.path[:0] = [str(ROOT / "src"), str(ROOT / "tests")]
        from rustdiff import reference
        tag = reference.TAG
    changed = subprocess.run(["git", "diff", "--stat", BASE, tag, "--", *FOLLOWED], cwd=ROOT, capture_output=True,
                             encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("followed files changed from %s to %s:\n%s" % (BASE, tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    environment = {key: value for key, value in os.environ.items() if key != "CODEX_AR_EDITION"}
    environment.setdefault("CAR_NO_REAL_ENGINE", "1")
    environment["CODEX_AUTO_RESUME_CODEX_EXE"] = r"C:\car-no-such-folder\codex.exe"
    results = {}
    if not args.no_build:
        results["build"] = run([BASH if Path(BASH).is_file() else "bash", "-c", BUILD], env=environment)
    for package, test in RUST_TESTS:
        results["%s %s" % (package, test)] = run(["cargo", "test", "--locked", "-p", package, "--test", test],
                                                 cwd=ROOT / "src" / "rust", env=environment)
    environment["PYTHONPATH"] = os.pathsep.join((str(ROOT / "src"), str(ROOT / "tests")))
    results["installer proofs"] = run([sys.executable, "-X", "utf8", "-m", "unittest", *PROOFS], env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
