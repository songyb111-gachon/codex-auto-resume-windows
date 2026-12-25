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
    # seat 3a2 (run 2026-12-06): LegacyStore and the downgrades
    "test_downgrade.ConvertedStateUnderTheInstallLockTests.test_a_notifications_cancel_and_the_commands_under_the_lock_upgrade_nothing": ('limit', 'the test skips itself on the Rust lane (CODEX_AR_CORE=rust, with or without the proxy): a check the Rust core cannot be asked; its twin is in src/rust/crates/car-bin/tests'),
    "test_downgrade.ConvertedStateUnderTheInstallLockTests.test_the_installers_own_setup_switches_through_the_older_store_and_its_watcher_upgrades": ('limit', 'the test skips itself on the Rust lane (CODEX_AR_CORE=rust, with or without the proxy): a check the Rust core cannot be asked; its twin is in src/rust/crates/car-bin/tests'),
    "test_single_rules.InstalledHomeTests.test_the_bridge_and_the_mcp_server_find_the_same_home": ("limit", "skipped by the test itself on the Rust lane, with or without the proxy"),
    "test_single_rules.Utf8Tests.test_the_mcp_server_states_it_on_both_streams_and_tolerates_only_a_missing_method": ("limit", "skipped by the test itself on the Rust lane, with or without the proxy"),
    "test_state_readable_from.MarkTests.test_a_mark_written_in_a_transaction_goes_with_it": ("limit", "patches the reference's private `Store._read_settings` (tests/test_state_readable_from.py:144) to raise: car-store reads its settings itself, so the open succeeds"),
    # seat 3a2 (run 2026-12-06): test_plug_points, three of whose tests read the reference's side connection
    "test_plug_points.LedgerTests.test_a_ledger_attaches_no_file_the_connection_has_already": ("limit", "reads `PRAGMA database_list` on the store's `_connection` (tests/test_plug_points.py:1111) for the ledger's ATTACH: the proxy's `_connection` is a side connection of the test's, and the ledger attached on car-store's own in car-harness (the attaches the test refuses are refused there too: `done` stays empty)"),
    "test_plug_points.LedgerTests.test_the_standard_editions_claim_runs_no_statement_it_did_not_run": ("limit", "traces the store's `_connection` (tests/test_plug_points.py:1261) for the claim's SAVEPOINT: car-store's statements run on its own connection in car-harness, so the side connection traces none"),
    "test_plug_points.TickTests.test_the_standard_edition_reads_no_consent_for_an_outcome_it_asks_nobody_about": ("limit", "traces the store's `_connection` (tests/test_plug_points.py:1346) to count consent reads: car-store's reads are on its own connection in car-harness, so the side connection counts none"),
    "test_plug_points.MovedTests.test_null_is_never_told": ("limit", "skipped by the test itself on the Rust lane, with or without the proxy (its twin: src/rust/crates/car-engine/tests/twin_null_never_told.rs)"),
    # seat cpcodex (run 2026-12-06, standard edition, Python 3.13.15)
    "test_source.LocalSourceTests.test_a_deleted_file_is_nothing_to_project_and_one_that_cannot_be_stated_is_unknown": (
        "limit", "patches the reference's `Path.stat` to raise PermissionError for the rollout (tests/test_source.py:764): "
                 "car-codex states the file with Rust's own std::fs, which the patch does not reach, so `activity` reads "
                 "it and answers history True, not the None of a file that cannot be stated"),
    "test_checkup.VerdictTests.test_it_asks_the_watchers_own_rule": (
        "limit", "patches the reference's `values.OWN_THREAD_SOURCES` to {'user'} (tests/test_checkup.py:82): car-codex's "
                 "eligibility reads its own `OWN_THREAD_SOURCES` (src/rust/crates/car-codex/src/values.rs:19), which the patch "
                 "does not reach, so the chatgpt_handoff conversation is still brought, not skipped as another kind"),
    # seat coreproxy-platform (run 2026-12-06, standard edition, Python 3.13)
    "test_power_action.DocumentTests.test_anything_else_is_refused": (
        "limit", "hands read_document an arming whose `carried` is a tuple (tests/test_power_action.py:123): the "
                 "reference refuses it (src/codex_auto_resume/poweraction.py:164, `isinstance(carried, list)`), but JSON "
                 "has no tuple, so car-policy reads a list and accepts the document - a file the watcher reads is JSON "
                 "and never holds a tuple"),
    "test_tray_cards.AppWiringTests.test_with_the_card_hosted_a_notice_goes_to_the_card_and_raises_no_toast": (
        "limit", "patches the reference's private `notify._local_time` (tests/test_tray_cards.py:100) to build its "
                 "expected notice: the forwarded content's time is car-surface's own clock, which the patch cannot reach"),
    # seat cpint (the four areas merged, run 2026-12-07, both editions, Python 3.13): a file one seat proved, now reached
    # by another seat's forwards too - each a limit of that forward, none a difference of the Rust core
    "test_domain_vectors.InterruptionIdTests.test_detection_gives_each_failure_its_recorded_id": (
        "limit", "patches the reference's `codex.values.epoch` to open Codex's 2000-2100 window for the vectors outside it "
                 "(tests/test_domain_vectors.py:94): `codex.detect` is forwarded whole to car-codex (seat cpcodex), whose "
                 "own epoch the patch cannot reach, so the zero, negative and subnormal times are no failure (None)"),
    "test_single_rules.EpochTests.test_codex_history_accepts_2000_to_2100": (
        "limit", "hands `codex.epoch` an int subclass (`Stamp`, tests/test_single_rules.py:506) the reference's exact check "
                 "refuses: JSON carries it to car-codex (seat cpcodex's forward) as a plain int, which is accepted"),
    "test_notice_stay.SettingTests.test_it_is_offered_in_the_dashboard_alone": (
        "limit", "registers an edition's notice kind in the test's own Python process (`notice_kinds.register`, "
                 "tests/test_notice_stay.py:137): `settings.describe` is car-policy's (seat coreproxy-settings), which lists "
                 "the kinds the Rust side knows and cannot see a Python registry"),
    "test_notice_stay.SettingTests.test_a_save_where_an_edition_s_kind_has_no_box_keeps_it": (
        "limit", "registers an edition's notice kind in the test's own Python process (tests/test_notice_stay.py:158): "
                 "Control.update_settings is car-control's (seat coreproxy-settings), which keeps the id as one this "
                 "process lists no kind for, since it cannot see the Python registry"),
    "test_plug_points.StartRouteTests.test_a_decline_with_the_setting_off_asks_only_for_a_route": (
        "limit", "the test's Control has a plug of its own (tests/test_plug_points.py `Asked`): control.policy's SettingsMixin forward (seat coreproxy-settings, tests/rustdiff/coreproxy/settings.py:459) refuses a Control with a plug of its own - car-control cannot ask a plug that answers in Python - and a forward never falls back to the reference"),
    "test_plug_points.StartRouteTests.test_a_named_route_is_carried_out_outside_the_job": (
        "limit", "the test's Control has a plug of its own (tests/test_plug_points.py `Asked`): control.policy's SettingsMixin forward (seat coreproxy-settings, tests/rustdiff/coreproxy/settings.py:459) refuses a Control with a plug of its own - car-control cannot ask a plug that answers in Python - and a forward never falls back to the reference"),
    "test_plug_points.StartRouteTests.test_a_route_is_not_taken_while_an_installation_is_in_progress": (
        "limit", "the test's Control has a plug of its own (tests/test_plug_points.py `Asked`): control.policy's SettingsMixin forward (seat coreproxy-settings, tests/rustdiff/coreproxy/settings.py:459) refuses a Control with a plug of its own - car-control cannot ask a plug that answers in Python - and a forward never falls back to the reference"),
    "test_plug_points.StartRouteTests.test_a_route_that_refuses_records_the_code_and_starts_nothing": (
        "limit", "the test's Control has a plug of its own (tests/test_plug_points.py `Asked`): control.policy's SettingsMixin forward (seat coreproxy-settings, tests/rustdiff/coreproxy/settings.py:459) refuses a Control with a plug of its own - car-control cannot ask a plug that answers in Python - and a forward never falls back to the reference"),
    "test_plug_points.StartRouteTests.test_a_start_core_makes_itself_with_the_setting_on_asks_nothing": (
        "limit", "the test's Control has a plug of its own (tests/test_plug_points.py `Asked`): control.policy's SettingsMixin forward (seat coreproxy-settings, tests/rustdiff/coreproxy/settings.py:459) refuses a Control with a plug of its own - car-control cannot ask a plug that answers in Python - and a forward never falls back to the reference"),
    "test_plug_points.StartRouteTests.test_the_refusal_stands_when_the_plug_names_no_route": (
        "limit", "the test's Control has a plug of its own (tests/test_plug_points.py `Asked`): control.policy's SettingsMixin forward (seat coreproxy-settings, tests/rustdiff/coreproxy/settings.py:459) refuses a Control with a plug of its own - car-control cannot ask a plug that answers in Python - and a forward never falls back to the reference"),
    "test_plug_points.SurfaceTests.test_a_bridge_command_of_the_plugs_own_is_answered_by_it_and_by_nothing_else": (
        "limit", "the test's Control has a plug of its own (tests/test_plug_points.py `Asked`): control.policy's SettingsMixin forward (seat coreproxy-settings, tests/rustdiff/coreproxy/settings.py:459) refuses a Control with a plug of its own - car-control cannot ask a plug that answers in Python - and a forward never falls back to the reference"),
    "test_plug_points.SurfaceTests.test_the_diagnostics_bundle_redacts_what_a_plug_adds": (
        "limit", "the test's Control has a plug of its own (tests/test_plug_points.py `Asked`): control.policy's SettingsMixin forward (seat coreproxy-settings, tests/rustdiff/coreproxy/settings.py:459) refuses a Control with a plug of its own - car-control cannot ask a plug that answers in Python - and a forward never falls back to the reference"),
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
    # seat cpcodex (--faults 2026-12-06 over 18 of its 23 files, --methods its 80 switches: codex.py, classify.py, compat.py
    # FAULTS): 52 killed, every one these files call; the 28 others were called by none of them, so none is counted
    # held (named in docs/rust/GROUNDWORK.md, seat cpcodex).
    'codex.call.activity': ['test_source.LocalSourceTests.test_a_count_that_cannot_be_read_is_none', 'test_source.LocalSourceTests.test_a_crashed_turn_left_in_progress_holds_it_whatever_its_age'],
    'codex.call.cloud_tasks': ['test_checkup.VerdictTests.test_nothing_failed_and_cloud_tasks_say_so'],
    'codex.call.foreign_queued': ['test_engine_children.SeveralEngineChildrenTests.test_the_app_server_holding_codex_state_passes_the_app_gate'],
    'codex.call.identity': ['test_failures.IdentitySourceTests.test_a_multiline_name_is_dropped_rather_than_shown', 'test_failures.IdentitySourceTests.test_an_unknown_thread_yields_no_labels'],
    'codex.call.later_turns': ['test_source.LocalSourceTests.test_invalid_identity_and_timestamp', 'test_source.LocalSourceTests.test_later_turns_baseline_is_the_ordinal'],
    'codex.call.latest': ['test_engine_children.SeveralEngineChildrenTests.test_both_holding_it_still_waits_for_the_app', 'test_engine_children.SeveralEngineChildrenTests.test_the_app_server_holding_codex_state_passes_the_app_gate'],
    'codex.call.latest_failures': ['test_engine_children.SeveralEngineChildrenTests.test_both_holding_it_still_waits_for_the_app', 'test_engine_children.SeveralEngineChildrenTests.test_the_app_server_holding_codex_state_passes_the_app_gate'],
    'codex.call.marker_presence': ['test_source.LocalSourceTests.test_invalid_identity_and_timestamp', 'test_source.LocalSourceTests.test_marker_presence_counts_any_row_on_the_thread'],
    'codex.call.marker_rows': ['test_engine_children.SeveralEngineChildrenTests.test_the_app_server_holding_codex_state_passes_the_app_gate'],
    'codex.call.passed_over': ['test_agent_thread_trigger.AgentThreadTriggerTests.test_a_turn_started_from_the_input_box_is_taken_up', 'test_agent_thread_trigger.AgentThreadTriggerTests.test_the_excluded_say_why_as_they_always_did'],
    'codex.call.projection': ['test_engine_children.SeveralEngineChildrenTests.test_both_holding_it_still_waits_for_the_app', 'test_engine_children.SeveralEngineChildrenTests.test_the_app_server_holding_codex_state_passes_the_app_gate'],
    'codex.call.queue_row': ['test_source.LocalSourceTests.test_queue_row_exists_and_has_marker', 'test_source.LocalSourceTests.test_queue_row_is_scoped_to_the_thread'],
    'codex.call.queued_rows': ['test_source.LocalSourceTests.test_invalid_identity_and_timestamp', 'test_source.LocalSourceTests.test_queued_rows_invalid_client_id_is_none'],
    'codex.call.reset_hint': ['test_source.LocalSourceTests.test_detect_actual_shape', 'test_source.LocalSourceTests.test_missing_failure_event_no_guessed_reset'],
    'codex.call.resolve': ['test_codex_schema.RequiredColumnTests.test_a_database_missing_a_required_column_is_refused', 'test_codex_schema.RequiredColumnTests.test_the_synthetic_codex_home_builds_every_column_the_product_needs'],
    'codex.call.turn_item_counts': ['test_codex_schema.AdmissionReadTests.test_a_turns_items_are_counted_and_never_read'],
    'codex.call.turn_markers': ['test_source.LocalSourceTests.test_turn_markers_user_messages_of_that_turn'],
    'codex.call.turn_observation': ['test_engine_children.SeveralEngineChildrenTests.test_the_app_server_holding_codex_state_passes_the_app_gate'],
    'codex.call.turn_progress': ['test_source.LocalSourceTests.test_turn_progress_none_when_unreadable', 'test_source.LocalSourceTests.test_turn_progress_true_false'],
    'codex.call.written': ['test_checkup.FactTests.test_each_home_says_when_its_databases_were_written_and_which_is_current'],
    'codex.fn.codex.choose_reset': ['test_source.DetectionTests.test_low_usage_hint_is_not_adopted_as_reset', 'test_source.DetectionTests.test_multiple_blocking_windows_wait_for_last'],
    'codex.fn.codex.detect': ['test_failures.DetectionGateTests.test_only_recoverable_categories_are_ever_registered'],
    'codex.fn.codex.error_shape': ['test_failures.ShapeTests.test_each_form_is_told_apart'],
    'codex.fn.codex.json': ['test_turn_trigger_tail.TailTests.test_a_cut_on_a_lines_start_keeps_that_line', 'test_turn_trigger_tail.TailTests.test_a_file_over_the_limit_still_tells_its_latest_turn'],
    'codex.fn.codex.label': ['test_failures.DisplayLabelTests.test_a_label_is_never_multiline_or_unbounded', 'test_failures.DisplayLabelTests.test_a_normal_title_survives_unchanged'],
    'codex.fn.codex.normalize': ['test_source.DetectionTests.test_identity_stable_normalized_and_numeric'],
    'codex.fn.compat.accepted_word': ['test_compat_sequence_lead.SequenceLeadTests.test_a_cache_within_the_lead_still_restricts_after_it_expires'],
    'codex.fn.compat.aggregate': ['test_compat.EvaluateTests.test_aggregate_is_the_worst_and_speaks_the_stored_vocabulary', 'test_compat.EvaluateTests.test_local_checks_alone_are_todays_behaviour'],
    'codex.fn.compat.build_report': ['test_inventory_once.ReadTests.test_one_status_read_lists_the_processes_once'],
    'codex.fn.compat.combine': ['test_compat.ResolveTests.test_combine'],
    'codex.fn.compat.decode': ['test_compat_sequence_lead.SequenceLeadTests.test_a_cache_within_the_lead_still_restricts_after_it_expires', 'test_compat_sequence_lead.SequenceLeadTests.test_a_document_far_ahead_is_refused'],
    'codex.fn.compat.document_standing': ['test_compat_sequence_lead.SequenceLeadTests.test_a_cache_within_the_lead_still_restricts_after_it_expires', 'test_compat_sequence_lead.SequenceLeadTests.test_a_document_far_ahead_is_refused'],
    'codex.fn.compat.evaluate': ['test_compat_io.EvaluatorTests.test_f1_a_refused_engine_is_reported_incompatible_in_the_heartbeat', 'test_compat_io.EvaluatorTests.test_remote_verified_never_rescues_an_engine_that_lost_the_queue_flags'],
    'codex.fn.compat.evidence_for': ['test_compat.EvidenceTests.test_remote_data_cannot_lift_a_bundled_incompatible'],
    'codex.fn.compat.mcp_view': ['test_compat.ViewTests.test_the_number_a_model_reads_is_the_one_of_the_data_in_force', 'test_compat.ViewTests.test_what_a_model_may_read_is_codes_only'],
    'codex.fn.compat.parse_document': ['test_compat_sequence_lead.SequenceLeadTests.test_a_cache_within_the_lead_still_restricts_after_it_expires', 'test_compat_sequence_lead.SequenceLeadTests.test_a_document_far_ahead_is_refused'],
    'codex.fn.compat.parse_version': ['test_community_report.CountingTests.test_the_truth_table', 'test_community_report.ProductWrittenTests.test_a_report_the_product_wrote_itself_is_read_and_filed_under_its_name'],
    'codex.fn.compat.permits': ['test_compat.PermitTests.test_an_acknowledgement_does_not_carry_into_another_build', 'test_compat.PermitTests.test_an_opt_in_never_overrides_incompatible_or_unknown'],
    'codex.fn.compat.resolve': ['test_compat.ResolveTests.test_every_pair', 'test_compat.ResolveTests.test_nothing_but_a_local_pass_can_become_verified'],
    'codex.fn.compat.safe_version': ['test_app_server_check.WatcherTests.test_a_live_check_keeps_what_the_watcher_found_and_starts_no_process', 'test_app_server_check.WatcherTests.test_a_look_that_changes_writes_the_report_at_the_next_tick_not_at_the_next_interval'],
    'codex.fn.compat.unusable_view': ['test_wire_types.ContractTests.test_reported_for_builds_exactly_a_compat_reported'],
    'codex.fn.compat.validate_document': ['test_compat_sequence_lead.SequenceLeadTests.test_a_cache_within_the_lead_still_restricts_after_it_expires', 'test_compat_sequence_lead.SequenceLeadTests.test_a_document_far_ahead_is_refused'],
    'codex.fn.compat.validate_report': ['test_inventory_once.ReadTests.test_a_slow_list_costs_a_read_one_list_not_nine', 'test_inventory_once.ReadTests.test_one_status_read_lists_the_processes_once'],
    'codex.fn.compat.verified_versions': ['test_windows.BackendTests.test_the_adapter_verifies_exactly_what_the_bundled_registry_verifies'],
    'codex.fn.compat.view_of': ['test_app_server_check.WatcherTests.test_a_live_check_keeps_what_the_watcher_found_and_starts_no_process', 'test_app_server_check.WatcherTests.test_a_live_check_with_no_watcher_is_not_checked'],
    'codex.fn.failures.admits': ['test_failures.FenceTests.test_a_sign_in_failure_only_as_unauthorized_or_401_and_never_403', 'test_failures.FenceTests.test_codex_giving_up_only_on_a_server_error_or_none'],
    'codex.fn.failures.classify': ['test_failures.FenceTests.test_a_kind_switched_off_is_not_offered', 'test_failures.FenceTests.test_a_sign_in_failure_only_as_unauthorized_or_401_and_never_403'],
    'codex.fn.failures.is_recoverable': ['test_failures.TerminalTests.test_permanent_http_statuses_are_never_retried', 'test_failures.TerminalTests.test_structured_terminal_codes_are_never_retried'],
    'codex.fn.failures.readmits': ['test_failures.FenceTests.test_capacity_only_for_codex_at_capacity_and_while_server_errors_are_on', 'test_failures.FenceTests.test_every_other_kind_is_never_taken_up'],
    'codex.fn.failures.shape': ['test_failures.FenceTests.test_a_kind_switched_off_is_not_offered', 'test_failures.FenceTests.test_a_sign_in_failure_only_as_unauthorized_or_401_and_never_403'],
    'codex.fn.failures.takes': ['test_failures.FenceTests.test_a_kind_switched_off_is_not_offered', 'test_failures.FenceTests.test_a_sign_in_failure_only_as_unauthorized_or_401_and_never_403'],
    'codex.open': ['test_failures.IdentitySourceTests.test_a_multiline_name_is_dropped_rather_than_shown', 'test_failures.IdentitySourceTests.test_an_unknown_thread_yields_no_labels'],
    # seat coreproxy-platform (2026-12-06, 19 of its ledger files): a module function's forward, named module.function.
    # NOT KILLED (not counted held): poweraction.newest and notify.headline (called only inside car-policy's and
    # car-surface's own answers, never from Python here), notify.objection_content and restart_gave_up_content (no
    # ledger file calls them), objection_message, needs_you_label and needs_you_message (their files never look at
    # the words). held_message: killed in test_ladder_and_guards alone (--faults ... --methods notify.held_message).
    'notify.after_sleep_content': ['test_open_codex_click.ElseTests.test_a_notice_about_no_conversation_keeps_its_page'],
    'notify.attempt_failed_content': ['test_open_codex_click.ElseTests.test_an_edition_that_does_not_ask_leaves_every_notice_as_it_was', 'test_open_codex_click.ElseTests.test_every_notice_about_a_conversation_goes_to_codex_and_none_gains_a_button'],
    'notify.cancelled_content': ['test_notifier_show_lookup.ShowLookupTests.test_a_show_passed_in_is_still_the_one_used', 'test_notifier_show_lookup.ShowLookupTests.test_complete_raises_the_history_copy_and_the_toast_through_the_patched_show_content'],
    'notify.memory_content': ['test_notice_click.AppTests.test_every_notice_is_built_with_the_destination_its_settings_give', 'test_notice_click.DestinationTests.test_a_notice_with_an_open_button_is_about_that_button_s_page'],
    'notify.held_message': ['test_ladder_and_guards.NoticeTests.test_a_guards_hold_is_said_as_what_it_found'],
    'notify.near_limit_content': ['test_rtl_values_kept.NoticeTests.test_times_and_a_version_are_kept_in_a_right_to_left_notice'],
    'notify.needs_you_content': ['test_notice_click.DestinationTests.test_a_notice_with_an_open_button_is_about_that_button_s_page'],
    'notify.not_resumed_content': ['test_not_resumed_notice.BornStoppedEndToEndTests.test_the_child_of_a_handed_over_turn_is_announced_with_the_hand_over_words', 'test_not_resumed_notice.NotResumedWordsTests.test_a_child_of_a_conversation_the_person_took_over_says_so'],
    'notify.not_resumed_message': ['test_not_resumed_notice.NotResumedWordsTests.test_a_child_of_a_conversation_the_person_took_over_says_so'],
    'notify.power_content': ['test_power_action_tasks.NoticeWordsTests.test_the_countdown_and_not_met_notices_say_they_are_for_the_tasks'],
    'notify.power_grace_content': ['test_notify.PowerStopUriTests.test_the_countdowns_toast_carries_the_stop_and_the_dashboard'],
    'notify.resumed_content': ['test_open_codex_click.CardTests.test_a_resumed_card_has_no_button_and_its_face_opens_codex', 'test_open_codex_click.CardTests.test_its_words_are_the_notice_s_own'],
    'notify.scheduled_content': ['test_rtl_values_kept.NoticeTests.test_times_and_a_version_are_kept_in_a_right_to_left_notice'],
    'notify.slept_for': ['test_power.NoticeTests.test_how_long_it_slept_is_said_in_hours_and_minutes'],
    'notify.starting_content': ['test_open_codex_click.ElseTests.test_an_edition_that_does_not_ask_leaves_every_notice_as_it_was', 'test_open_codex_click.ElseTests.test_every_notice_about_a_conversation_goes_to_codex_and_none_gains_a_button'],
    'notify.stopped_content': ['test_open_codex_click.ElseTests.test_an_edition_that_does_not_ask_leaves_every_notice_as_it_was', 'test_open_codex_click.ElseTests.test_every_notice_about_a_conversation_goes_to_codex_and_none_gains_a_button'],
    'notify.update_offered_content': ['test_rtl_values_kept.NoticeTests.test_in_english_nothing_is_added', 'test_rtl_values_kept.NoticeTests.test_times_and_a_version_are_kept_in_a_right_to_left_notice'],
    'power.asleep': ['test_power.PolicyTests.test_a_sleep_is_what_the_wall_clock_moved_beyond_the_time_awake', 'test_power.WakingTests.test_a_sleep_the_engine_could_not_be_told_of_is_seen_again'],
    'power.awake_cap': ['test_own_values.ReaderTests.test_keeping_awake_for_a_time_of_its_own_or_without_a_limit'],
    'power.fell_due': ['test_power.PolicyTests.test_only_what_fell_due_inside_the_gap_counts'],
    'power.keep_awake': ['test_power.LoopTests.test_a_store_that_cannot_be_read_lets_go', 'test_power.LoopTests.test_at_the_defaults_the_store_is_not_read_again'],
    'power.listens': ['test_power.PolicyTests.test_at_the_defaults_nothing_is_asked_of_windows', 'test_power.PolicyTests.test_thresholds_and_caps_are_the_times_they_name'],
    'power.sleep_threshold': ['test_own_values.ReaderTests.test_a_ceiling_a_sleep_a_stall_memory_and_tokens_of_the_persons_own'],
    'power.waiting': ['test_power.PolicyTests.test_what_waits_for_a_pc_kept_awake', 'test_power.WakingTests.test_kept_awake_only_while_a_task_waits_and_let_go_when_none_does'],
    'power.waits_for_network': ['test_power.PolicyTests.test_at_the_defaults_nothing_is_asked_of_windows'],
    'power.wants_awake': ['test_power.LoopTests.test_a_store_that_cannot_be_read_lets_go', 'test_power.PolicyTests.test_on_mains_only_is_honoured'],
    'poweraction.blank': ['test_power_action_tasks.ArmTests.test_a_plug_that_answers_arms_a_once_carrying_nothing', 'test_power_action_tasks.ArmTests.test_a_standard_arming_is_written_as_before'],
    'poweraction.choice_problem': ['test_power_action_tasks.ArmTests.test_a_plug_that_answers_arms_a_once_carrying_nothing', 'test_power_action_tasks.ArmTests.test_a_standard_arming_is_written_as_before'],
    'poweraction.classify': ['test_power_action.ClassTests.test_a_child_born_stopped_is_classed_by_its_own_state_never_its_parent_s', 'test_power_action.ClassTests.test_every_stop_has_a_class_and_nothing_unfinished_has_one'],
    'poweraction.countdown_holds': ['test_power_action_tasks.WatcherTests.test_condition_seven_the_countdown_runs_out_and_acts_once'],
    'poweraction.decide': ['test_power_action_tasks.DecideTests.test_a_recovery_open_anywhere_waits_first', 'test_power_action_tasks.DecideTests.test_a_task_still_running_waits'],
    'poweraction.for_tasks': ['test_power_action_tasks.WatcherTests.test_a_stop_during_the_countdown_ends_that_batch_skipped', 'test_power_action_tasks.WatcherTests.test_a_tasks_arming_asks_the_plug_with_its_nonce_and_times_only'],
    'poweraction.is_member': ['test_power_action.BatchTests.test_members_are_the_carried_and_every_usage_limit_detected_since'],
    'poweraction.is_open': ['test_power_action.BatchTests.test_open_is_every_state_that_is_not_a_stop_and_one_this_does_not_know'],
    'poweraction.judge_activity': ['test_power_action_tasks.WatcherTests.test_a_stop_during_the_countdown_ends_that_batch_skipped', 'test_power_action_tasks.WatcherTests.test_a_tasks_arming_asks_the_plug_with_its_nonce_and_times_only'],
    'poweraction.judge_presence': ['test_power_action_tasks.WatcherTests.test_a_stop_during_the_countdown_ends_that_batch_skipped', 'test_power_action_tasks.WatcherTests.test_a_tasks_arming_asks_the_plug_with_its_nonce_and_times_only'],
    'poweraction.met': ['test_power_action.ClassTests.test_each_policy'],
    'poweraction.read_document': ['test_tray.PowerMenuTests.test_choosing_it_turns_it_off_as_the_icon', 'test_tray.PowerMenuTests.test_the_item_is_there_only_while_armed'],
    'poweraction.view': ['test_tray.PowerMenuTests.test_the_item_is_there_only_while_armed', 'test_tray.PowerMenuTests.test_the_item_speaks_the_language_stored'],
}

