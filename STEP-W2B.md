# W2b · Pending, History and Timeline

This worktree changes the unshipped Rust Dashboard only. The shipped C# form, bridge, catalogs, picture jobs, manifests, budgets and both editions' packaging are unchanged. All paths below the Rust page boundary are relative to `src/rust/crates/car-window/src`.

## Source accounting

| Source in src/gui | In this seat | Shared, deferred or retired |
| --- | --- | --- |
| DashboardPages.cs, BuildPending and PendingSteps | `pending.rs` mounts a list card and explanation side by side, then the six buttons in Tab order, edition slot and note. The switch and heading hit areas belong to W1. | The C# iterator, staged WinForms handle creation and layout suspension disappear. Book builds the requested page under the shared host. |
| DashboardPages.cs, BuildHistory | `history.rs` puts four filters and Clear filters above the empty line and list, then Timeline, reset, thread on, clear, the edition slot and note. | The footer and page host stay with W2a. The edition owns its additional controls. |
| DashboardData.cs, rows and counts | `actions/table.rs` supplies localized cells and samples, the first read and failed read, selection, focus and top row identity, list input and current switch values. `pending.rs` updates countdowns on the existing tick. `actions.rs` tests reset, retry, hold, cancellation and switch eligibility. | W1 List owns scroll, chips, switches, drawing and hit testing. Data owns snapshot freshness, acknowledgment and single-flight reads. The manual ListView redraw and control caches go away. Demo rows provided by a caller remain inert. Creation of demo rows is outside these files. |
| DashboardData.cs, history | `history/model.rs` keeps recovery order until an explicit sort, merges edition rows, filters by conversation and home, kind, outcome and detected time. `history/fields.rs` uses W1 Combo and DropList. `history/period.rs` builds Last and Date range with W1 Group, Choice, Number, Combo and dialog answers. An invalid range reserves its localized line and disables Apply. | No bridge call for a filter, sort, period or clearing filters. The local day list spans 30 to 3660 previous days plus today and preserves an outlying chosen date. A relative period counts seconds. |
| DashboardActions.cs, Pending menu and buttons | `pending/menu.rs`, `actions.rs` and `actions/notes.rs` own menu order, eligibility, questions, captured record, single-use replies, feedback, reset notice and reread. `pending/explain.rs` supplies the 13 checks, time, hold reason, usage and one-time words. | W2a owns report dialogs, event dispatch, hold and restore, transport and failure handling. W2e owns editing message text and one-time words. Native high contrast context menus still need an owner in the shared dispatch path. |
| DashboardActions.cs, BuildTimeline and InTimeOrder | `timeline.rs` reads event and receipt lines, ignores unrecognized receipt kinds, translates the resulting state, preserves ties and puts an untimed item after its predecessor. The resizable W1 dialog opens focused on the list. It closes on the caption or Escape. | No new Close button. W1 supplies the caption and modal lifetime. Live maximize, resizing and modal traversal remain for the GUI lock. |
| Dashboard.cs, list, gate and card helpers | `actions/table.rs` and `pending/explain.rs` keep the flat rows, card grounds, heading widths, gate hairlines and independent scrolling. | W1 replaces the ListView, scroll host, per-cell drawing, native column fitting and custom switch feel. The Log's whole-time-column exception does not apply to these three lists. |
| DashboardTools.cs, TakeRowAsked and SaveOnceWords without a dialog | `pending.rs` retains a request while busy, validates both identifiers against the read, chooses that record and passes the complete row through Tool. `actions.rs` clears one-time words directly with explicit null. | Tool keys are `message` and `once_words` with a row object. This branch's tools page is a stub. W2e must consume these keys and cover its read, validation, save and post-save feedback. |
| WindowRender.cs | `pending/render.rs`, `pending/menu.rs` and `timeline.rs` implement selection, Retry now from Answers, gate scroll, hover, opening and closing menu, and the centered timeline and close face. The real W1 dialog is laid out for its device-pixel targets. | The shared example supplies forms and clocks. No window, screen capture or picture generation here. Compare movement, clip, edge, shadow and veil in the main picture job. |

