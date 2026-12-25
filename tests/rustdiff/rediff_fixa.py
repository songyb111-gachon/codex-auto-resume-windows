r"""Re-diff seat fixa (stage 2, the audit: the FIX groups of the standard crates) against a tag.

    python -X utf8 tests/rustdiff/rediff_fixa.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_fixa.py --reference v0.6.26 --no-build

It says, in order: which of the reference files the fixes follow changed between v0.6.26 and the tag (`git diff --stat`),
then reruns the diffs that show each group's intended difference (run.py on the bundled 3.14.10, with `-k Intended` for
the entries' shape and that no entry is stale), the Python proof of F9, and the Rust tests that hold each group
(car-config, car-store, car-platform, car-policy, car-codex, car-control, car-watcher). Exit 0 only when all pass; a
changed file is printed, not failed on.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = ("src/codex_auto_resume/config.py", "src/codex_auto_resume/store/session.py", "src/codex_auto_resume/failures.py",
            "src/codex_auto_resume/quiet.py", "src/codex_auto_resume/settings.py", "src/codex_auto_resume/statusfile.py",
            "src/codex_auto_resume/control/seen.py", "src/codex_auto_resume/control/actions.py",
            "src/codex_auto_resume/codex/history.py", "src/codex_auto_resume/codex/rollout.py",
            "src/codex_auto_resume/codex/appserver.py", "src/codex_auto_resume/checkup.py",
            "src/codex_auto_resume/runtime/health.py", "scripts/watcher_launcher.py", "src/setup/python/install.ps1")
BASE = "v0.6.26"
DIFFS = ("diffs_fixa", "diffs_watcher_loop", "diffs_watcher_launcher", "diffs_bridge_acting", "diffs_classify_failures",
         "diffs_classify_policy", "diffs_settings_files", "diffs_leaves_config", "diffs_codex_homes",
         "diffs_codex_appserver_transport", "diffs_stdfix", "diffs_store", "Intended")
CARGO = (("config and store", ["-p", "car-config", "-p", "car-store"]), ("platform links", ["-p", "car-platform", "--test", "links"]),
         ("policy", ["-p", "car-policy"]), ("codex", ["-p", "car-codex"]),
         ("control", ["-p", "car-control", "--test", "review_bridge"]), ("watcher", ["-p", "car-watcher"]))
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)


def run(command, cwd=ROOT, env=None) -> int:
    return subprocess.run(command, cwd=cwd, env=env, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=None)
    parser.add_argument("--no-build", action="store_true", help="run the diffs on the binaries already built")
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
    environment.setdefault("CAR_NO_POWER_ACTION", "1")
    environment.setdefault("CODEX_AR_PLANS", str(ROOT.parent / "plans" / "v0627-rust"))
    diffs = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag, "--reference-python", "bundled"]
    if not args.no_build:
        diffs.append("--build")
    for pattern in DIFFS:
        diffs += ["-k", pattern]
    results = {"diffs": run(diffs, env=environment)}
    python = dict(environment, PYTHONPATH=os.pathsep.join((str(ROOT / "src"), str(ROOT / "tests"))))
    results["F9 bytes"] = run([sys.executable, "-X", "utf8", "-m", "unittest", "test_rust_install_bytes"], env=python)
    for name, command in CARGO:
        results[name] = run(["cargo", "test", "--locked", *command], cwd=ROOT / "src" / "rust", env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
