# W3e • Scheduled work, examples and Chat

This is the unshipped advanced candidate in `src/advanced/rust/crates/car-adv-window/src`. The C# sources and installer are unchanged. No edition, dependency, archive, size limit, fixture digest, release or picture changes. The controls use W1, W2 and W3d. The design references were WINDOW-DESIGN sections 2, 3.11, 4, 6, 7 and 13, MAINTAINER-2026-12-23, OUR-CONTROLS, STEP-W1D, W2A-2, W2A-3, W2B, W2B-2, W2E and W3D. The C# pictures at 150% are the visual reference. I inspected the supplied Overview, Pending, History and representative feature cards in the eight looks. No Rust picture was produced. None of the rows below certifies pixel parity.

## Handoff by C# source

All paths on the left are in `src/advanced/gui`. WinForms form factories, timer objects, child disposal, event delegates, reflection and screenshot probes fall away in this candidate. The window owns the tree, lifetime, modal session, clock, focus and asynchronous calls. No new thread, clipboard provider, control library, watcher, local conversation store or send transport.

| File | Rust behavior | Open work |
| --- | --- | --- |
| AdvancedSchedule.cs | lists.rs, joined.rs, schedule.rs. Append rules then prompts. History orders completed messages and steers by finish and creation time. Separate row keys, explanation, tones, withdrawal and held states, edit, go on, cancel, save selection, confirmed mixed clear by generation and id. | W2b owns fixed button room, filter and row activation. Check selection and note lifetimes under live refills. |
| AdvancedWatch.cs | watch.rs. Read through the W3d tail and show watched since, answer, count, last, full, empty and unknown in the last card. | Check timing and appearance. This source is the watch log. Task selection is in PowerTasks. |
| AdvancedRuns.cs | runs.rs. Running cards, stop confirmation and status overlays in both lists. | Check spoken button context and more than 200 simultaneous stops. |
| AdvancedGoalTries.cs | runs.rs and status.rs. Unreadable line and known engine results in the diagnostics extension. | Shell must mount that extension. |
| AdvancedTimeline.cs | lib.rs. Only withdraw with channel_not_taken changes the detail cell. English fallback before the catalog. | Live timeline and RTL review. |
| AdvancedQueue.cs | work.rs, joined.rs and schedule.rs. Queue link, series wording, prompt problems and row actions. | See editor and shared refresh below. |
| AdvancedKeepGoing.cs | work.rs. Selected conversation and count, measured cap, active rows, stop, confirmed set. | Check long names and the 200 stop slots. |
| AdvancedResets.cs | resets.rs, lists.rs, joined.rs. Snapshot count changes, credits, nearest expiry, previous spend, rules and reasons, full families, ordinal restriction, warnings, message draft and count, explicit spend and add confirmation. | Native focus, title wrapping and the 200 slots per row command. |
| AdvancedPowerTasks.cs | power_tasks.rs. Armed state, end reasons, current tasks, switches, available actions, grace, shutdown warning, last result and disarm. | Settings supplies power options. The last of 200 offered rows is covered. Check late options and live power changes. No actual power operations tested. |
| AdvancedFind.cs | find.rs. W1 search above the list, status, duplicate names, chosen thread remembered in this window. | Unicode lowercase matching can differ from CurrentCultureIgnoreCase. Verify double click, keys and UIA. |
| AdvancedFollow.cs | follow.rs and find.rs. Delivered-only button, link uncertainty, last occurrence, times, limits, waiting reset, outcomes and end. | Host double click and live fit. |
| AdvancedEditor.cs | editor.rs and compose.rs. New and waiting edit, fixed destination on edit, after turn, local next hour, daily and weekly series, dependence, mode, steer warning, text count, evidence, refusal and preserved draft. Kept image ids, explicit last removal, file choice with signature, size and count checks. | W1 file picker takes one path, no file filter, paste or drop. No thumbnail decoding, SoftThumb well or pasted temp files. Picture labels identify slots. A child prompt or refusal remounts the saved draft. Live sizing, reading font, focus, wheel, IME and nested-modal parity remain. |
| AdvancedExamples.cs | scenes.rs and examples.rs. Fifty active before and after pairs with synthetic records, a preview, statement fields and translated names. The two held examples stay unavailable. Stacked below two 320 DIP panes. | Dialog widths, sample heights, scrolling, number grouping and visual comparison. The old reflection and pixel audit stays in C#. |
| AdvancedChat.cs | chat.rs and chat_page.rs. Armed link, single-use target, turns, counts, message status, notice target, draft, one outstanding read, two-second active polling, stale reply rejection, confirmed send, cancel, hero, recorded-only render. | Tab reservation and visibility, navigation on startup, ticks away from Chat and restore focus with the shell. No live conversation, remote call or recording used. |