## Commands in click order

`i` means interruption_id and `t` means thread_id. Arguments are JSON objects with those full keys. A dash means a null argument. Each accepted mutation below makes one call and requests AfterChange once, including a refused call. The shared Data layer schedules the dashboard reread or coalesces it with an outstanding read. A dismissed question sends nothing. The issuer retains the captured row across page changes and replies go back to it.

| Command | Arguments in write order | Before and after |
| --- | --- | --- |
| dashboard | — | Shared opening, stale read or refresh. No duplicate page read. Data owns failure-seen. |
| retry-now | i | Show the check, postponement or usage result, then reread. |
| cancel | i | Careful question, reread. The action looks up `action.cancel_recovery`, then the existing localized `action.cancel` while that catalog key is absent. Dismiss with Close when the labels coincide. |
| cancel-all, clear-history | — | Careful question, reread. Clear counts all recovery rows even under filters. |
| rescan | — | Ask, show four counts and usage progress from real readings, reread. |
| cancel-thread | t | Careful question for turning a conversation off, reread. |
| thread-enabled | t, enabled true | Ask before turning it on, reread. |
| interruption-recovery | i, t, enabled | Per-row switch. Ask only before enabling. Keep the existing knob until the new snapshot. |
| postpone, unpostpone | i, t, preset for postpone only | No question, reread. |
| release-hold | i, t | Ask, reread. |
| thread-tier | t, tier or null, i | Ask when the effective tier requires less confirmation, reread. |
| project-rule | i, t, always | Ask only for Always, reread. |
| once-words | i, t, text null | Remove immediately, reread. Opening an editor passes the row to Tools. |
| reset-budget | i | Ask, queue the restored notice on success including the thread-off paragraph when supplied, reread. |
| timeline | i | Open the journal on success. No reread. |

## Test ledger

Numbers refer to the row suffixes in `v0630/TEST-LEDGER.md`. The names below are unit tests under this crate unless otherwise stated. A row shared across surfaces covers only its list or dialog duties here. The released Python tests remain intact.

