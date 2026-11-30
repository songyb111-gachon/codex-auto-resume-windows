"""Re-run seat coreharness (gate check 2's standard suite on the Rust core: the harness rows corefix's final run left)
against a tag: the final's one command.

    python -X utf8 tests/rustdiff/rediff_coreharness.py --reference v0.6.26
    python -X utf8 tests/rustdiff/rediff_coreharness.py                        # v0.6.26

This says which of the reference files the seat's forwards stand in for differ between v0.6.26 and the tag (`git diff
--stat v0.6.26 TAG`): P12's pool and its workers, P8/P22's errands and their guards, P16's routes, the view a plug is
shown, P17's facts, the engine's adopted policy, checkup's budget, the popup's model, and the tests that drive them.
Then it runs the seat's Python-lane test (tests/test_rust_proxy_harness.py) and, on the Rust core (tests/rustdiff/
rust_lanes.py --files, the rust workspace's release build needed), the files the seat made pass - and test_plug_points,
whose only failures may be the ten below: each patches or reads a reference internal the Rust core cannot see (the
owner's amendment list, rust/GROUNDWORK.md "Seat coreharness"); any other failure of it fails this run. test_checkup
and test_neutral_plug_4 hold checkup's 10-second budget, which the reference's own history reads use nearly all of:
on a loaded PC they fail on the Python lane too (the section says how it was measured). The GUI file the seat made
pass, test_host_row_menu, runs through plans/proof/gui_lock.sh and is printed here, not run. Exit 0 only when all
pass. CODEX_AUTO_RESUME_CODEX_EXE is kept at a missing path and CAR_NO_REAL_ENGINE=1, as every Rust seat's run.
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
STOOD_FOR = ["src/codex_auto_resume/engine/__init__.py", "src/codex_auto_resume/engine/launches.py",
             "src/codex_auto_resume/engine/delivery.py", "src/codex_auto_resume/engine/dispatch.py",
             "src/codex_auto_resume/engine/options.py", "src/codex_auto_resume/engine/storeview.py",
             "src/codex_auto_resume/engine/relaxed.py", "src/codex_auto_resume/domain/plughands.py",
             "src/codex_auto_resume/domain/plug.py", "src/codex_auto_resume/store/plugclaims.py",
             "src/codex_auto_resume/store/claims.py", "src/codex_auto_resume/managed.py",
             "src/codex_auto_resume/checkup.py", "src/codex_auto_resume/codex/history.py",
             "src/codex_auto_resume/ui/popup/model.py", "tests/test_launch_pool.py", "tests/test_plug_points.py",
             "tests/test_checkup.py", "tests/test_neutral_plug_4.py", "tests/test_host_row_menu.py",
             "tests/test_paused_residents.py", "tests/test_plug_record_pause_keeps.py"]
# What the seat made pass on the Rust core (rust/GROUNDWORK.md "Seat coreharness"), windowless.
PASSING = ["test_launch_pool", "test_paused_residents", "test_plug_record_pause_keeps", "test_host_popup_access",
           "test_checkup", "test_neutral_plug_4", "test_engine"]
# test_plug_points' failures on the Rust core, each a PATCH or LEDGER row (the owner's amendment decision).
AMENDMENT = {
    "test_plug_points.ChainTests.test_a_recovery_turn_the_watch_correlated_is_the_chain_where_owner_alone_finds_none",
    "test_plug_points.ChainTests.test_chain_parent_and_register_agree_on_every_kind_of_parent",
    "test_plug_points.ErrandTests.test_its_guard_permits_its_one_write_with_recovery_on_and_nothing_holding_it",
    "test_plug_points.MovedTests.test_every_move_the_engine_writes_is_told_in_the_order_it_was_written",
    "test_plug_points.MovedTests.test_null_is_never_told",
    "test_plug_points.SenderTests.test_a_channel_that_never_enters_the_guard_is_held_to_it_all_the_same",
    "test_plug_points.SenderTests.test_the_hook_is_never_handed_cores_backend",
    "test_plug_points.SenderTests.test_the_pre_send_look_still_stops_a_channel",
    "test_plug_points.TickTests.test_the_standard_edition_reads_no_consent_for_an_outcome_it_asks_nobody_about",
    "test_plug_points.UnloadedTests.test_a_pause_that_commits_after_the_pre_send_look_stops_the_route_at_the_guard",
}
GUI = "bash plans/proof/gui_lock.sh python -X utf8 tests/rustdiff/rust_lanes.py --lane standard --files " \
      "tests/test_host_row_menu.py"


def failed_tests(document: dict) -> set:
    """The test ids (a subtest's base id) that did not pass."""
    return {key.split(" ", 1)[0] for key, word in (document.get("outcomes") or {}).items()
            if word not in ("pass", "skip", "expected_failure")}


def lane(names, environment, outcomes=None) -> int:
    return subprocess.run([sys.executable, "-X", "utf8", str(HERE / "rust_lanes.py"), "--lane", "standard", "--files",
                           *("tests/%s.py" % name for name in names)] + (["--outcomes", outcomes] if outcomes else []),
                          cwd=ROOT, env=environment, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode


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
    with tempfile.TemporaryDirectory(prefix="car-rediff-coreharness-") as scratch:
        environment = dict(os.environ, CAR_NO_REAL_ENGINE="1",
                           CODEX_AUTO_RESUME_CODEX_EXE=str(Path(scratch) / "no-codex" / "codex.exe"))
        environment.pop("CODEX_AR_CORE", None)
        python = subprocess.run([sys.executable, "-X", "utf8", "-m", "unittest", "test_rust_proxy_harness"], cwd=ROOT,
                                env=dict(environment, PYTHONPATH=os.pathsep.join(("src", "tests"))),
                                stdin=subprocess.DEVNULL, creationflags=NO_WINDOW).returncode
        environment.pop("PYTHONPATH", None)
        rust = lane(PASSING, environment)
        record = str(Path(scratch) / "plug_points.json")
        lane(["test_plug_points"], environment, record)
        try:
            document = json.loads(Path(record).read_text(encoding="utf-8"))
        except (OSError, ValueError):
            document = {}
        ran = bool(document.get("outcomes"))
        unexpected = sorted(failed_tests(document) - AMENDMENT)
        for name in unexpected:
            print("test_plug_points: not on the amendment list: %s" % name)
        plug_points = ran and not unexpected
    print("rediff against %s: python lane %s, rust core %s, test_plug_points %s" % (
        tag, "OK" if python == 0 else "FAILED", "OK" if rust == 0 else "FAILED",
        "OK (only the amendment list fails)" if plug_points else "FAILED"))
    print("the GUI file, through the GUI lock: %s" % GUI)
    return 0 if python == 0 and rust == 0 and plug_points else 1


if __name__ == "__main__":
    sys.exit(main())