# Seat coreproxy-settings: its own DIFFERS and kills, in the file beside this one (merged here, so `--run` explains them).
_settings_ledger = _load("rustdiff_coreproxy_settings_ledger", HERE / "settings_ledger.py")
DIFFERS.update(_settings_ledger.DIFFERS)
SETTINGS_KILLS = _settings_ledger.KILLS
# Seat watchproxy: the watcher side - the catalogs, the control layer's other mixins (watch_ledger.py), merged the same way.
_watch_ledger = _load("rustdiff_coreproxy_watch_ledger", HERE / "watch_ledger.py")
DIFFERS.update(_watch_ledger.DIFFERS)
WATCH_KILLS = _watch_ledger.KILLS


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
    paths = ["src", os.path.join("src", "advanced", "src")] if edition == "advanced" else ["src"]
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


# A counted call of another area than the store's, by the name its fault switch answers to (car-harness
# coreproxy_<area>.rs): "coreproxy.<area>.<op> <method>" is "<area>.<op>.<method>"; an area's opening of another object
# is its `open`; what only makes or lets go of a handle has no fault.
FAULT_ALIASES = {"codex.elsewhere": "codex.open"}
NO_FAULT = {"codex.chains_open", "codex.drop"}
# The areas whose one op `call` carries the forwarded function's own name (`config.paths`, `poweraction.decide`): the switch
# is that name alone (coreproxy_settings.rs and coreproxy_platform.rs `faulted`).
NAMED_CALLS = {"coreproxy.settings.call", "coreproxy.platform.call", "coreproxy.control.call"}


def fault_name(call: str) -> str | None:
    """The name CAR_COREPROXY_FAULT takes for a counted call (`Pipe.request`'s count key), or None for what has no fault.
    The store's (coreproxy_store.rs `faulted`): a method, a guard (`submission_guard`, ...), `LegacyStore.<method>`,
    `downgrade_state` or `open`; another area's (coreproxy_<area>.rs): the function's own name where the area's `call`
    names it (NAMED_CALLS), else `<area>.<op>.<method>`, or `<area>.<op>`."""
    head, _, method = call.partition(" ")
    if head in ("coreproxy.store.call", "coreproxy.store.guard_enter") and method:
        return method
    if head == "coreproxy.store.legacy_call" and method:
        return "LegacyStore." + method
    if head.startswith("coreproxy.store."):
        return {"coreproxy.store.open": "open", "coreproxy.store.downgrade": "downgrade_state"}.get(head)
    if head in NAMED_CALLS:
        return method or None
    if not head.startswith("coreproxy."):
        return None
    head = head[len("coreproxy."):]
    if head in NO_FAULT:
        return None
    head = FAULT_ALIASES.get(head, head)
    return head + "." + method if method else head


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
