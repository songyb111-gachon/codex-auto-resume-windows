"""Re-run seat amend (gate check 2's PATCH/LEDGER rows on the maintainer's amendment list) against a tag: the final's one command.

    python -X utf8 tests/rustdiff/rediff_amend.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_amend.py                        # v0.6.26

The maintainer decided (DECISIONS.md "Gate check 2's PATCH/LEDGER rows go on the amendment list", 2026-12-01) that a tag test
which patched or read a reference internal the Rust core cannot see is amended so its injection goes through a seam the
Rust core sees, every behavioural assertion kept, each file named in tests/tag_amendments.json (docs/rust/GROUNDWORK.md "Seat
amend"). This says which of the reference files the amended injections stand in for differ between v0.6.26 and the tag
(`git diff --stat v0.6.26 TAG`), then runs test_tag_amendments and test_rust_stub_machine on the Python lane, every
amended file on the Python lane (the reference), and every amended file on the Rust core (tests/rustdiff/rust_lanes.py
--files, the rust workspace's release build needed), where the only failures allowed are LEFT: the rows of the same
files that still wait for a harness forward or for the maintainer (the section names each). Exit 0 only when all pass.
CODEX_AUTO_RESUME_CODEX_EXE is kept at a missing path, CAR_NO_REAL_ENGINE=1, CAR_NO_REAL_POWER=1, CAR_NO_REAL_LAUNCH=1,
CAR_NO_REAL_SECRETS=1, CAR_NO_REAL_NETWORK=1 and CAR_NO_REAL_PROCESSES=1, as every Rust seat's run; test_cli's
DiscoveryTests, whose second test reads that variable (ENV, not a port matter), runs once more without it on the Python
lane alone (its engine checks are the test's own lambdas: nothing is started).
"""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BASE = "v0.6.26"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
# The amended files (each one commit of seat amend, each in tests/tag_amendments.json).
AMENDED = ["test_postpone_and_tiers", "test_schema_v4", "test_plug_records", "test_control", "test_plug_points_2",
           "test_plug_points", "test_engine_shape", "test_compat_surfaces",
           # The maintainer's Rust-twins answer (2026-12-01): W-d files, their dropped checks skipped on the Rust core alone.
           "test_json_writers", "test_usage_surfaces", "test_single_rules", "test_continuation", "test_start_with_codex",
           "test_edition",
           # seat amend2 (round 5): the last rows of the list
           "test_cli", "test_downgrade"]
# W-d files of the GUI set: their Python lane runs through plans/proof/gui_lock.sh, printed here, not run.
GUI = ["test_bridge_encoding", "test_doctor_engine_elsewhere", "test_bridge_set_aside_sweep", "test_desktop_shortcut",
       "test_add_remove"]
# The Rust twins of the W-d files (tests/tag_amendments.json "twin"): cargo test of each, in the rust workspace.
TWINS = [("car-bin", "twin_cli"), ("car-bin", "twin_downgrade"), ("car-bin", "twin_desktop_uninstall"),
         ("car-bin", "twin_add_remove"), ("car-bin", "twin_edition_from"), ("car-control", "twin_bridge_start_watcher"), ("car-engine", "twin_null_never_told"), ("car-bin", "twin_installed_home"), ("car-control", "twin_json_writers"), ("car-control", "twin_control_dashboard"),
         ("car-control", "twin_utf8_streams"), ("car-surface", "twin_usage_surfaces"),
         ("car-engine", "twin_continuation"), ("car-bin", "twin_start_with_codex"), ("car-codex", "twin_doctor_signer")]
