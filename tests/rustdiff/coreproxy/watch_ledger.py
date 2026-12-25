"""Seat watchproxy's record beside ledger.py (plans/v0627-rust/WATCHPROXY.md): the test ids that pass on the reference
lane and not on the Rust lane through this seat's forwards (DIFFERS, each with its reason: "limit" of the proxy or
"differ" in the Rust core), and the mutation kills (KILLS, each forwarded method with up to two test ids its fault
killed: `ledger.py --faults`, CAR_COREPROXY_FAULT=l10n.<function> for group 1, control.<method> for group 2, the control
mixins: each of their 33 forwarded methods killed). ledger.py merges DIFFERS into its own;
tests/test_core_ledger_watch.py holds both against the tree.

Not killed, and why: `l10n._windows_preferred` (this PC's languages: every test that reaches it patches it or sets the
override, so no test's outcome reads its answer) and `l10n.current` (composed in words.py as `resolve(_preference)`: no
case of its own; `resolve`'s kill is its).
"""
from __future__ import annotations

_OWN_CATALOGS = ("a test's own catalogs: it points l10n.DIRECTORY at files it wrote, which car-words (built with the "
                 "product's catalogs) never reads; words.py refuses the call (Refused) rather than read the test's files "
                 "in Python - a limit of the proxy, not a difference of car-words (diffs_leaves_words.py holds the "
                 "catalogs against the tag)")

# Group 2, the control mixins (control.py, coreproxy_control.rs).
_OWN_PLUG = ("a plug of the test's own: the reference tells it a conversation was switched off (actions.py "
             "`self.plug.conversation_off`), Python code car-control cannot ask; control.py refuses the call (PLUG_ASKED) "
             "- a limit of the proxy")
_OWN_SOURCE = ("a labels' source of the test's own (a class whose `identity` raises): car-control is handed only a "
               "LocalSource the codex area opened in this process (its session); control.py refuses any other")
_STORE_PATCHED = ("the test patches the Python Store's method (patch.object(Store, ...)) to answer a refusal detail; "
                  "car-control opens car-store itself in car-harness, where no Python patch reaches")
_FILE_PATCHED = ("the test stands in for a Python call the reference's method makes inside it (os.replace, Path.stat / "
                 "Path.read_text, the Mutex class, config.is_link, time.sleep); car-control's own file code (seen.rs, "
                 "power.rs) makes its own Windows calls, which no Python patch reaches")
_BORROWED = ("the test replaces the object's `_open` with its harness's own open Store (`layer._open = lambda: "
             "_Borrowed(store)`); car-control opens the store of the object's Paths itself (an empty home here)")
_RACE = ("the test makes the watcher's claim land inside the write by patching the Python `OnceWords._change` "
         "(control/oncewords.py); car-control's own once-words write (oncewords.rs) is not the patched method, so the "
         "race is never injected there - both editions")
_RESCAN = ("measured the same without any of this seat's rows (the codex area, seat cpcodex): the test lowers "
           "rollout.RESCAN_BYTES / MAX_ITEM_BYTES or makes Path.open raise, Python constants and calls car-codex's "
           "readers never see; recorded here because this seat's forwards bring test_rescan.py into the ledger")
_WIRE = ("one test id with a subtest per golden: bridge/home-suggestion.json's path is null on the Rust lane, measured "
         "the same without any of this seat's rows (the settings area); and through the l10n forward "
         "bridge/strings.json's msg.not_installed_hint is car-words' sentence, which leaves out 'no Python' for the "
         "Rust build on purpose (src/rust/crates/car-words/locales/*.json: the Rust core runs under no Python)")

