"""The core proxy's proof (TESTS-RUST-DESIGN 6): a test file, run on the reference lane and on the Rust lane through the
core proxy, test by test, as advproxy/ledger.py proves the advanced files.

    python -X utf8 tests/rustdiff/coreproxy/ledger.py                       every CORE-LEDGER row, checked against the tree
    python -X utf8 tests/rustdiff/coreproxy/ledger.py --run FILE ... [--edition standard|advanced] [--json OUT]
    python -X utf8 tests/rustdiff/coreproxy/ledger.py --faults FILE ... [--methods m1,m2] [--json OUT]

`--run` runs each file (tests/test_*.py) once on each lane through scripts/test_parts.py's worker - the reference lane
(the v0.6.26 Python core: no CODEX_AR_CORE) and the Rust lane (CODEX_AR_CORE=rust: the shim, the engine proxy and the
core proxy, CODEX_AR_COREPROXY_COUNT counting each forwarded call) - and prints per file: the tests HELD (passed on both,
and the file reached the core proxy), DIFFER (passed on the reference, not on Rust: a real difference or a limit of the
proxy, named one by one), and the forwarded calls made. `--faults` runs the Rust lane once per forwarded method with
CAR_COREPROXY_FAULT=<method> (car-harness coreproxy_store.rs `fault`: that method's answer changed) and records the test
ids each fault killed (passed without it, not with it): a forward no test kills is not counted as held.

Both lanes run on the interpreter running this script by default (the lanes' own CI Python); `--reference-python
bundled|system|PATH` runs them on refpython's choice instead, as advproxy/ledger.py does. Each lane's homes are a scratch
profile of the run (advproxy/ledger.py `lane_environment`): nothing reads this PC's Codex home or installation.

CORE-LEDGER (beside this file) is the record: one row a test file, tab-separated -
    file    edition    held    differ    seat    forwards
`held` the count of test ids passed on both lanes with the proxy reached, `differ` the count of DIFFER ids (each in
DIFFERS below with its reason). Rows only grow; a row leaves only with the forward that made it.
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
LEDGER = HERE / "CORE-LEDGER"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
COLUMNS = ("file", "edition", "held", "differ", "seat", "forwards")


def _load(name, path):
    found = sys.modules.get(name)
    if found is None:
        spec = importlib.util.spec_from_file_location(name, path)
        found = importlib.util.module_from_spec(spec)
        sys.modules[name] = found
        spec.loader.exec_module(found)
    return found


table = _load("rustdiff_coreproxy_table", HERE / "table.py")

# A test that passes on the reference and not on Rust, with why (ledger --run names them): kept here so CORE-LEDGER's
# `differ` count is explained id by id. "limit": the test reaches into the reference's internals in a way no forward can
# carry (it replaces the store's connection, or patches the reference's sqlite3 module); "differ": a real difference of
# the Rust core, for the main session (file:line of the Python side, both answers).
DIFFERS: dict = {
    # seat coreproxy-store (run 2026-12-06, standard and advanced editions, Python 3.13.15: the same ids)
    "test_store.CrashInjectionTests.test_T19_register_with_a_parent_is_all_or_nothing": ('limit', "replaces the store's `_connection` with a crashing one (tests/test_store.py:763): car-store's own connection, in car-harness, is not the object the test replaced, so nothing crashes"),
    "test_store.CrashInjectionTests.test_T19_reserve_is_all_or_nothing": ('limit', "replaces the store's `_connection` with a crashing one (tests/test_store.py:763): car-store's own connection, in car-harness, is not the object the test replaced, so nothing crashes"),
    "test_store.MigrationTests.test_T19_T37_a_crash_during_migration_leaves_the_old_schema_or_the_new": (
        "limit", "patches the reference's `store.sqlite3.connect` (tests/test_store.py:1649, 1662) to count and crash its "
                 "connections: car-store's are Rust's, so none is counted (IndexError on the empty list)"),
    "test_store.StoreTests.test_a_row_with_a_column_this_version_does_not_know_is_a_record_schema_error": (
        "differ", "a column added by another connection after car-store's opened (ALTER TABLE, tests/test_store.py:431): "
                  "the reference reads the row as `SELECT *` sees it now and raises RecordSchemaMismatch 'Invalid record "
                  "schema' (src/codex_auto_resume/store/session.py:142 `_row`, validate.py); car-store takes the column "
                  "names before the first step (rust/crates/car-store/src/value.rs:231-232 `rows`), from the statement "
                  "prepared on its stale schema, and returns the row without the new column - no raise"),
    # seat 3a2 (run 2026-12-06): LegacyStore and the downgrades
    "test_downgrade.ConvertedStateUnderTheInstallLockTests.test_a_notifications_cancel_and_the_commands_under_the_lock_upgrade_nothing": ('limit', 'the test skips itself on the Rust lane (CODEX_AR_CORE=rust, with or without the proxy): a check the Rust core cannot be asked; its twin is in rust/crates/car-bin/tests'),
    "test_downgrade.ConvertedStateUnderTheInstallLockTests.test_the_installers_own_setup_switches_through_the_older_store_and_its_watcher_upgrades": ('limit', 'the test skips itself on the Rust lane (CODEX_AR_CORE=rust, with or without the proxy): a check the Rust core cannot be asked; its twin is in rust/crates/car-bin/tests'),
    "test_single_rules.InstalledHomeTests.test_the_bridge_and_the_mcp_server_find_the_same_home": ("limit", "skipped by the test itself on the Rust lane, with or without the proxy"),
    "test_single_rules.Utf8Tests.test_the_mcp_server_states_it_on_both_streams_and_tolerates_only_a_missing_method": ("limit", "skipped by the test itself on the Rust lane, with or without the proxy"),
    "test_state_readable_from.MarkTests.test_a_mark_written_in_a_transaction_goes_with_it": ("limit", "patches the reference's private `Store._read_settings` (tests/test_state_readable_from.py:144) to raise: car-store reads its settings itself, so the open succeeds"),
    "test_state_readable_from.LaterStateTests.test_a_record_a_later_version_changed_under_this_one_still_hands_it_over": ("differ", "the column added under a running store again (tests/test_state_readable_from.py:209): the reference raises RecordSchemaMismatch (src/codex_auto_resume/store/session.py:142); car-store reads the row by its stale column names (rust/crates/car-store/src/value.rs:231-232) - seat storecol's"),
    # seat 3a2 (run 2026-12-06): test_plug_points, three of whose tests read the reference's side connection
    "test_plug_points.LedgerTests.test_a_ledger_attaches_no_file_the_connection_has_already": ("limit", "reads `PRAGMA database_list` on the store's `_connection` (tests/test_plug_points.py:1111) for the ledger's ATTACH: the proxy's `_connection` is a side connection of the test's, and the ledger attached on car-store's own in car-harness (the attaches the test refuses are refused there too: `done` stays empty)"),
    "test_plug_points.LedgerTests.test_the_standard_editions_claim_runs_no_statement_it_did_not_run": ("limit", "traces the store's `_connection` (tests/test_plug_points.py:1261) for the claim's SAVEPOINT: car-store's statements run on its own connection in car-harness, so the side connection traces none"),
    "test_plug_points.TickTests.test_the_standard_edition_reads_no_consent_for_an_outcome_it_asks_nobody_about": ("limit", "traces the store's `_connection` (tests/test_plug_points.py:1346) to count consent reads: car-store's reads are on its own connection in car-harness, so the side connection counts none"),
    "test_plug_points.MovedTests.test_null_is_never_told": ("limit", "skipped by the test itself on the Rust lane, with or without the proxy (its twin: rust/crates/car-engine/tests/twin_null_never_told.rs)"),
}


# The mutation kills (`--faults`, seat coreproxy-store, 2026-12-06, the 9 store files of CORE-LEDGER's first rows): each
# forwarded method whose fault (CAR_COREPROXY_FAULT) killed a test here, with up to two of the ids it killed. A forwarded
# method not here is not counted as held: NOT KILLED by the files that call it (schema_version, usage_checks_asked,
# usage_checks_shown: the 9 files never look at their answer), or called by none of them yet (the 19 other FORWARDED).
# Seat 3a2 (2026-12-06, the 10 files that call its forwards): submission_guard, downgrade_state, LegacyStore.settings and
# LegacyStore.disabled_threads killed; NOT KILLED by the 7 files that call them: LegacyStore.set_enabled, .cancel_thread
# (their answer is None: not run) and .status_counts. Over test_plug_records, test_plug_points, test_paused_residents:
# errand_guard, record_guard and reserve_record killed; LegacyStore.thread_enabled, .set_thread_enabled and .thread_of are
# called by no ledger file yet (not counted held).
KILLS = {
    'LegacyStore.disabled_threads': ['test_single_rules.OpeningTests.test_a_schema_4_state_under_its_watcher_is_opened_as_that_watchers'],
    'LegacyStore.settings': ['test_control_v3.UpgradeWindowTests.test_only_what_reduces_automation_works_until_the_old_watcher_stops', 'test_control_v3.UpgradeWindowTests.test_under_an_older_v0_6_watcher_too_only_what_reduces_automation_works'],
    'all_records': ['test_diagnostics.DiagnosticsTests.test_aliases_are_consistent_inside_one_file', 'test_diagnostics.DiagnosticsTests.test_aliases_differ_between_files'],
    'cancel_interruption': ['test_control_v3.ChainCancelTests.test_cancel_reaches_every_record_of_the_task_and_no_other', 'test_control_v3.ChainCancelTests.test_cancelling_a_finished_task_says_so'],
    'cancel_thread': ['test_store.StoreTests.test_cancel_only_target_thread_and_keep_sent_for_reconciliation'],
    'claimed_on_thread': ['test_dont_postpone.EngineTests.test_a_pause_still_holds_it', 'test_dont_postpone.EngineTests.test_it_goes_at_the_windows_time_after_and_every_gate_still_runs'],
    'correlate': ['test_store.JournalTests.test_T39_invalid_client_id_and_turn_status_do_not_stop_a_correlation', 'test_store.TransitionTableTests.test_T12_a_recovery_turn_is_written_once'],
    'disabled_threads': ['test_control_v3.UpgradeWindowTests.test_only_what_reduces_automation_works_until_the_old_watcher_stops'],
    'downgrade_state': ['test_schema_v5.DowngradeToV4Tests.test_every_row_is_kept_and_none_of_another_home_is_left_to_act_on', 'test_schema_v5.DowngradeToV4Tests.test_refused_while_a_record_of_another_home_may_be_queued'],
    'errand_guard': ['test_plug_points.ErrandTests.test_a_guard_enters_once_and_an_errand_asks_for_at_most_eight', 'test_plug_points.ErrandTests.test_a_pause_that_commits_between_its_ask_and_its_write_refuses_the_write'],
    'events': ['test_diagnostics.DiagnosticsTests.test_aliases_are_consistent_inside_one_file'],
    'failure_marks': ['test_failure_seen.SeenFileTests.test_an_acknowledgement_covers_a_failure_stamped_ahead_of_the_clock', 'test_failure_seen.StoreMarkTests.test_a_claim_handed_back_unsent_is_no_recovery_on_its_way'],
    'get': ['test_store_guards.AllowedMovesTests.test_a_cancellation_stays_asked_for', 'test_store_guards.AllowedMovesTests.test_a_record_that_was_never_submitted_moves_freely'],
    'heartbeat': ['test_still_usage.CaptureHeartbeatTests.test_the_holder_s_beats_keep_the_sample_reading'],
    'hide_history': ['test_control_v3.HistoryAndStatisticsTests.test_clear_history_hides_finished_records_and_keeps_them_counting'],
    'history': ['test_control_v3.HistoryAndStatisticsTests.test_clear_history_hides_finished_records_and_keeps_them_counting'],
    'open': ['test_control_v3.UpgradeWindowTests.test_a_newer_state_is_never_called_damage', 'test_control_v3.UpgradeWindowTests.test_only_what_reduces_automation_works_until_the_old_watcher_stops'],
    'open_objection_window': ['test_dont_postpone.StoreTests.test_it_never_goes_past_an_objection_window'],
    'others_in_flight': ['test_dont_postpone.EngineTests.test_it_goes_at_the_windows_time_after_and_every_gate_still_runs'],
    'pending': ['test_dont_postpone.ControlTests.test_it_answers_with_the_time_left_and_the_later_check'],
    'postpone': ['test_dont_postpone.ControlTests.test_it_answers_with_the_time_left_and_the_later_check', 'test_dont_postpone.ControlTests.test_it_sends_nothing_and_changes_only_the_time'],
    'recent_claim_count': ['test_store.StoreTests.test_daily_cap_counts_reclaims_without_using_the_prunable_journal'],
    'recent_claims': ['test_dont_postpone.EngineTests.test_it_goes_at_the_windows_time_after_and_every_gate_still_runs'],
    'record_gates': ['test_postpone_and_tiers.QuietHoursEngineTests.test_a_recovery_that_falls_due_in_quiet_hours_waits_until_they_end', 'test_postpone_and_tiers.TierEngineTests.test_ask_first_holds_it_says_so_and_only_a_release_lets_it_go'],
    'record_guard': ['test_plug_records.InFlightTests.test_its_marker_in_codex_history_is_delivered', 'test_plug_records.WaitingTests.test_a_pause_or_the_conversation_switched_off_before_the_launch_sends_nothing'],
    'records_in': ['test_dont_postpone.EngineTests.test_a_pause_still_holds_it', 'test_dont_postpone.EngineTests.test_it_goes_at_the_windows_time_after_and_every_gate_still_runs'],
    'register': ['test_postpone_and_tiers.StoreTests.test_a_hold_given_at_detection_is_kept_and_checked', 'test_postpone_and_tiers.TierEngineTests.test_ask_first_holds_it_says_so_and_only_a_release_lets_it_go'],
    'release_claim': ['test_control_v3.HistoryAndStatisticsTests.test_the_timeline_code_is_the_code_the_listing_shows'],
    'release_hold': ['test_postpone_and_tiers.ControlTests.test_a_held_task_has_no_time_and_no_header_says_it_is_checked', 'test_postpone_and_tiers.ControlTests.test_a_tier_from_a_row_holds_what_waits_and_a_release_lets_it_go'],
    'release_withdrawn': ['test_store.NeverBackToWaitingTests.test_neither_release_hands_a_resent_record_back_to_a_wait', 'test_store.ReleaseWithdrawnTests.test_T24_release_after_a_paused_withdrawal_returns_to_waiting'],
    'request_retry_now': ['test_control_v3.HistoryAndStatisticsTests.test_the_timeline_code_is_the_code_the_listing_shows', 'test_control_v3.RefusalCodeTests.test_each_retry_now_refusal_arrives_as_its_own_code'],
    'reserve': ['test_dont_postpone.StoreTests.test_a_claimed_record_is_not_a_waiting_one'],
    'reserve_detailed': ['test_store_guards.AllowedMovesTests.test_a_send_is_disproved_and_the_record_waits_again', 'test_store_guards.AllowedMovesTests.test_a_send_that_reached_the_queue_is_not_forgotten_even_from_submitting'],
    'reserve_record': ['test_plug_records.WaitingTests.test_a_ledger_that_holds_or_raises_holds_it_and_null_claims_none', 'test_plug_records.WaitingTests.test_nothing_of_cores_in_flight_in_the_conversation_and_the_claim_asks_again'],
    'restore_budget': ['test_store.CancelTests.test_T21_cancel_applies_to_every_row_of_the_chain', 'test_store.RestoreBudgetTests.test_T26_reset_clears_every_budget_counter_and_nothing_else'],
    'restore_budget_detailed': ['test_control_v3.RefusalCodeTests.test_a_record_that_ended_is_never_told_it_has_attempts_left', 'test_control_v3.RefusalCodeTests.test_each_restore_budget_refusal_arrives_as_its_own_code'],
    'set_enabled': ['test_store_guards.AllowedMovesTests.test_a_send_is_disproved_and_the_record_waits_again', 'test_store_guards.AllowedMovesTests.test_a_send_that_reached_the_queue_is_not_forgotten_even_from_submitting'],
    'set_thread_enabled': ['test_control_v3.ThreadSwitchTests.test_a_conversation_can_be_switched_back_on'],
    'set_thread_tier': ['test_postpone_and_tiers.ControlTests.test_a_tier_from_a_row_holds_what_waits_and_a_release_lets_it_go', 'test_postpone_and_tiers.ControlTests.test_a_tier_is_one_of_the_list_and_a_row_must_still_be_its_record'],
    'settings': ['test_dont_postpone.ControlTests.test_it_answers_with_the_time_left_and_the_later_check', 'test_dont_postpone.EngineTests.test_a_pause_still_holds_it'],
    'statistics': ['test_control_v3.HistoryAndStatisticsTests.test_clear_history_hides_finished_records_and_keeps_them_counting'],
    'status_counts': ['test_store.StoreTests.test_terminal_never_reactivated'],
    'submission_guard': ['test_launch_pool.NoPoolTests.test_an_answer_core_does_not_take_starts_no_thread', 'test_launch_pool.PoolTests.test_a_pause_committed_after_the_claim_stops_the_launch_and_the_claim_is_given_back'],
    'thread_enabled': ['test_dont_postpone.EngineTests.test_a_pause_still_holds_it', 'test_dont_postpone.EngineTests.test_it_goes_at_the_windows_time_after_and_every_gate_still_runs'],
    'thread_tier': ['test_postpone_and_tiers.StoreTests.test_a_tier_that_asks_holds_what_waits_and_one_that_asks_less_lets_nothing_go', 'test_postpone_and_tiers.TierEngineTests.test_a_conversation_of_its_own_tier_opens_one_whatever_the_default'],
    'thread_tiers': ['test_postpone_and_tiers.ControlTests.test_a_tier_from_a_row_holds_what_waits_and_a_release_lets_it_go', 'test_postpone_and_tiers.StoreTests.test_a_tier_that_asks_holds_what_waits_and_one_that_asks_less_lets_nothing_go'],
    'unpostpone': ['test_dont_postpone.ControlTests.test_it_answers_with_the_time_left_and_the_later_check', 'test_dont_postpone.ControlTests.test_it_refuses_in_its_own_words'],
    'update': ['test_store_guards.AllowedMovesTests.test_a_cancellation_stays_asked_for', 'test_store_guards.AllowedMovesTests.test_a_record_that_was_never_submitted_moves_freely'],
    'watcher_status': ['test_still_usage.CaptureHeartbeatTests.test_the_holder_s_beats_keep_the_sample_reading'],
}

def read_ledger(path: Path = LEDGER) -> list:
    """CORE-LEDGER's rows as dicts (COLUMNS), comments and blank lines left out."""
    rows = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        cells = line.split("\t")
        if len(cells) != len(COLUMNS):
            raise ValueError("CORE-LEDGER row has %d cells, not %d: %r" % (len(cells), len(COLUMNS), line))
        row = dict(zip(COLUMNS, cells))
        row["held"], row["differ"] = int(row["held"]), int(row["differ"])
        rows.append(row)
    return rows