## Shared changes and shell requests

* In car-window only `plug.rs` changed. The default page state, tab visibility and tab room methods are inert for standard. Page factories can borrow the edition state via an Rc scoped to one plug. The advanced list state holds the supplied scheduling and dashboard rows. Chat owns its reply and its editor. Its hero shares a catalog key. The render path starts empty and reads only the job's own answers.
* Shared car-adv-window files are `lib.rs` for registration and plug dispatch, `page.rs` for reads, replies and messages, `frame.rs` for placement, `options.rs` for dropdown and switch routing, `fleet.rs` for warm reads and counts, `status.rs` for diagnostics and `audit.rs` for fixture coverage. Feed status and the once-per-window refresh remain in W3d. The new modules own the rest.
* Register both pages for reopen. The host still needs to use tab_text, tab_visible and hold_tab, reserve width until the first good listing, hide Chat when off, honor --chat on startup, wrap the strip and suppress Save and Restore. Drain take_read, mount diagnostics_cards, observe hold_reopen and tick an ongoing page away from the mounted tab. Keep the status fact in Right now.
* W2b needs a button slot before bulk actions, stable measured widths and a History activation callback. History needs to forward Clear when only completed messages remain. By inspection, `history/model.rs` sets `any` from `actions::real`, which excludes `row_kind` records. `history.rs` requires `any` before it calls the extension. Thus the button can be enabled by the extension and still do nothing. Check delivery of the saved selection to the standard list model as well. Lists and feature cards share records but their read schedulers are page-local. Global refresh order across switches and competing reads is still a host integration check.
* W1 needs nested prompt support, multiselect, type filters, file drop, image paste and a decoded image well. Check actual pointer, drag, keyboard, access and scrolling behavior in all dialogs. No visible or hidden native windows were opened here.

## Bridge order

The table uses full command names. Arguments are field names in insertion order. The first applicable row is entered by the page or action described. The tests assert selected command transcripts against in-memory replies. This is a source comparison, not a captured live transcript.