DIFFERS: dict = {
    'test_l10n.LoaderTests.test_a_broken_translation_falls_back_to_english_instead_of_failing': ('limit', _OWN_CATALOGS),
    'test_l10n.LoaderTests.test_a_missing_key_is_english_and_a_present_one_is_translated': ('limit', _OWN_CATALOGS),
    'test_l10n.LoaderTests.test_an_unknown_locale_is_english': ('limit', _OWN_CATALOGS),
    'test_l10n.LoaderTests.test_formatting_never_raises_on_a_stray_brace': ('limit', _OWN_CATALOGS),
    'test_control.CancelTests.test_a_plug_that_raises_when_told_leaves_the_switch_as_the_person_set_it': ('limit', _OWN_PLUG),
    'test_control.CancelTests.test_the_plug_is_told_each_time_a_conversation_is_switched_off_and_never_when_one_is_switched_on': ('limit', _OWN_PLUG),
    'test_control.PendingTests.test_a_failing_identity_lookup_does_not_break_the_listing': ('limit', _OWN_SOURCE),
    'test_control_v3.RefusalCodeTests.test_a_detail_this_layer_has_never_heard_of_is_still_coded': ('limit', _STORE_PATCHED),
    'test_control_v3.RefusalCodeTests.test_a_record_that_went_between_the_read_and_the_write_says_so': ('limit', _STORE_PATCHED),
    'test_failure_seen.SeenFileTests.test_a_file_that_could_not_be_read_just_now_is_never_overwritten_by_the_baseline': ('limit', _FILE_PATCHED),
    'test_failure_seen.SeenFileTests.test_a_write_windows_refuses_is_a_miss_and_not_an_error': ('limit', _FILE_PATCHED),
    'test_failure_seen.SeenFileTests.test_both_writers_take_one_lock': ('limit', _FILE_PATCHED),
    'test_failure_seen.SeenFileTests.test_the_write_is_a_new_file_of_a_name_nobody_can_plant': ('limit', _FILE_PATCHED),
    'test_observe_and_admission.ReceiptTimelineTests.test_a_recovery_seen_in_its_conversation_says_when': ('limit', _BORROWED),
    'test_power_action_control.ArmTests.test_a_reader_holding_the_file_delays_a_stop_and_never_loses_it': ('limit', _FILE_PATCHED),
    'test_power_action_control.ArmTests.test_a_real_reader_on_windows_holds_the_write_only_while_it_reads': ('limit', _FILE_PATCHED),
    'test_power_action_control.ArmTests.test_without_the_lock_nothing_is_written': ('limit', _FILE_PATCHED),
    'test_power_action_control.FileTests.test_a_file_that_cannot_be_read_just_now_is_unreadable': ('limit', _FILE_PATCHED),
    'test_power_action_control.FileTests.test_a_link_in_place_of_the_file_is_never_read': ('limit', _FILE_PATCHED),
    'test_power_action_control.WatcherWriteTests.test_a_busy_lock_ends_nothing': ('limit', _FILE_PATCHED),
    'test_power_action_watcher.CountdownTests.test_a_write_that_fails_does_nothing': ('limit', _FILE_PATCHED),
    'test_rescan.StaleProjectionTests.test_a_line_too_long_is_passed_over_and_proves_nothing': ('limit', _RESCAN),
    'test_rescan.StaleProjectionTests.test_an_oversized_file_stays_unresolved': ('limit', _RESCAN),
    'test_rescan.StaleProjectionTests.test_an_unreadable_file_stays_unresolved': ('limit', _RESCAN),
    'test_wire_goldens.GoldenTests.test_each_answer_is_the_one_recorded': ('limit', _WIRE),
    'test_once_words_race.DashboardChecksUnderTheLockTests.test_a_claim_that_lands_before_the_write_refuses_the_words_instead_of_keeping_them_for_nothing': ('limit', _RACE),
}