def _lane_environment(base: dict, profile: Path) -> dict:
    """advproxy/ledger.py's lane guard: every home and installation root inside the run's scratch profile."""
    advledger = _load("rustdiff_advproxy_ledger_for_core", HERE.parent / "advproxy" / "ledger.py")
    return advledger.lane_environment(base, profile)


def _lane(files, rust: bool, edition: str, scratch: Path, fault: str | None = None, python: str | None = None):
    tag = ("rust" if rust else "python") + ("-" + fault if fault else "")
    report = scratch / (tag + ".json")
    counts = scratch / (tag + "-counts.txt")
    paths = ["src", os.path.join("advanced", "src")] if edition == "advanced" else ["src"]
    base = dict(os.environ, PYTHONPATH=os.pathsep.join(paths))
    for name in ("CODEX_AR_CORE", "CODEX_AR_EDITION", "CAR_COREPROXY_FAULT", "CODEX_AR_COREPROXY_COUNT",
                 "CODEX_AR_COREPROXY"):
        base.pop(name, None)
    if edition == "advanced":
        base["CODEX_AR_EDITION"] = "advanced"
    if rust:
        # the core proxy is opt-in (shim.py `core`): the Rust lane asks for it; the reference lane leaves it unset
        base.update(CODEX_AR_CORE="rust", CODEX_AR_COREPROXY="1", CODEX_AR_COREPROXY_COUNT=str(counts))
        if fault:
            base["CAR_COREPROXY_FAULT"] = fault
    environment = _lane_environment(base, scratch / ("profile-" + tag))
    command = [python or sys.executable, "-X", "utf8", str(ROOT / "scripts" / "test_parts.py"), "--worker", "tests",
               "--report", str(report), *files]
    if python is not None and python != sys.executable:
        refpython = _load("rustdiff_refpython_for_core", HERE.parent / "refpython.py")
        # a test lane, not a reference: tests/ bring tests/no_real_codex.py (test_parts' worker installs it) and their own
        # stand-ins, so refguard's program does not run here (guard=False; test_rustdiff_refguard names this file too)
        command = refpython.script_command(ROOT / "scripts" / "test_parts.py", "--worker", "tests", "--report",
                                           str(report), *files, paths=[ROOT, ROOT / "src", ROOT / "tests"],
                                           guard=False)
    subprocess.run(command, cwd=str(ROOT), env=environment, creationflags=NO_WINDOW, capture_output=True)
    outcomes = {}
    if report.is_file():
        found = json.loads(report.read_text(encoding="utf-8"))
        outcomes = dict(found.get("outcomes") or {}) if isinstance(found, dict) else {}
    calls = {}
    if counts.is_file():
        for line in counts.read_text(encoding="utf-8").splitlines():
            for call, number in json.loads(line)["counts"].items():
                calls[call] = calls.get(call, 0) + number
    return outcomes, calls


