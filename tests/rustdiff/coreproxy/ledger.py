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
    # seat coreproxy-store (run 2026-12-06, standard edition, Python 3.13.15)
    "test_store.CrashInjectionTests.test_T19_register_with_a_parent_is_all_or_nothing": ('limit', "replaces the store's `_connection` with a crashing one (tests/test_store.py:763): car-store's own connection, in car-harness, is not the object the test replaced, so nothing crashes"),
    "test_store.CrashInjectionTests.test_T19_reserve_is_all_or_nothing": ('limit', "replaces the store's `_connection` with a crashing one (tests/test_store.py:763): car-store's own connection, in car-harness, is not the object the test replaced, so nothing crashes"),
    "test_store.MigrationTests.test_T19_T37_a_crash_during_migration_leaves_the_old_schema_or_the_new": (
        "limit", "patches the reference's `store.sqlite3.connect` (tests/test_store.py:1649, 1662) to count and crash its "
                 "connections: car-store's are Rust's, so none is counted (IndexError on the empty list)"),
    "test_store.ResendClaimTests.test_it_claims_one_once_and_charges_neither_an_attempt_nor_a_link": ('limit', "the claim's ledger is the test's Paying plug, whose claim_ledger is its own (tests/test_store.py:1746): refused by the core proxy, as test_launch_pool's"),
    "test_store.ResendClaimTests.test_it_refuses_what_may_not_be_resent_and_writes_nothing": ('limit', "the claim's ledger is the test's Paying plug, whose claim_ledger is its own (tests/test_store.py:1746): refused by the core proxy, as test_launch_pool's"),
    "test_store.StoreTests.test_a_row_with_a_column_this_version_does_not_know_is_a_record_schema_error": (
        "differ", "a column added by another connection after car-store's opened (ALTER TABLE, tests/test_store.py:431): "
                  "the reference reads the row as `SELECT *` sees it now and raises RecordSchemaMismatch 'Invalid record "
                  "schema' (src/codex_auto_resume/store/session.py:142 `_row`, validate.py); car-store takes the column "
                  "names before the first step (rust/crates/car-store/src/value.rs:231-232 `rows`), from the statement "
                  "prepared on its stale schema, and returns the row without the new column - no raise"),
    "test_launch_pool.NoPoolTests.test_an_answer_core_does_not_take_starts_no_thread": ('limit', "the test's plug overrides claim_ledger (P11, tests/test_launch_pool.py:45) and car-store asks no ledger: the core proxy refuses the claim (store.py `_claim_keywords`) rather than decide it as deferring"),
    "test_launch_pool.PoolTests.test_a_pause_committed_after_the_claim_stops_the_launch_and_the_claim_is_given_back": ('limit', "the test's plug overrides claim_ledger (P11, tests/test_launch_pool.py:45) and car-store asks no ledger: the core proxy refuses the claim (store.py `_claim_keywords`) rather than decide it as deferring"),
    "test_launch_pool.PoolTests.test_a_worker_that_cannot_open_its_store_launched_nothing": ('limit', "the test's plug overrides claim_ledger (P11, tests/test_launch_pool.py:45) and car-store asks no ledger: the core proxy refuses the claim (store.py `_claim_keywords`) rather than decide it as deferring"),
    "test_launch_pool.PoolTests.test_a_worker_whose_send_raised_leaves_an_uncertain_submission": ('limit', "the test's plug overrides claim_ledger (P11, tests/test_launch_pool.py:45) and car-store asks no ledger: the core proxy refuses the claim (store.py `_claim_keywords`) rather than decide it as deferring"),
    "test_launch_pool.PoolTests.test_every_claim_is_the_tick_threads_and_none_waits_for_a_free_worker_inside_it": ('limit', "the test's plug overrides claim_ledger (P11, tests/test_launch_pool.py:45) and car-store asks no ledger: the core proxy refuses the claim (store.py `_claim_keywords`) rather than decide it as deferring"),
    "test_launch_pool.PoolTests.test_one_conversation_never_has_two_in_flight": ('limit', "the test's plug overrides claim_ledger (P11, tests/test_launch_pool.py:45) and car-store asks no ledger: the core proxy refuses the claim (store.py `_claim_keywords`) rather than decide it as deferring"),
    "test_launch_pool.PoolTests.test_the_tick_returns_only_after_every_receipt_is_settled": ('limit', "the test's plug overrides claim_ledger (P11, tests/test_launch_pool.py:45) and car-store asks no ledger: the core proxy refuses the claim (store.py `_claim_keywords`) rather than decide it as deferring"),
    "test_launch_pool.PoolTests.test_two_conversations_receipts_are_waited_for_at_once": ('limit', "the test's plug overrides claim_ledger (P11, tests/test_launch_pool.py:45) and car-store asks no ledger: the core proxy refuses the claim (store.py `_claim_keywords`) rather than decide it as deferring"),
    # seat cpcodex (run 2026-12-06, standard edition, Python 3.13.15)
    "test_source.LocalSourceTests.test_a_deleted_file_is_nothing_to_project_and_one_that_cannot_be_stated_is_unknown": (
        "limit", "patches the reference's `Path.stat` to raise PermissionError for the rollout (tests/test_source.py:764): "
                 "car-codex states the file with Rust's own std::fs, which the patch does not reach, so `activity` reads "
                 "it and answers history True, not the None of a file that cannot be stated"),
    "test_checkup.VerdictTests.test_it_asks_the_watchers_own_rule": (
        "limit", "patches the reference's `values.OWN_THREAD_SOURCES` to {'user'} (tests/test_checkup.py:82): car-codex's "
                 "eligibility reads its own `OWN_THREAD_SOURCES` (rust/crates/car-codex/src/values.rs:19), which the patch "
                 "does not reach, so the chatgpt_handoff conversation is still brought, not skipped as another kind"),
}