| Trigger | Ordered requests |
| --- | --- |
| Feature page | advanced-words(locale) if missing → advanced-list() → conditional prompt load and once-only advanced-feed-refresh() → advanced-statement(capability, locale) → conditional advanced-rules() and advanced-samples() → advanced-watch-log(capability) unless action → feature tail |
| Feature tail | advanced-wordings(capability), advanced-remote-pair-state(), advanced-api(), advanced-accounts(), advanced-fleet(), advanced-power-tasks(), advanced-account(), advanced-analytics(), advanced-courier(), advanced-prompts(), advanced-keep-going() or advanced-resets() → advanced-prompts(). Only applicable entries run. Power tasks require armed or shadow. |
| Snapshot or lists | Changed messages, credit_rules, ready, prompts or steers_waiting → advanced-resets() → advanced-prompts(). An unread standing queue also asks advanced-prompts(). Cold Pending and History use words and list first. |
| Run | Confirmation → advanced-headless-stop(interruption_id) → refresh listing |
| Scheduled row | advanced-prompt-cancel or advanced-prompt-go-on(prompt, generation) → listing and prompts. advanced-reset-cancel or advanced-reset-go-on(rule, generation) → listing and resets → prompts. |
| Clear | Confirm the ids and counts → clear-history without an argument if any finished non-demo recoveries → advanced-prompts-clear-done(prompts, generation). On refusal read advanced-prompts(). Never include steers. |
| Follow and Find | advanced-prompt-follow(prompt) or advanced-conversations(). Selection is local. |
| Keep | Confirm → advanced-keep-going-set(thread_id, count, generation) or stop with advanced-keep-going-stop(thread_id, generation) → listing |
| Reset | Confirm → advanced-reset-add(kind, bucket, minutes, ordinal, repeat, ask_first, generation) or replace repeat and ask_first by thread_id and words → listing |
| Spend | Confirm → advanced-credit-now(rule, generation) or advanced-credit-now(bucket, minutes, generation) → listing |
| Power | Confirm → advanced-power-tasks-arm(threads, action, grace_minutes, failed, interrupted, generation) or power-disarm({}) → advanced-power-tasks() |
| Editor | advanced-prompt-add(thread_id, words, trigger, optional at, optional every and occurrences, while_running, depends, optional images, generation) or advanced-prompt-edit with prompt in place of thread_id. A steer uses advanced-steer(thread_id, words, generation). On success refresh the listing and prompts. |
| Chat | Refresh listing and advanced-chat-read(thread_id) for a selected thread. Repeat while active. Explicit press and confirmation → advanced-chat-send(thread_id, words, generation) → listing. Cancel → advanced-chat-cancel(thread_id, generation) → listing. Notice target → update(notice_click) → dashboard refresh. No examples request. |

## Checks and scope

* The guarded PowerShell runs used offline Cargo with two build jobs, the missing Codex executable and all six CAR_NO_REAL switches. Only one test command ran at a time. The Windows sandbox cannot run the Bash wrappers. These are direct command results.
* In `src/rust`, `cargo test --locked -j 2 -p car-window` passed 166 cases. The one ignored case is `hidden_main_installs_the_provider_and_names_caption_commands` and needs a native hidden window. The project keeps that case for a GUI run.
* In `src/advanced/rust`, `cargo test --locked -j 2 -p car-adv-window` passed all 53 cases. The two page passes keep the W3d sample of 15,136 Advanced layouts. The first rotates the skin for each of ten scale pairs per state and retains a baseline pass. The other runs all 1,980 catalog, design, appearance, display and text combinations with a rotating feature. Chat adds 1,320 layouts for six states at each scale pair and another 1,980 in the combination pass. States include an unread listing, off, no target, selected without a reply, waiting at the limit and a running turn with messages.
* Both workspaces passed `cargo clippy --workspace --locked -j 2 --all-targets -- -D warnings` and `cargo fmt --all -- --check`. The first check found a nested condition and a redundant String conversion. The first formatting check found two short methods in plug.rs. All were corrected.
* `python -X utf8 src/rust/tools/check_groundwork.py` accepted 21 standard and 5 advanced crates. The unittest modules test_rust_structure, test_rust_panic_boundaries, test_rust_deep_threads and test_repeat_coverage passed 86 cases. With the advanced paths and edition, test_advanced_rust_placement and test_advanced_stack passed 20.
* An in-memory source check compared direct literal uses of w and fill (139), c.word (15), and v.word or w.s and w.field (10) across the 16 new production modules with the corresponding 22 JSON catalogs. No missing entry in those sets. This excludes dynamic keys and strings passed indirectly.
* The expanded dialog audit covers 50 active examples, Find and Follow with a reply and without one, five new-message triggers and a waiting edit with two picture ids. It runs all 60 cases in 22 languages at each of 1, 1.25, 1.5, 1.75 and 2 times display size with both 100% and 150% text. The three designs and three appearances rotate by case and scale pair. Three extra reference catalogs bring the total to 13,380 checks. The audit exposed the distinction between list and dialog insets, an editor that could outgrow its host, and a rounded status label inset. The checks now cover viewport bounds, full scrolled content, title, controls and action row.
* The matrix samples combinations of replies, designs, appearances and languages. It does not cover their full cross product. The standard list integration test mounts Pending and History with a synthetic dashboard in English. Long lists, pointer and keyboard transitions, focus restoration, live timing and visual comparison remain for the shell and picture passes. The candidate leaves the C# tests and all their fixtures in place.