def judge(want: dict, got: dict, calls: dict) -> dict:
    """HELD, DIFFER and the rest of one file's two lanes."""
    reached = sum(calls.values()) > 0
    held = sorted(key for key, outcome in got.items() if outcome == "pass" and want.get(key) == "pass" and reached)
    differ = sorted(key for key, outcome in want.items() if outcome == "pass" and got.get(key) != "pass")
    gained = sorted(key for key, outcome in got.items() if outcome == "pass" and want.get(key) not in (None, "pass"))
    return {"held": held, "differ": differ, "gained": gained, "reached": reached,
            "reference": len(want), "rust": len(got)}


def run(files, edition: str, python: str | None, out: dict) -> int:
    worst = 0
    for name in files:
        started = time.perf_counter()
        with tempfile.TemporaryDirectory(prefix="car-coreproxy-") as scratch:
            scratch = Path(scratch)
            want, _ = _lane([name], False, edition, scratch, python=python)
            got, calls = _lane([name], True, edition, scratch, python=python)
        verdict = judge(want, got, calls)
        verdict.update(calls=calls, seconds=round(time.perf_counter() - started, 1), outcomes_rust=got,
                       outcomes_reference=want)
        out[name] = verdict
        worst = worst or (1 if verdict["differ"] or not verdict["reached"] else 0)
        print("%-44s held %d  differ %d  gained %d  (reference %d, rust %d tests)  forwarded calls %d  %.0fs" % (
            name, len(verdict["held"]), len(verdict["differ"]), len(verdict["gained"]), verdict["reference"],
            verdict["rust"], sum(calls.values()), verdict["seconds"]), flush=True)
        for key in verdict["differ"]:
            print("    DIFFER %s  (reference pass, rust %s)" % (key, got.get(key, "absent")), flush=True)
    return worst