# Run on the Rust core only with --after-guardfix (seat review10's safety note, 2026-12-01): test_control drives
# `start-watcher` through the bridge, and until seat guardfix's fixes CAR_NO_REAL_LAUNCH does not stop every start the
# Rust core makes. Its Python lane runs always.
AFTER_GUARDFIX = []   # seat guardfix landed (round 4): every file runs on the Rust core
# What the amended injections stand in for: the engine's looks and gates, the bridge's status and stop, the class.
STOOD_FOR = ["src/codex_auto_resume/engine/__init__.py", "src/codex_auto_resume/engine/options.py",
             "src/codex_auto_resume/engine/delivery.py", "src/codex_auto_resume/engine/dispatch.py",
             "src/codex_auto_resume/engine/freshness.py", "src/codex_auto_resume/engine/plugrecords.py",
             "src/codex_auto_resume/engine/routes.py", "src/codex_auto_resume/engine/resend.py",
             "src/codex_auto_resume/quiet.py", "src/codex_auto_resume/power.py",
             "src/codex_auto_resume/control/watcher.py", "src/codex_auto_resume/control/state.py",
             "src/codex_auto_resume/win/sync.py",
             "src/codex_auto_resume/controlcli.py", "src/codex_auto_resume/store/validate.py",
             "src/codex_auto_resume/compat/cache.py", "src/codex_auto_resume/compat/views.py",
             "tests/test_compat_characterization.py",
             # seat amend2's twins: install/uninstall, the records' commands, the registrations, the log, the probes,
             # the notices, the install lock and PowerShell
             "src/codex_auto_resume/commands/install.py", "src/codex_auto_resume/commands/records.py",
             "src/codex_auto_resume/startup.py", "src/codex_auto_resume/shortcut.py",
             "src/codex_auto_resume/addremove.py", "src/codex_auto_resume/logbook.py",
             "src/codex_auto_resume/compat/probes.py", "src/codex_auto_resume/notifier.py",
             "src/codex_auto_resume/win/homelock.py", "src/codex_auto_resume/pwsh.py"] + \
            ["tests/%s.py" % name for name in AMENDED]
# The rows of the amended files that still fail on the Rust core: each waits for a harness forward ("For coreharness")
# or for the maintainer ("Back to the maintainer") in docs/rust/GROUNDWORK.md "Seat amend". Any other failure fails this run.
LEFT = {
    # Port gaps seat amend2 found (round 5; docs/rust/GROUNDWORK.md "Seat amend" -> "Round 5"), for the main session, never
    # amended: car-bin's `cancel` does not tell the edition's plug the conversation is off (v0.6.26 records.py
    # `_told_off`), and `uninstall --keep-state` notes "standard" whatever edition runs (v0.6.26 install.py
    # `edition.name().value`).
    "test_cli.CliTests.test_switching_a_conversation_off_tells_the_editions_plug_and_switching_it_on_does_not",
    "test_cli.UninstallSafetyTests.test_an_uninstall_that_keeps_the_state_says_which_edition_it_took_away",
    # ENV: the test reads CODEX_AUTO_RESUME_CODEX_EXE, which this command keeps at a missing path (run again below).
    "test_cli.DiscoveryTests.test_a_refusal_names_the_checks_that_failed_and_no_version",
}
# The same ENV row on the Python lane: allowed there, and run again without the variable, where it must pass.
PY_LEFT = {"test_cli.DiscoveryTests.test_a_refusal_names_the_checks_that_failed_and_no_version"}


def failed_tests(document: dict) -> set:
    """The test ids (a subtest's base id) that did not pass."""
    return {key.split(" ", 1)[0] for key, word in (document.get("outcomes") or {}).items()
            if word not in ("pass", "skip", "expected_failure")}