KILLS: dict = {
    'l10n.available': ['test_l10n.ShippedCatalogTests.test_every_supported_language_ships_a_catalog'],
    'l10n.catalog': ['test_mcp_sidepanel.BesideButtonTests.test_an_answer_that_keeps_the_page_here_or_a_refusal_hides_it_for_good_and_says_so', 'test_mcp_sidepanel.BesideButtonTests.test_every_language_has_its_words'],
    'l10n.embedded': ['test_right_to_left.CardMirrorTests.test_its_last_line_keeps_the_exact_id_one_run', 'test_right_to_left.DirectionTests.test_a_value_is_embedded_in_a_right_to_left_sentence_and_left_alone_in_any_other'],
    'l10n.fill': ['test_l10n.LoaderTests.test_a_catalog_anywhere_is_read_and_filled_by_the_same_rules'],
    'l10n.first_strong': ['test_right_to_left.DirectionTests.test_a_value_is_embedded_in_a_right_to_left_sentence_and_left_alone_in_any_other', 'test_right_to_left.DirectionTests.test_a_value_s_direction_is_its_first_strong_character'],
    'l10n.from_system': ['test_continuation.SettingsResolutionTests.test_follow_uses_the_interface_language_and_a_choice_does_not'],
    'l10n.messages': ['test_locale.CatalogTests.test_the_languages_match_the_message_catalog', 'test_locale.ReachTests.test_one_language_reaches_all_four'],
    'l10n.normalize': ['test_l10n.NormalizationTests.test_a_language_this_product_does_not_have_is_none_not_english', 'test_l10n.NormalizationTests.test_real_tags_reach_their_catalog'],
    'l10n.offered_endonyms': ['test_l10n.ShippedCatalogTests.test_twenty_two_catalogs_all_offered'],
    'l10n.placeholders': ['test_edition_label.ShownTests.test_every_catalog_says_each_in_a_word_of_its_own'],
    'l10n.preferred_languages': ['test_locale.DecisionTests.test_a_shipped_language_is_answered_in_that_language', 'test_locale.DecisionTests.test_korean_when_korean_is_the_primary_preference'],
    'l10n.resolve': ['test_continuation.SettingsResolutionTests.test_follow_uses_the_interface_language_and_a_choice_does_not'],
    'l10n.right_to_left': ['test_right_to_left.CardMirrorTests.test_its_last_line_keeps_the_exact_id_one_run', 'test_right_to_left.DirectionTests.test_a_value_is_embedded_in_a_right_to_left_sentence_and_left_alone_in_any_other'],
    'l10n.text': ['test_continuation.NewLanguagesTests.test_the_standard_text_of_v0610s_nine_languages_is_byte_for_byte_v0610s', 'test_continuation.WatcherSendsTheConfiguredMessageTests.test_a_change_made_while_it_waits_applies_to_that_recovery'],
    'control.acknowledge_failure': ['test_failure_seen.BridgeTests.test_the_dashboard_in_front_acknowledges_through_the_bridge', 'test_failure_seen.SeenFileTests.test_a_number_too_big_for_a_float_is_no_time_and_never_breaks_the_status'],
    'control.cancel_all_pending': ['test_control_continuation.CancelAllTests.test_every_pending_recovery_is_cancelled_by_its_own_id', 'test_control_continuation.CancelAllTests.test_nothing_pending_is_not_an_error'],
    'control.cancel_interruption': ['test_mcp.RefusalTests.test_every_refusal_this_server_can_make_carries_a_code_from_the_set', 'test_mcp.RefusalTests.test_the_same_refusal_carries_the_same_code_every_time'],
    'control.cancel_thread': ['test_mcp.RefusalTests.test_every_refusal_this_server_can_make_carries_a_code_from_the_set'],
    'control.clear_history': ['test_control_v3.HistoryAndStatisticsTests.test_clear_history_hides_finished_records_and_keeps_them_counting'],
    'control.disarm_power_action': ['test_mcp.ToolBehaviourTests.test_the_power_action_is_turned_off_from_codex_and_never_on'],
    'control.failure_seen_at': ['test_failure_seen.SeenFileTests.test_a_changed_file_is_read_again_and_an_unchanged_one_is_not', 'test_failure_seen.SeenFileTests.test_a_file_that_cannot_be_believed_is_no_time'],
    'control.failure_unseen': ['test_failure_seen.SeenFileTests.test_a_number_too_big_for_a_float_is_no_time_and_never_breaks_the_status', 'test_failure_seen.SeenFileTests.test_an_acknowledgement_covers_a_failure_stamped_ahead_of_the_clock'],
    'control.history': ['test_control_v3.HistoryAndStatisticsTests.test_clear_history_hides_finished_records_and_keeps_them_counting'],
    'control.list_pending': ['test_retry_now_usage.AvailableTests.test_a_reading_that_says_available_lifts_the_reset_and_it_goes_on', 'test_retry_now_usage.AvailableTests.test_available_still_meets_every_gate'],
    'control.once_words': ['test_once_words.ControlTests.test_refused_as_a_custom_message_would_be_and_for_a_recovery_that_no_longer_waits', 'test_once_words.ControlTests.test_set_read_and_taken_away_for_one_waiting_recovery'],
    'control.postpone': ['test_postpone_and_tiers.ControlTests.test_postpone_by_a_preset_by_minutes_or_to_a_time', 'test_postpone_and_tiers.ControlTests.test_postponing_is_bound_to_the_exact_record'],
    'control.power_batch_end': ['test_power_action_watcher.EndsTests.test_a_once_whose_recoveries_ended_otherwise_ends_not_met_and_says_so', 'test_power_action_watcher.EndsTests.test_windows_unable_ends_the_batch_and_says_so'],
    'control.power_batch_finish': ['test_power_action_watcher.CountdownTests.test_a_ready_batch_counts_down_once_then_acts', 'test_power_action_watcher.CountdownTests.test_a_refusal_is_said_and_never_retried'],
    'control.power_refused': ['test_power_action_control.WatcherWriteTests.test_a_refusal_is_remembered_only_over_a_done'],
    'control.power_show': ['test_power_action_control.WatcherWriteTests.test_what_is_shown_is_written_only_when_it_changed_and_only_for_its_batch'],
    'control.power_view': ['test_mcp.ToolBehaviourTests.test_the_power_action_is_turned_off_from_codex_and_never_on'],
    'control.preview_continuation': ['test_control_continuation.PreviewTests.test_a_category_that_is_never_recovered_has_no_preview', 'test_control_continuation.PreviewTests.test_a_custom_message_is_previewed_verbatim_with_its_placeholders_filled'],
    'control.read_power_action': ['test_power_action_watcher.CountdownTests.test_a_ready_batch_counts_down_once_then_acts', 'test_power_action_watcher.CountdownTests.test_a_refusal_is_said_and_never_retried'],
    'control.release_hold': ['test_postpone_and_tiers.ControlTests.test_a_tier_from_a_row_holds_what_waits_and_a_release_lets_it_go', 'test_postpone_and_tiers.ControlTests.test_release_refuses_a_stale_finished_or_other_conversations_record'],
    'control.request_retry_now': ['test_retry_now_usage.AvailableTests.test_a_reading_that_says_available_lifts_the_reset_and_it_goes_on', 'test_retry_now_usage.AvailableTests.test_mcp_retry_now_asks_for_no_reading'],
    'control.reset_recovery_budget': ['test_mcp.RefusalTests.test_a_refusal_carries_its_code_beside_the_sentence', 'test_mcp.RefusalTests.test_a_refusal_carries_nothing_but_the_sentence_and_the_code'],
    'control.search_logs': ['test_diagnostics_tools.LogSearchTests.test_a_search_ignores_case_and_a_limit_keeps_the_newest', 'test_diagnostics_tools.LogSearchTests.test_a_search_is_short_text_with_no_control_character'],
    'control.set_enabled': ['test_control.StatusTests.test_enabled_must_be_a_boolean'],
    'control.set_interruption_recovery': ['test_control_continuation.InterruptionSwitchTests.test_a_click_for_another_conversation_changes_nothing', 'test_control_continuation.InterruptionSwitchTests.test_a_record_that_is_gone_or_finished_is_refused'],
    'control.set_once_words': ['test_once_words.ControlTests.test_a_cancelled_recovery_takes_none', 'test_once_words.ControlTests.test_refused_as_a_custom_message_would_be_and_for_a_recovery_that_no_longer_waits'],
    'control.set_thread_enabled': ['test_mcp.RefusalTests.test_every_refusal_this_server_can_make_carries_a_code_from_the_set'],
    'control.set_thread_tier': ['test_postpone_and_tiers.ControlTests.test_a_tier_from_a_row_holds_what_waits_and_a_release_lets_it_go', 'test_postpone_and_tiers.ControlTests.test_a_tier_is_one_of_the_list_and_a_row_must_still_be_its_record'],
    'control.statistics': ['test_control_v3.HistoryAndStatisticsTests.test_clear_history_hides_finished_records_and_keeps_them_counting'],
    'control.stop_power_countdown': ['test_power_action_watcher.StopTests.test_a_stop_before_any_countdown_ends_the_batch_too', 'test_power_action_watcher.StopTests.test_a_stop_in_the_same_look_as_the_countdowns_end_still_wins'],
    'control.timeline': ['test_control_v3.HistoryAndStatisticsTests.test_the_timeline_code_is_the_code_the_listing_shows', 'test_control_v3.HistoryAndStatisticsTests.test_the_timeline_is_content_free'],
    'control.unconfirmed_unseen': ['test_failure_outcomes.AmberTests.test_each_unconfirmed_ending_asks_for_attention_and_is_no_failure', 'test_failure_outcomes.AmberTests.test_one_seen_time_clears_both'],
    'control.unpostpone': ['test_dont_postpone.ControlTests.test_it_answers_with_the_time_left_and_the_later_check', 'test_dont_postpone.ControlTests.test_it_refuses_in_its_own_words'],
}