def fault_name(call: str) -> str | None:
    """The name CAR_COREPROXY_FAULT takes for a counted call (coreproxy_store.rs `faulted`): a method, a guard
    (`submission_guard`, ...), `LegacyStore.<method>`, `downgrade_state` or `open`; None for what has no fault."""
    head, _, method = call.partition(" ")
    if head in ("coreproxy.store.call", "coreproxy.store.guard_enter") and method:
        return method
    if head == "coreproxy.store.legacy_call" and method:
        return "LegacyStore." + method
    return {"coreproxy.store.open": "open", "coreproxy.store.downgrade": "downgrade_state"}.get(head)


def faults(files, edition: str, python: str | None, methods, out: dict) -> int:
    """Each method's fault on the Rust lane of the files that call it, the quickest first, until one file's tests die:
    the ids it killed (passed without the fault, not with it). A method no file kills is NOT KILLED (not counted held)."""
    with tempfile.TemporaryDirectory(prefix="car-coreproxy-faults-") as scratch:
        scratch = Path(scratch)
        base, used, cost = {}, {}, {}
        for name in files:
            started = time.perf_counter()
            got, calls = _lane([name], True, edition, scratch, python=python)
            cost[name] = time.perf_counter() - started
            base[name] = got
            for call in calls:
                faulted = fault_name(call)
                if faulted:
                    used.setdefault(faulted, set()).add(name)
        for method in (methods or sorted(used)):
            killed, tried = [], []
            for name in sorted(used.get(method, ()), key=lambda each: cost[each]):
                tried.append(name)
                got, _ = _lane([name], True, edition, scratch, fault=method, python=python)
                killed += sorted(key for key, outcome in base[name].items()
                                 if outcome == "pass" and got.get(key) != "pass")
                if killed:
                    break
            out[method] = {"files": sorted(used.get(method, ())), "tried": tried, "killed": killed}
            print("%-26s files %d tried %d  killed %d%s" % (method, len(used.get(method, ())), len(tried), len(killed),
                                                           ("  e.g. " + killed[0]) if killed else "  NOT KILLED"),
                  flush=True)
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--run", nargs="+")
    parser.add_argument("--faults", nargs="+")
    parser.add_argument("--methods", help="comma-separated: the forwarded methods to fault (default every one used)")
    parser.add_argument("--edition", choices=("standard", "advanced"), default="standard")
    parser.add_argument("--reference-python", metavar="bundled|system|PATH")
    parser.add_argument("--json", help="the verdicts, every test id, written here")
    args = parser.parse_args()
    python = None
    if args.reference_python:
        refpython = _load("rustdiff_refpython_for_core", HERE.parent / "refpython.py")
        refpython.select(args.reference_python)
        python = str(refpython.interpreter())
    out, code = {}, 0
    if args.run:
        code = run(args.run, args.edition, python, out)
    elif args.faults:
        code = faults(args.faults, args.edition, python, args.methods.split(",") if args.methods else None, out)
    else:
        for row in read_ledger():
            print("%-44s %-9s held %4d  differ %3d  %s  %s" % (row["file"], row["edition"], row["held"], row["differ"],
                                                              row["seat"], row["forwards"]))
        return 0
    if args.json:
        Path(args.json).write_text(json.dumps(out, indent=1, sort_keys=True), encoding="utf-8")
    return code


if __name__ == "__main__":
    sys.exit(main())