def judged(environment) -> int:
    """test_tag_amendments' judge over the branch, failing only on a problem with one of this seat's files: the list's
    other entries (gate2ci's restored files, ui4's digests) are the integration's to settle, and are printed."""
    code = ("import sys; sys.path.insert(0, 'tests'); import test_tag_amendments as m; listing = m.load(); "
            "tagged = m.tag_blobs(listing['tag']); here = m.here_blobs(tagged); "
            "print(chr(10).join(m.judge(listing, tagged, here, {p: m.here_digest(p) for p in tagged})))")
    found = subprocess.run([sys.executable, "-X", "utf8", "-c", code], cwd=ROOT, capture_output=True, encoding="utf-8",
                           errors="replace", env=dict(environment, PYTHONPATH=os.pathsep.join(("src", "tests"))),
                           stdin=subprocess.DEVNULL, creationflags=NO_WINDOW)
    if found.returncode != 0:
        print(found.stderr.strip())
        return 1
    ours = 0
    for line in filter(None, found.stdout.splitlines()):
        mine = any(line.startswith("tests/%s.py " % name) for name in AMENDED + GUI)
        ours += mine
        print("tag_amendments: %s%s" % ("" if mine else "(not this seat's) ", line))
    return 1 if ours else 0


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--reference", metavar="TAG", default=BASE)
    parser.add_argument("--after-guardfix", action="store_true", help="also run %s on the Rust core" % AFTER_GUARDFIX)
    args = parser.parse_args(argv)
    tag = args.reference
    changed = subprocess.run(["git", "diff", "--stat", BASE, tag, "--", *STOOD_FOR], cwd=ROOT, capture_output=True,
                             encoding="utf-8", errors="replace", creationflags=NO_WINDOW)
    if changed.returncode != 0:
        print(changed.stderr.strip())
        return 2
    print("reference files changed from %s to %s:\n%s" % (BASE, tag, changed.stdout.strip() or "  none"))
    sys.stdout.flush()
    with tempfile.TemporaryDirectory(prefix="car-rediff-amend-") as scratch:
        environment = dict(os.environ, CAR_NO_REAL_ENGINE="1", CAR_NO_REAL_POWER="1", CAR_NO_REAL_LAUNCH="1",
                           CAR_NO_REAL_SECRETS="1", CAR_NO_REAL_NETWORK="1", CAR_NO_REAL_PROCESSES="1",
                           CODEX_AUTO_RESUME_CODEX_EXE=str(Path(scratch) / "no-codex" / "codex.exe"))
        environment.pop("CODEX_AR_CORE", None)
        environment.pop("CODEX_AR_EDITION", None)
        lane = ("import sys, unittest; suite = unittest.defaultTestLoader.loadTestsFromNames(sys.argv[1:]); "
                "result = unittest.TextTestRunner(verbosity=1).run(suite); "
                "bad = {test.id().split(' ', 1)[0] for test, _ in result.failures + result.errors} | "
                "{test.id() for test in result.unexpectedSuccesses}; left = set(%r); "
                "print('python lane: left (ENV) %%s; not left: %%s' %% (sorted(bad & left), sorted(bad - left))); "
                "sys.exit(1 if bad - left or not result.testsRun else 0)" % sorted(PY_LEFT))
        python = subprocess.run([sys.executable, "-X", "utf8", "-c", lane, "test_tag_amendments.ShapeTests",
                                 "test_tag_amendments.JudgeTests", "test_rust_stub_machine", *AMENDED], cwd=ROOT,
                                env=dict(environment, PYTHONPATH=os.pathsep.join(("src", "tests"))),
                                stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
        unset = {key: value for key, value in environment.items() if key != "CODEX_AUTO_RESUME_CODEX_EXE"}
        python = python or subprocess.run([sys.executable, "-X", "utf8", "-m", "unittest", "test_cli.DiscoveryTests"],
                                          cwd=ROOT, env=dict(unset, PYTHONPATH=os.pathsep.join(("src", "tests"))),
                                          stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
        listed = judged(environment)
        python = python or listed
        environment.pop("PYTHONPATH", None)
        twins = 0
        for crate, name in TWINS:
            twins |= subprocess.run(["cargo", "test", "--locked", "-p", crate, "--test", name], cwd=ROOT / "src" / "rust",
                                    env=environment, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
        python = python or twins
        record = str(Path(scratch) / "amended.json")
        subprocess.run([sys.executable, "-X", "utf8", str(HERE / "rust_lanes.py"), "--lane", "standard", "--files",
                        *("tests/%s.py" % name for name in AMENDED
                          if args.after_guardfix or name not in AFTER_GUARDFIX), "--outcomes", record], cwd=ROOT, env=environment,
                       stdin=subprocess.DEVNULL, creationflags=NO_WINDOW)
        try:
            document = json.loads(Path(record).read_text(encoding="utf-8"))
        except (OSError, ValueError):
            document = {}
        ran = bool(document.get("outcomes"))
        unexpected = sorted(failed_tests(document) - LEFT)
        for name in unexpected:
            print("rust core: not a row left for a forward or the owner: %s" % name)
        rust = ran and not unexpected
    for name in GUI:
        print("GUI, through the GUI lock: bash plans/proof/gui_lock.sh python -X utf8 -m unittest %s%s" % (
            name, "" if name in AFTER_GUARDFIX else
            "; and on the Rust core: ... rust_lanes.py --lane standard --files tests/%s.py" % name))
    print("rediff against %s: python lane and twins %s, rust core %s" % (
        tag, "OK" if python == 0 else "FAILED", "OK (only the rows left fail)" if rust else "FAILED"))
    return 0 if python == 0 and rust else 1


if __name__ == "__main__":
    sys.exit(main())