## Ledger

All 78 W3e row ids from v0630/test-ledger.json in order. The class column keeps the ledger classification. The last column records evidence or an open dependency. Mixed rows cover only this seat's part. Every existing test stays in place.

| Row | Class | Subject | Evidence and boundary |
| --- | --- | --- | --- |
| dialog_list_card-1 | BEHAVIOUR | List ground and inset | Find and Follow use the W1 ground and Card in find.rs. example_pairs_and_work_dialogs builds them. Shared helper, pixel fit and planted faults remain open. |
| dialog_list_card-2 | BEHAVIOUR | Shared History and dialog card | Find and Follow use the W1 ground and Card in find.rs. example_pairs_and_work_dialogs builds them. Shared helper, pixel fit and planted faults remain open. |
| dialog_list_card-3 | BEHAVIOUR | Find card | Find and Follow use the W1 ground and Card in find.rs. example_pairs_and_work_dialogs builds them. Shared helper, pixel fit and planted faults remain open. |
| dialog_list_card-4 | BEHAVIOUR | Single list host | Find and Follow use the W1 ground and Card in find.rs. example_pairs_and_work_dialogs builds them. Shared helper, pixel fit and planted faults remain open. |
| dialog_list_card-5 | BEHAVIOUR | Audit of every list | Find and Follow use the W1 ground and Card in find.rs. example_pairs_and_work_dialogs builds them. Shared helper, pixel fit and planted faults remain open. |
| dialog_list_card-6 | BEHAVIOUR | Dialog list inventory | Find and Follow use the W1 ground and Card in find.rs. example_pairs_and_work_dialogs builds them. Shared helper, pixel fit and planted faults remain open. |
| dialog_list_card-7 | BEHAVIOUR | List fit | Find and Follow use the W1 ground and Card in find.rs. example_pairs_and_work_dialogs builds them. Shared helper, pixel fit and planted faults remain open. |
| fields_off_card_owner-1 | BEHAVIOUR | Period owner | Period and log search belong to W2b and W2e. No change or source-test retirement here. |
| fields_off_card_owner-2 | BEHAVIOUR | Period background | Period and log search belong to W2b and W2e. No change or source-test retirement here. |
| fields_off_card_owner-3 | BEHAVIOUR | Log search owner | Period and log search belong to W2b and W2e. No change or source-test retirement here. |
| fields_off_card_owner-4 | BEHAVIOUR | Find search owner | Search and status are siblings of the list card in Sheet::ask. Viewport and dialog audit in example_pairs_and_work_dialogs. Live wrapping remains open. |
| fields_off_card_owner-5 | BEHAVIOUR | Search outside list | Search and status are siblings of the list card in Sheet::ask. Viewport and dialog audit in example_pairs_and_work_dialogs. Live wrapping remains open. |
| fields_off_card_owner-6 | BEHAVIOUR | Find status width | Search and status are siblings of the list card in Sheet::ask. Viewport and dialog audit in example_pairs_and_work_dialogs. Live wrapping remains open. |
| fields_off_card_owner-7 | SHAPE | Shared search owner | Search and status are siblings of the list card in Sheet::ask. Viewport and dialog audit in example_pairs_and_work_dialogs. Live wrapping remains open. |
| gui_chrome_sources-5 | BEHAVIOUR | Title height | W1 Dialog::arrange includes the title. Height parity is open. |
| gui_timeline_reason-1 | BEHAVIOUR | Standard withdrawal text | WindowPlug::timeline_line and cells_use_snapshot_priority_and_timeline_only_overrides_withdraw. Standard hook remains empty. timeline_fallback_and_row_overlays_in_every_catalog checks all 22 translations and the English fallback. |
| gui_timeline_reason-2 | BEHAVIOUR | One advanced detail cell | WindowPlug::timeline_line and cells_use_snapshot_priority_and_timeline_only_overrides_withdraw. Standard hook remains empty. timeline_fallback_and_row_overlays_in_every_catalog checks all 22 translations and the English fallback. |
| gui_timeline_reason-3 | BEHAVIOUR | Translated withdrawal | WindowPlug::timeline_line and cells_use_snapshot_priority_and_timeline_only_overrides_withdraw. Standard hook remains empty. timeline_fallback_and_row_overlays_in_every_catalog checks all 22 translations and the English fallback. |
| gui_timeline_reason-4 | BEHAVIOUR | Before first catalog | WindowPlug::timeline_line and cells_use_snapshot_priority_and_timeline_only_overrides_withdraw. Standard hook remains empty. timeline_fallback_and_row_overlays_in_every_catalog checks all 22 translations and the English fallback. |
| gui_timeline_reason-6 | BEHAVIOUR | Edition placement | WindowPlug::timeline_line and cells_use_snapshot_priority_and_timeline_only_overrides_withdraw. Standard hook remains empty. timeline_fallback_and_row_overlays_in_every_catalog checks all 22 translations and the English fallback. |
| gui_timeline_reason-7 | SHARED | English fallback | WindowPlug::timeline_line and cells_use_snapshot_priority_and_timeline_only_overrides_withdraw. Standard hook remains empty. timeline_fallback_and_row_overlays_in_every_catalog checks all 22 translations and the English fallback. |
| gui_v0623_motion-40 | BEHAVIOUR | Thumbnail well | Open. Editor picture wells require the thumbnail control. |
| gui_v0626_window_fixes-2 | BEHAVIOUR | End of wait | W1 or shell acceptance remains open. The source check stays. |
| gui_v0626_window_fixes-6 | BEHAVIOUR | Resize cursors | W1 or shell acceptance remains open. The source check stays. |
| gui_v0626_window_fixes-7 | BEHAVIOUR | Cursor restoration | W1 or shell acceptance remains open. The source check stays. |
| gui_v0626_window_fixes-8 | BEHAVIOUR | Minimised drafts | W1 or shell acceptance remains open. The source check stays. |
| gui_v0626_window_fixes-9 | BEHAVIOUR | Title reads | W1 or shell acceptance remains open. The source check stays. |
| gui_v0626_window_fixes-10 | BEHAVIOUR | Title inset | W1 or shell acceptance remains open. The source check stays. |
| gui_v0626_window_fixes-11 | BEHAVIOUR | Veil fade | W1 or shell acceptance remains open. The source check stays. |
| gui_v0626_window_fixes-12 | BEHAVIOUR | Corner dimming | W1 or shell acceptance remains open. The source check stays. |
| gui_v0626_window_fixes-13 | BEHAVIOUR | Pill lift | W1 or shell acceptance remains open. The source check stays. |
| gui_v0626_window_fixes-14 | BEHAVIOUR | Pill rounding | W1 or shell acceptance remains open. The source check stays. |
| gui_v0626_window_fixes-15 | BEHAVIOUR | Companion sink bounds | W1 or shell acceptance remains open. The source check stays. |
| gui_v0626_window_fixes-16 | BEHAVIOUR | Corner thread | W1 or shell acceptance remains open. The source check stays. |
| history_timeline-17 | BEHAVIOUR | Mixed clear count | mixed_clear_freezes_only_completed_ids_at_confirmation. failed_core_actions_report_before_the_next_read covers errors. With no standard recovery the W2b press guard still blocks dispatch. |
| installer_reopen_every_page-1 | BEHAVIOUR | Reopening pages | validated_targets_are_one_shot_and_never_reopened. Installed reopen and live tab strip remain open. |
| advanced_chat_light-1 | BEHAVIOUR | Chat hero | chat_limit_counts_hero_and_tab_use_only_the_listing_and_view. |
| advanced_chat_reads-1 | BEHAVIOUR | Reads during editing | chat_serialises_reads_keeps_draft_on_transport_loss_and_drops_stale_turns. Check actual caret, focus and input method with the shell. |
| advanced_chat_tab_room-1 | BEHAVIOUR | On with held room | hold_tab and tab_visible provide the decisions. Shell measurement still open. |
| advanced_chat_tab_room-2 | BEHAVIOUR | Off with held room | hold_tab and tab_visible provide the decisions. Shell measurement still open. |
| advanced_chat_tab_room-3 | BEHAVIOUR | Strip width | hold_tab and tab_visible provide the decisions. Shell measurement still open. |
| advanced_diagnostics_goal_tries-1 | BEHAVIOUR | Goal attempts | goal_lines_and_stop_request_use_the_run_id. Diagnostics mounting pending. |
| advanced_editor_opens-1 | BEHAVIOUR | Open editor | example_pairs_and_work_dialogs. Live opening and sizing pending. |
| advanced_examples-1 | SHARED | Available examples | scenes.rs and example_pairs_and_work_dialogs. Both held scripts remain excluded. Exact layout open. |
| advanced_page_chat-1 | BEHAVIOUR | Chat page | chat_waits_for_consent_and_rejects_an_old_consent, chat_cancel_and_notice_change_do_not_send_words, chat_job_only_uses_the_target_and_reply_in_the_job and chat_layout. Live polling off the page pending. |
| advanced_page_editor-1 | BEHAVIOUR | Editor actions | recurring_uses_local_hour_and_preserves_wait and edit_keeps_image_ids_and_removing_the_last_is_explicit. Modal transitions open. |
| advanced_page_examples-1 | BEHAVIOUR | Preview scenes | example_pairs_and_work_dialogs. All active scripts, no bridge effects. Height, glyph and scrolling comparison open. |
| advanced_page_examples_layout-1 | BEHAVIOUR | Preview layouts | example_pairs_and_work_dialogs. All active scripts, no bridge effects. Height, glyph and scrolling comparison open. |
| advanced_page_find-1 | BEHAVIOUR | Search and selection | find_disambiguates_names_and_follow_preserves_uncertainty and example_pairs_and_work_dialogs. Live input open. |
| advanced_page_follow-1 | BEHAVIOUR | Follow-up detail | find_disambiguates_names_and_follow_preserves_uncertainty and example_pairs_and_work_dialogs. Live input open. |
| advanced_page_images-1 | BEHAVIOUR | Image lifecycle | edit_keeps_image_ids_and_removing_the_last_is_explicit. Paste, drop and thumbnail work open. |
| advanced_page_layout_1-1 | BEHAVIOUR | Layout part 1 | each_card_and_unread_in_both_directions and every_language_design_light_scale_text. Retained controls only. Full Cartesian audit open. |
| advanced_page_layout_2-1 | BEHAVIOUR | Layout part 2 | each_card_and_unread_in_both_directions and every_language_design_light_scale_text. Retained controls only. Full Cartesian audit open. |
| advanced_page_layout_3-1 | BEHAVIOUR | Layout part 3 | each_card_and_unread_in_both_directions and every_language_design_light_scale_text. Retained controls only. Full Cartesian audit open. |
| advanced_page_layout_4-1 | BEHAVIOUR | Layout part 4 | each_card_and_unread_in_both_directions and every_language_design_light_scale_text. Retained controls only. Full Cartesian audit open. |
| advanced_page_layout_5-1 | BEHAVIOUR | Layout part 5 | each_card_and_unread_in_both_directions and every_language_design_light_scale_text. Retained controls only. Full Cartesian audit open. |
| advanced_page_logs76-1 | BEHAVIOUR | Log links | W3d log requests and W2e log tool. No live bridge. |
| advanced_page_no_footer-1 | BEHAVIOUR | Save bar visibility | Shell owns save and restore placement. Open. |
| advanced_page_no_footer-2 | BEHAVIOUR | Bottom inset | Shell owns save and restore placement. Open. |
| advanced_page_no_footer-3 | BEHAVIOUR | Page transitions | Shell owns save and restore placement. Open. |
| advanced_page_resets-1 | BEHAVIOUR | Resets and spend | reset_credit_refuses_a_weekly_ordinal_then_binds_the_generation and resets_read_also_reads_prompts_after_failure. Live actions open. |
| advanced_page_runs-1 | BEHAVIOUR | Running turns | goal_lines_and_stop_request_use_the_run_id and cells_use_snapshot_priority_and_timeline_only_overrides_withdraw. |
| advanced_page_scheduled-1 | BEHAVIOUR | Pending actions | mounted_standard_lists_keep_the_edition_keys_and_never_offer_thread_switches and mixed_clear_freezes_only_completed_ids_at_confirmation. Button width and selection parity open. |
| advanced_page_steer-1 | BEHAVIOUR | Steer consent | steer_only_on_new_and_armed_and_after_a_person_accepts and joined_keys_states_and_history_order. |
| advanced_page_watched-1 | BEHAVIOUR | Watch log | empty_unknown_and_full_watch_logs. The card follows choices, rules and samples. |
| advanced_rows-1 | BEHAVIOUR | Only run stop | runs.rs, goal_lines_and_stop_request_use_the_run_id and timeline_fallback_and_row_overlays_in_every_catalog. Source checks stay. |
| advanced_rows-3 | BEHAVIOUR | Kind suffix | runs.rs, goal_lines_and_stop_request_use_the_run_id and timeline_fallback_and_row_overlays_in_every_catalog. Source checks stay. |
| advanced_rows-4 | BEHAVIOUR | Model switch | runs.rs, goal_lines_and_stop_request_use_the_run_id and timeline_fallback_and_row_overlays_in_every_catalog. Source checks stay. |
| advanced_rows-5 | BEHAVIOUR | Empty continuation | runs.rs, goal_lines_and_stop_request_use_the_run_id and timeline_fallback_and_row_overlays_in_every_catalog. Source checks stay. |
| advanced_rows-6 | BEHAVIOUR | Compacting | runs.rs, goal_lines_and_stop_request_use_the_run_id and timeline_fallback_and_row_overlays_in_every_catalog. Source checks stay. |
| advanced_window_findings-1 | BEHAVIOUR | Windows findings | Open. No live Windows findings pass. |
| advanced_word_keys-1 | SHAPE | Source inventory | Literal catalog check below, timeline_fallback_and_row_overlays_in_every_catalog and editor.rs limits. Computed key inventory open. |
| advanced_word_keys-2 | SHARED | Edition keys | Literal catalog check below, timeline_fallback_and_row_overlays_in_every_catalog and editor.rs limits. Computed key inventory open. |
| advanced_word_keys-3 | SHARED | Core keys | Literal catalog check below, timeline_fallback_and_row_overlays_in_every_catalog and editor.rs limits. Computed key inventory open. |
| advanced_word_keys-4 | SHARED | Chat refusal | Literal catalog check below, timeline_fallback_and_row_overlays_in_every_catalog and editor.rs limits. Computed key inventory open. |
| advanced_word_keys-5 | SHARED | Image limits | Literal catalog check below, timeline_fallback_and_row_overlays_in_every_catalog and editor.rs limits. Computed key inventory open. |
| advanced_words_late-1 | BEHAVIOUR | Deferred catalog | Bar::build adopts the translated catalog and rebuilds the buttons. Warm-start and late-language host checks open. |
| repeat_advanced-1 | BEHAVIOUR | Repeat ownership | No repeating worker added. Repeat coverage is structural. The main session owns the repeated-window memory proof. |