| Ledger rows | Rust coverage and remaining boundary |
| --- | --- |
| failure_seen 1, gui_busy_light 1 | `data::tests::busy_is_counted_and_acknowledgment_is_throttled`, `hero::tests::taskbar_uses_the_unseen_flags_and_never_the_busy_override`, `recorded_commands_have_the_recorded_arguments_and_one_reread`. Live tray and taskbar observation is separate. |
| gui_day_scene_follows 7, motion_time_flows 1, rtl_values_kept 1 | `tick_rewrites_only_the_countdown_until_a_new_read`, `calendar_and_sliding_cutoffs`, `pending_layout_and_destructive_default` and `timeline_layout_focus_columns_and_caption_only`. Live local clock changes and text shaping need owner review. |
| gui_hidden_pages_wait 1 and 4–7, gui_long_steps 1 | `data::tests::opening_orders_and_lazy_settings`, `page::tests::content_survives_reads_and_remount_and_a_question_answers_once`, `selection_focus_top_and_cancel_follow_identity_across_refresh_and_remount`. WinForms step counts and hidden handle scheduling retire with the C# form. |
| gui_once_words 8, advanced_account 1, gui_timeline_reason 5 | `held_gate_reason_once_words_and_menu_ignore_the_switch`, `merge_deliveries_and_keep_equal_and_missing_times_stable`, `edition_cells_join_before_filtering_and_own_their_clear`. The real advanced plug must supply its data. |
| gui_pending_before_read 1, gui_skeleton 1, gui_skeleton 2 and 4–5 | `loading_failure_and_empty_are_distinct_and_bad_ground_fails`, `unavailable_then_loaded_empty_never_offers_clear`. W1 owns shimmer and reduced motion. |
| gui_pending_double_click 1, gui_v0611_tools 10–11, gui_row_dialog 11 | `held_gate_reason_once_words_and_menu_ignore_the_switch`, `popup_keyboard_opens_the_right_branch_and_issues_once`, `external_request_checks_both_ids_waits_and_is_spent`, `branches_follow_the_record`. Tool editor internals belong to W2e. |
| gui_rescan 1–6, retry_now_note_review 1, usage_clicks_window 1, usage_left 1 | `pending_layout_and_destructive_default`, `questions_for_every_row_action_and_no_automatic_consent`, `rescan_and_usage_acknowledgements_are_scoped_and_expire`, `retry_hold_switch_and_usage_boundaries`, `recorded_commands_have_the_recorded_arguments_and_one_reread`. The watcher does the usage read. Localization and other surfaces retain their existing tests. |
| gui_v0614_hang 1, gui_v069_idle 1 | `repeated_snapshot_and_idle_tick_do_not_dirty_or_relay_out_either_page`, `tick_rewrites_only_the_countdown_until_a_new_read`. Live performance under load was not measured. |
| history_range 1–7, 9–10, 13–14 and 23–24 | `custom_requires_explicit_pick_and_restores_date_on_cancel`, `filter_and_clear_retained_choice_after_last_match_disappears`, `reversed_dates_refuse_without_moving_the_footer`. Native dropdown dispatch and IME still need the shell check below. |
| history_range 8, 11–12 and 15–22 | `calendar_and_sliding_cutoffs`, `history_layout_and_questions`, `reversed_dates_refuse_without_moving_the_footer`. Matrix includes Korean and Arabic. Catalog-copy checks stay with the catalogs. |
| history_sort_scroll 1, history_timeline 1–10 and 14–18 | `sorting_reveals_the_selection_and_a_refresh_keeps_the_order`, `stable_sort_and_join_preserve_bridge_ties`, `filter_and_clear_retained_choice_after_last_match_disappears`, `calendar_and_sliding_cutoffs`, `history_layout_and_questions`. The original catalog checks are unchanged. |
| history_timeline 11–13, advanced_rows 2 | `edition_cells_join_before_filtering_and_own_their_clear`, `stable_sort_and_join_preserve_bridge_ties`, `merge_deliveries_and_keep_equal_and_missing_times_stable`. The actual delivery and watch log implementations are outside this seat. |
| popup_row_menu_parity 1–4, reasons 1 | `branches_follow_the_record`, `row_variants_and_explicit_removal_match_the_bridge`, `recorded_commands_have_the_recorded_arguments_and_one_reread`. Shared popup and catalog parity still belong to the released tests. |
| timeline_order 1, dialog_list_card 2, gui_layout 37, gui_v0624_opening618 2, gui_v0626_optical 1 | `timeline_layout_focus_columns_and_caption_only`, `merge_deliveries_and_keep_equal_and_missing_times_stable`, both page layout tests and the planted ground and footer faults. |
| motion_fades 4, motion_time_flows 2, motion_window_scenes 1–2 and 4, screenshots 1 | `job_targets_the_rows_and_menu_and_uses_the_pinned_answer`, `render_reads_only_canned_answers_and_releases_the_overlay`. Geometry and state only. Pixel and animation comparisons await the main session. |
| gui_outcome_chart 6, memory_now 2 | These ledger bundles assign statistics color groups and current memory to W2b. They are outside the specified DashboardData list methods. The chart and Diagnostics belong to W2c and no replacement for those checks is claimed here. |

## Integration and review

