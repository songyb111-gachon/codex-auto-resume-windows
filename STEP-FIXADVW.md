# Advanced window behaviour, v0.6.29

Compared the 28 numbered entries in rev-adv.md with this worktree (19b94323f). The old heading miscounted the real findings. There are 18. The W3D second pass already contains item 25.

## Enter at a newly opened question

The C# rules are DashboardActions.Dialog (lines 182–209), ConfirmCarefully (73), and AdvancedPage.AskAdvanced (2448–2451). A supplied dismissal is primary. A normal question with startOnDismiss keeps its primary affirmation but focuses dismissal. The wizard uses InstallerWindow.ShowPage (439–449). “Dismiss” below closes without accepting. No command is issued by that Enter.

| Question or form | C# first Enter | Rust before | Rust now |
| --- | --- | --- | --- |
| Turn on, Watch, required capabilities, changed statement, Keep it on, with or without the checkbox | Cancel | Accept | Cancel |
| Send again, Send now, Stop a run, Keep going | Cancel | Accept | Cancel |
| Add reset credit, add reset message, use a banked reset now | Cancel | Accept | Cancel |
| Power after tasks, including shut down | Cancel | Accept | Cancel |
| Restart Codex, sign out and sign in | Cancel | Accept | Cancel |
| Add, save, delete selected, delete all, switch saved accounts | Cancel | Accept | Cancel |
| Replace API token, forget delivery channel | Cancel | Accept | Cancel |
| Send Chat, clear completed messages alone or with recoveries | Cancel | Accept | Cancel |
| Standard cancel recovery, cancel all, turn thread off, clear history | Dismiss | Dismiss | Dismiss |
| Reset budget, rescan, turn thread on, release, always allow project, lower confirmation tier | Affirm | Affirm | Affirm |
| Resume recovery on Overview | Resume | Resume | Resume |
| Restore settings, turn on power action | Cancel | Cancel | Cancel |
| Stop watcher | Cancel | Cancel | Cancel |
| Repair, stable update | Affirm | Affirm | Affirm |
| Pre-release offer | Not now | Not now | Not now |
| Update notes in setup | Update | Update | Update |
| Version install, including edition switch and account removal | Not now | Not now | Not now |
| Installer welcome, options including edition consent, maintenance, removal including saved accounts, finish | Enabled forward button | Same | Same |
| History period, own value, home alias | Apply, use, save when enabled | Same | Same |
| Tools message and one-time message | Text area takes Enter | Same | Same |
| Logs search field | Search | Search via character | Search via character |
| Find conversation, compose | Use selection, save when enabled | Same default, intercepted child keys | Same default after child keys |

Notices, wait indicators, the version picker and the typed report review have no automatic affirmative answer. The Send now and Stop run questions themselves have no name in C# (AdvancedKeepOn 230 and AdvancedRuns 156). The accessible button names do. Keep going, reset message and account switch still name the displayed choice in their questions.

## Findings and regression checks

Test names below omit the common `regression_` prefix. Each red observation is from running the test against the old behaviour. All tests use fixture replies and in-memory controls.

