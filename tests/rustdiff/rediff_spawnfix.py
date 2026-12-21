"""Re-diff seat spawnfix against a tag: every start of the core hands its child only its own streams (AUDIT-v0628 :419).

    python -X utf8 tests/rustdiff/rediff_spawnfix.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_spawnfix.py --reference v0.6.26 --no-build

It says, in order: which of the reference files whose `subprocess.Popen` (close_fds=True: a handle list of the three
streams) the moved callers port changed between v0.6.26 and the tag (`git diff --stat`: the transport and the App
Server, the setup program's installer run, the MCP and hook launchers, the watcher launcher, the advanced courier,
update check, autocheck, anchor, session, gh and measurement), then reruns, on the bundled 3.14.10 through run.py, the
diffs of those callers and the platform's NoWindow diffs, and the Rust tests that hold the start itself (car-platform's
listed, detached, inherit and golden tests), car-bin's launcher table, car-codex's, car-adv's and car-adv-bin's tests.
Exit 0 only when all of them pass; a changed file is printed, not failed on.

Seat spawnfix2 adds diffs_spawnfix2 (the start judged against Popen and .NET's Process.Start: lookup, command line,
scripts, one NUL, a parent with no standard handle, the environment block), car-bin's relay_handles and car-adv-bin's
hook relay tests (the two relays hand the core every inheritable handle, as the C# launchers did).
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
FOLLOWED = ("src/codex_auto_resume/codex/transport.py", "src/codex_auto_resume/codex/appserver.py",
            "scripts/plugin_setup.py", "scripts/watcher_launcher.py", "gui/McpLauncher.cs", "gui/HookLauncher.cs",
            "src/advanced/src/codex_auto_resume_advanced/courier/launch.py",
            "src/advanced/src/codex_auto_resume_advanced/engine/updatecheck.py",
            "src/advanced/src/codex_auto_resume_advanced/autocheck.py",
            "src/advanced/src/codex_auto_resume_advanced/engine/anchor.py",
            "src/advanced/src/codex_auto_resume_advanced/codex/sessions.py",
            "src/advanced/src/codex_auto_resume_advanced/report/github.py",
            "src/advanced/src/codex_auto_resume_advanced/measure.py")
BASE = "v0.6.26"
DIFFS = ("platform_live_diffs", "platform_diffs", "diffs_codex_appserver", "diffs_stdfix_launcher",
         "diffs_watcher_launcher", "diffs_advhook", "diffs_advtime_update", "diffs_advcourier",
         "diffs_advcodex_autocheck", "diffs_advcodex_session", "diffs_advtime_anchor", "diffs_advreport_github",
         "diffs_advmeasure", "diffs_spawnfix2")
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
    environment.setdefault("CODEX_AUTO_RESUME_CODEX_EXE", r"C:\car-spawnfix-missing\codex.exe")
    diffs = [sys.executable, "-X", "utf8", str(HERE / "run.py"), "--reference", tag, "--reference-python", "bundled"]
    if not args.no_build:
        diffs.append("--build")
    for pattern in DIFFS:
        diffs += ["-k", pattern]
    results = {"diffs": run(diffs, env=environment)}
    for name, folder, command in (
            ("platform start", "rust", ["-p", "car-platform", "--test", "listed", "--test", "detached", "--test",
                                        "inherit", "--test", "golden"]),
            ("launcher table", "rust", ["-p", "car-bin", "--test", "table", "--test", "relay_handles"]),
            ("car-codex", "rust", ["-p", "car-codex"]),
            ("car-adv", "src/advanced/rust", ["-p", "car-adv", "-p", "car-adv-bin"]),
            ("hook relay", "src/advanced/rust", ["-p", "car-adv-bin", "--bin", "codex-auto-resume-hook"])):
        results[name] = run(["cargo", "test", "--locked", *command], cwd=ROOT / folder, env=environment)
    print("rediff against %s: %s" % (tag, "; ".join("%s %s" % (name, "pass" if code == 0 else "FAIL")
                                                    for name, code in results.items())))
    return 0 if all(code == 0 for code in results.values()) else 1


if __name__ == "__main__":
    sys.exit(main())