# The mutation kills (`--faults`, seat coreproxy-store, 2026-12-06, the 9 store files of CORE-LEDGER's first rows): each
# forwarded method whose fault (CAR_COREPROXY_FAULT) killed a test here, with up to two of the ids it killed. A forwarded
# method not here is not counted as held: NOT KILLED by the files that call it (schema_version, usage_checks_asked,
# usage_checks_shown: the 9 files never look at their answer), or called by none of them yet (the 19 other FORWARDED).
KILLS = {
    'all_records': ['test_diagnostics.DiagnosticsTests.test_aliases_are_consistent_inside_one_file', 'test_diagnostics.DiagnosticsTests.test_aliases_differ_between_files'],
    'cancel_interruption': ['test_control_v3.ChainCancelTests.test_cancel_reaches_every_record_of_the_task_and_no_other', 'test_control_v3.ChainCancelTests.test_cancelling_a_finished_task_says_so'],
    'cancel_thread': ['test_store.StoreTests.test_cancel_only_target_thread_and_keep_sent_for_reconciliation'],
    'claimed_on_thread': ['test_dont_postpone.EngineTests.test_a_pause_still_holds_it', 'test_dont_postpone.EngineTests.test_it_goes_at_the_windows_time_after_and_every_gate_still_runs'],
    'correlate': ['test_store.JournalTests.test_T39_invalid_client_id_and_turn_status_do_not_stop_a_correlation', 'test_store.TransitionTableTests.test_T12_a_recovery_turn_is_written_once'],
    'disabled_threads': ['test_control_v3.UpgradeWindowTests.test_only_what_reduces_automation_works_until_the_old_watcher_stops'],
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
    'records_in': ['test_dont_postpone.EngineTests.test_a_pause_still_holds_it', 'test_dont_postpone.EngineTests.test_it_goes_at_the_windows_time_after_and_every_gate_still_runs'],
    'register': ['test_postpone_and_tiers.StoreTests.test_a_hold_given_at_detection_is_kept_and_checked', 'test_postpone_and_tiers.TierEngineTests.test_ask_first_holds_it_says_so_and_only_a_release_lets_it_go'],
    'release_claim': ['test_control_v3.HistoryAndStatisticsTests.test_the_timeline_code_is_the_code_the_listing_shows'],
    'release_hold': ['test_postpone_and_tiers.ControlTests.test_a_held_task_has_no_time_and_no_header_says_it_is_checked', 'test_postpone_and_tiers.ControlTests.test_a_tier_from_a_row_holds_what_waits_and_a_release_lets_it_go'],
    'release_withdrawn': ['test_store.NeverBackToWaitingTests.test_neither_release_hands_a_resent_record_back_to_a_wait', 'test_store.ReleaseWithdrawnTests.test_T24_release_after_a_paused_withdrawal_returns_to_waiting'],
    'request_retry_now': ['test_control_v3.HistoryAndStatisticsTests.test_the_timeline_code_is_the_code_the_listing_shows', 'test_control_v3.RefusalCodeTests.test_each_retry_now_refusal_arrives_as_its_own_code'],
    'reserve': ['test_dont_postpone.StoreTests.test_a_claimed_record_is_not_a_waiting_one'],
    'reserve_detailed': ['test_store_guards.AllowedMovesTests.test_a_send_is_disproved_and_the_record_waits_again', 'test_store_guards.AllowedMovesTests.test_a_send_that_reached_the_queue_is_not_forgotten_even_from_submitting'],
    'restore_budget': ['test_store.CancelTests.test_T21_cancel_applies_to_every_row_of_the_chain', 'test_store.RestoreBudgetTests.test_T26_reset_clears_every_budget_counter_and_nothing_else'],
    'restore_budget_detailed': ['test_control_v3.RefusalCodeTests.test_a_record_that_ended_is_never_told_it_has_attempts_left', 'test_control_v3.RefusalCodeTests.test_each_restore_budget_refusal_arrives_as_its_own_code'],
    'set_enabled': ['test_store_guards.AllowedMovesTests.test_a_send_is_disproved_and_the_record_waits_again', 'test_store_guards.AllowedMovesTests.test_a_send_that_reached_the_queue_is_not_forgotten_even_from_submitting'],
    'set_thread_enabled': ['test_control_v3.ThreadSwitchTests.test_a_conversation_can_be_switched_back_on'],
    'set_thread_tier': ['test_postpone_and_tiers.ControlTests.test_a_tier_from_a_row_holds_what_waits_and_a_release_lets_it_go', 'test_postpone_and_tiers.ControlTests.test_a_tier_is_one_of_the_list_and_a_row_must_still_be_its_record'],
    'settings': ['test_dont_postpone.ControlTests.test_it_answers_with_the_time_left_and_the_later_check', 'test_dont_postpone.EngineTests.test_a_pause_still_holds_it'],
    'statistics': ['test_control_v3.HistoryAndStatisticsTests.test_clear_history_hides_finished_records_and_keeps_them_counting'],
    'status_counts': ['test_store.StoreTests.test_terminal_never_reactivated'],
    'thread_enabled': ['test_dont_postpone.EngineTests.test_a_pause_still_holds_it', 'test_dont_postpone.EngineTests.test_it_goes_at_the_windows_time_after_and_every_gate_still_runs'],
    'thread_tier': ['test_postpone_and_tiers.StoreTests.test_a_tier_that_asks_holds_what_waits_and_one_that_asks_less_lets_nothing_go', 'test_postpone_and_tiers.TierEngineTests.test_a_conversation_of_its_own_tier_opens_one_whatever_the_default'],
    'thread_tiers': ['test_postpone_and_tiers.ControlTests.test_a_tier_from_a_row_holds_what_waits_and_a_release_lets_it_go', 'test_postpone_and_tiers.StoreTests.test_a_tier_that_asks_holds_what_waits_and_one_that_asks_less_lets_nothing_go'],
    'unpostpone': ['test_dont_postpone.ControlTests.test_it_answers_with_the_time_left_and_the_later_check', 'test_dont_postpone.ControlTests.test_it_refuses_in_its_own_words'],
    'update': ['test_store_guards.AllowedMovesTests.test_a_cancellation_stays_asked_for', 'test_store_guards.AllowedMovesTests.test_a_record_that_was_never_submitted_moves_freely'],
    'watcher_status': ['test_still_usage.CaptureHeartbeatTests.test_the_holder_s_beats_keep_the_sample_reading'],
    # seat cpcodex (--faults 2026-12-06 over 18 of its 23 files, --methods its 80 switches: codex.py, classify.py, compat.py
    # FAULTS): 52 killed, every one these files call; the 28 others were called by none of them, so none is counted
    # held (named in rust/GROUNDWORK.md, seat cpcodex).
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
        base.update(CODEX_AR_CORE="rust", CODEX_AR_COREPROXY_COUNT=str(counts))
        if fault:
            base["CAR_COREPROXY_FAULT"] = fault
    environment = _lane_environment(base, scratch / ("profile-" + tag))
    command = [python or sys.executable, "-X", "utf8", str(ROOT / "scripts" / "test_parts.py"), "--worker", "tests",
               "--report", str(report), *files]
    if python is not None and python != sys.executable:
        refpython = _load("rustdiff_refpython_for_core", HERE.parent / "refpython.py")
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


def fault_name(call: str):
    """The fault switch's name for a counted call (`Pipe.request`'s count key), or None."""
    if call.startswith("coreproxy.store.call "):
        return call.split(" ", 1)[1]
    if call == "coreproxy.store.open":
        return "open"
    if not call.startswith("coreproxy.") or call.startswith("coreproxy.store."):
        return None
    head, _, method = call[len("coreproxy."):].partition(" ")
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
                named = fault_name(call)
                if named:
                    used.setdefault(named, set()).add(name)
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