| # | Change | Test and red observation |
| --- | --- | --- |
| 1 | Use the explicit-dismissal prompt and primary Cancel for both arm variants. | enter_dismisses_both_kinds_of_question got Accept three times for Enter. |
| 2 | Give a focused form button or writable multiline field its key before the default. | find_enter_is_not_send lost the Find key to the dialog. |
| 3 | Bind the waiting interruption ID when building the button and check it still exists. | send_only_for_the_displayed_recovery chose B after A and B traded places. The test also removes A. |
| 4 | Resolve Stop against the drawn running ID and reject ended or stopping turns. | stop_only_for_the_displayed_run chose B. reordered_tasks_profiles_and_rules_keep_identity also caught the first changed task. |
| 5 | Return a saved prompt selection to the owning Pending table through its normal row action. | saved_selection_updates_standard_actions still found Retry in the tab order after selecting prompt 2. |
| 6 | Clear both exceptional completion conditions after arming, on an armed read and when leaving the feature. | power_conditions_belong_to_one_arm retained both flags after arming. |
| 7 | Defer a ceiling write while a question is open and retire a cancelled arm independently of unrelated writes. | ceiling_does_not_swallow_cancel saw the timer start during the question. |
| 8 | Discard channel edits and pairing codes when the channel, listing, card or page goes away. Save already removes submitted boxes and retains only routing metadata. | hidden_channel_drops_its_credentials kept a password after off. Also exercises missing channel, failed read and page hide. |
| 9 | Include power tasks when a changed dashboard snapshot rebuilds status. | power_phase_rebuilds_on_snapshot missed grace. |
| 10 | Obtain the generation for each editor submission. | retry_uses_latest_generation sent 3 twice instead of 3 then 9. |
| 11 | Keep the draft and return to the editor when a submission cannot be made. | unread_listing_keeps_editor closed on a failed read. |
| 12 | Let an expanded combo consume Escape or Enter. | open_list_gets_escape_and_enter lost the key to the dialog. The test opens with F4, moves down, cancels and repeats to choose. |
| 13 | Keep an existing editor through the asynchronous Find step. | schedule_cannot_replace_an_editor_waiting_for_find opened a second editor. |
| 14 | Disambiguate a newly found conversation against the existing choices. | find_distinguishes_same_names returned Example without the ID prefix. |
| 15 | Observe changes to the advanced dashboard status independently of reset counts. | pending_reads_badge_changes_once did not read the listing for an on-only change. |
| 16 | Preserve the Chat view through an unreadable listing while disabling send. | chat_survives_an_unread_listing had no view after recovery. |
| 17 | Navigate away only if Chat is still current. | late_chat_off_leaves_pending_alone emitted Show from a hidden page. |
| 18 | Recreate a changed field specification with the draft and selection. | reset_limit_follows_the_card rejected character three after raising the limit from two to five. |
| 19 | Store edits on value changes only. | hover_is_not_a_fleet_draft sent old folder A instead of B. |
| 20 | Grow ordinal control names to the largest rendered list. Only generic prefixes and indices have static lifetime. IDs live in the current card. | unbounded_waiting_rows found no 205th control. It now checks the outgoing ID too. |
| 21 | Treat a deadline beyond its entire interval as a clock rollback, maintaining in-flight guards. | clock_rollback_does_not_park_a_job issued zero reads after moving back one hour. |
| 22 | Dispatch UI Automation row parts to the active List and text requests to live editors. | access_selects_the_requested_capability and access_writes_the_live_chat_draft left the old feature and text in place. |
| 23 | Give row buttons a target in the provider tree without changing captions. | repeated_buttons_say_which_target failed to find Example A in the button name. |
| 24 | Gate both Telegram commands on continue. | remote_help_obeys_continue_permission still showed lift_pause. |
| 25 | Already present in status.rs and frame.rs. No product change. | power_log_shortcut passed before any change to the query. It checks the button and the logs tool argument. |
| 26 | Start the sample list without a selection. | first_sample_is_a_real_choice started at Some(0). Down now fills the code. |
| 27 | Compare early readings with the current local day. | today_has_only_a_clock included today's date. Tomorrow retains its date. |
| 28 | Read Windows regional grouping and decimal symbols for counts and shares. | analytics_uses_windows_number_symbols got 1,234 and 1.5 in the decimal-comma case. Also checks Indian grouping and whole numbers. |

### Additional cases for rows, credentials and drafts

* `samples_use_the_code_offered_not_the_new_first_code` selected Other when the list inserted a new first item. `option_uses_drawn_value` wrote 5 after the person chose 3. Dropdowns now keep their offered values until the next build.
* `changed_courier_events_reject_instead_of_flipping_a_neighbour` and `copy_does_not_substitute_a_different_host` both got a request where they expected a refusal. The event name is checked against its bit and the selected host against the current addresses.
* `cannot_reopen_from_the_other_schedule_entry` got another compose question from Pending during the Advanced editor's Find read. Both entry points now check the same weak reference. Dropping the editor frees the other entry point.
* `hidden_channel_drops_its_credentials` also failed between successful disarm and the next listing. Disarm, including All off, retires the card immediately. These checks cover retained application state. They do not measure allocator contents after deallocation.
* The initial full run exposed an older copy test that changed a LAN card to a loopback-only card and requested the new address without rebuilding. The test now also requires refusal before the rebuild. After the rebuild it checks the same arguments, duplicate reply handling and private writer output as before.