* The page contract has no owner Window, monitor work area in screen pixels, system menu metrics or native popup dispatcher. For high contrast the W1 SoftMenu requires `Menu::native` and deliberately paints no client menu. Pending suppresses that path so no invisible command can be activated. Add a queued native-menu effect in page.rs and serve it in app.rs outside the receiver borrow, passing the owner, screen point, flow, menu items and captured row token. Return one command or dismissal. For normal menus and combos this seat uses W1 placement, input and drawing within the client. Separate layered windows, cross-monitor positioning, outside-client dismissal and the system delays, wheel lines and click settings need the host. Check native caption menus, Tab, Escape, keyboard cues and high contrast there.
* The shared Session handles Escape, Enter and Tab before page input. Let an open period dropdown take its applicable keys and outside press first, including a press over an answer button. Expose its clock and input capture to child controls. Check held spin, IME, blur, caret and clipboard behavior on a real dialog. The editor uses W1 Number in the C# 76 DIP slot. Dialog-only inputs currently use a local W1 clock with no glide. No modal pump or independent timer was added.
* The shell routes named-node access. Connect W1 `list::providers::Providers` in app/scene.rs and app/dialogs.rs and include the virtual target on `Message::Access` for row, cell, heading and menu actions. The current message carries only a control key and act. Expose the combo popup items as well. The audit checks names, order, layout and list heading rectangles. End-to-end screen reader operation is unproved.
* Confirm Tools keys with W2e and the new cancellation catalog key with the main session. Compare real plug timing, in particular a journal reply received while its page is unmounted. The available timeline hook runs during update of the owning page. The ListExt clear hook is consulted on update and an unhandled clear falls through on the next shared Tick.
* Compare Pending column weights at narrow widths, long chips, card padding, footer wrapping, Arabic alignment, scroll track, keyboard focus after remount, dialog size and main-frame clipping. The W1 font-based header and character measurements replace native ListView metrics. Check the pinned task, menu and dialog target rectangles, hover and press states, layered shadows, rounding and fade frames against C# under the GUI lock. No pixel equivalence or live acceptance is claimed.
* Repeat coverage remains in the existing `page: pending` and `page: history` entries and the DashboardData clock. The existing host loop drives the list held input, submenu dwell and countdowns. No new timer, worker, recurring command, thread or independent pump was introduced. No new manifest row was detected by test_repeat_coverage. Keep those page entries in the main merge.

## Proof

All commands run from this worktree through PowerShell under the sandbox guards, with offline Cargo and two build jobs. GUI and capture commands are excluded. The audit combines all catalog locales, three designs, light, dark and high contrast, 100, 125, 150, 175 and 200 percent display scales and both 100 and 150 percent text. It uses the host's combined scale. It covers populated, waiting, failed and empty lists, the Pending Codex-changed overlay, the period with and without a refusal, the confirmation variants, and Timeline with the ten extra long event and state pairs from the C# audit. Deliberate wrong-ground and moved-footer cases must fail their respective checks.

The 22 catalogs give 1,980 combinations per matrix. The final validation used the following commands. Rust commands start in `src/rust` except for the advanced check. Python commands start at the worktree root.

| Command | Observed |
| --- | --- |
| `cargo test --locked -j 2 -p car-window -- --test-threads=1` | 82 passed and one existing hidden-window test ignored, `app::tests::hidden_main_installs_the_provider_and_names_caption_commands`. No new ignore. |
| `cargo test --locked -j 2 -p car-window --example dashboard_job -- --test-threads=1` | Three passed. No images requested. |
| `cargo clippy --locked -j 2 -p car-window --all-targets -- -D warnings` | Passed. |
| `cargo fmt --all -- --check` | Passed. |
| `cargo check --locked -j 2 --all-targets` in `src/advanced/rust` | Passed. |
| `python -X utf8 src/rust/tools/check_groundwork.py` | Passed for 20 standard crates and three advanced crates. |
| `python -X utf8 -m unittest test_rust_structure test_rust_panic_boundaries test_rust_deep_threads test_repeat_coverage` | 87 passed. |
| `git diff --check` and a UTF-8, LF, whitespace and length check including new files | Clean. The largest Rust file is 625 lines. |

The initial matrix caught a clipped Spanish heading at 125 percent, a radio group split across two containers and an unnamed maximize caption. The heading allowance now rounds text and padding separately, the radio cards share a wrap container, and the timeline takes the shell's maximize name. The filter interaction tests also caught invalidating a combo while its model was mutably borrowed. The borrow ends before invalidation. The renderer test uses the dialog's actual height with the added caption strip.