### Reversal check

With the new tests left in place, I temporarily restored the previous decisions in the Rust sources and ran `cargo test --locked -j 2 -p car-adv-window --lib regression`. The generation and number-format checks used the old calculation with the new function signature. The two child-key tests used the old dispatch rule. Of the first 35 tests, 34 failed and only `power_log_shortcut` passed. After restoring the edits, the 87 non-audit library tests passed. The four longer layout audits had passed in the initial full run.

Three further row checks failed in a second run. `account_and_credit_confirm_the_row_that_was_visible` found B where the account shown was A when the old position lookup was restored. It also checks the mask in the question and two reset buckets of the same duration. `removed_rows_refuse_the_displayed_action` found a silent press when a read removed the whole power card. `joined_rows_refuse_a_missing_selection` found the prompt-moved notice for a missing reset rule. The latter now says the choice changed, matching the C# unknown-rule refusal. With the changes in place all 38 regression checks passed.

### Shared source changes by function

* `car-window/src/prompts.rs` — `say`, `careful`, `question` distinguish ordinary affirmations from a supplied dismissal.
* `car-window/src/page.rs` — `Page::hidden`, `Page::take_selection`, `Book::mount`, `Book::update_extension`, `Book::update` retire hidden inputs and apply an extension selection through the table owner.
* `car-ui/src/dialog/keys.rs` — `Dialog::own_button`, `Dialog::page_key`, `Dialog::key` route the key to the control first. `dialog/session.rs` — `Session::ask`, `Session::dispatch` also consume the translated Return character after a hosted button takes its key.
* `car-ui/src/list/providers.rs` — `ButtonContext` and `Providers::read` append the target to the button's accessible name.
* `car-platform/src/ui/popup.rs` — `number_symbols` reads the Windows number format alongside the existing locale helpers. `named_number_symbols_are_independent_of_the_desktop` checks two explicit locales.

### Verification

All runs were offline from this worktree, with two Cargo jobs, the dummy Codex path and all six CAR_NO_REAL guards. The tests used in-memory controls and recorded or synthetic replies. No live install, window, clipboard, account, power action, network request, capture or packaging step was used.

* Final `cargo test --locked -j 2 -p car-adv-window` passed all 94 tests, including all 38 regression checks and all four layout audits. Nothing was ignored or filtered.
* Standard Rust tests passed for 67 selected `car-window` tests covering actions, maintenance, settings, tools, versions, history, overview, diagnostics and page dispatch. The four page tests also passed again after reusing `Book::perform`. Seven `car-installer` contract tests and two `car-platform` popup tests passed.
* `car-ui` passed 245 tests across the library, catalogs, controls, layout, looks, mirror, paint and same_bytes. Five ignored checks cover hidden windows, exhaustive painting and recording pictures or measurements. Excluded the live provider integration target `access` and the picture job target `render_jobs`.
* The first Python run had four I15 failures for three files above 700 lines. Split `Features::changed` into `page/changes.rs` and the regression checks into `work_tests/behavior.rs` and `work_tests/controls.rs`. The standard page now dispatches the extension's selection through its existing method. No size pin changed.
* The rerun passed 86 tests in `test_rust_structure`, `test_rust_panic_boundaries`, `test_rust_deep_threads` and `test_repeat_coverage`, and eight in `test_advanced_rust_placement`. `check_groundwork.py` passed for both workspaces. Both passed `cargo fmt --all -- --check` and `cargo clippy --locked --workspace -j 2 --all-targets -- -D warnings`.
