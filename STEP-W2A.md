# W2a, part four — the shared Dashboard host

The C# window remains the shipped one. No release, catalog, installer payload or edition list changed. The work below is in src/rust/crates.

## A and B. Who receives the next event

- car-window/src/app/floating.rs owns the W1 layered windows, one per drop or menu level. A field exposes the same car-ui Combo it already edits through Widget::combo. Pending exposes the open menu levels. The shell measures on the owner's scale and uses the work area of the screen containing the field or anchor. It maps the layer back through physical pixels into the owner's client space, including the opening translation. The old inline drawing is for an offscreen tree. A live layer has a transparent shadow, goes through Layer::closing while leaving, and is dropped with its owner.
- car-platform/src/ui/popup.rs observes move, resize, DPI, non-client presses and deactivation. It records dismissal for the event loop without editing the tree from a window procedure. Focus and capture loss also dismiss. A press outside a drop in the client is consumed. car-ui/src/scroll.rs and edit/route.rs use the Windows wheel lines (including page), double-click time and rectangle, and the table uses the keyboard delay. Pending uses the menu delay from W1. Settings editors get the actual owner or dialog number for the clipboard.
- Pending's contrast path detaches the native request, releases the scene and menu borrows, asks Windows, then checks the result against the opening record and the list's current menu target. No bridge command runs from a native callback. SoftChrome.cs leaves non-client caption commands to Windows. The W1 window keeps its existing native system menu there, including right-click and keyboard handling. There is no second custom caption menu.
- app/dialogs.rs opts into queued input in car-ui/src/dialog/session.rs. The open drop gets keys and pointer events first. Tab finishes its selection before normal focus traversal. The dialog shares the owner's Clock. Its own window takes and releases capture. Dialogs waiting for check-setting hold the same session. A refusal updates and reflows the hint in place, leaving the controls and typed value alive. The History period maintains its disabled accept on reversed dates. The JSON picker uses DashboardMaintenance.cs's single JSON filter, default json extension and OverwritePrompt=false. The export itself refuses replacement. This uses the Shell Common filter type only under car-platform's ui feature.
- Numeric and no-window coverage includes a_layer_on_a_negative_monitor_maps_back_to_the_scaled_owner, an_outside_press_only_dismisses_the_list_and_never_commits_it, popup_keyboard_opens_the_right_branch_and_issues_once, refusal_leaves_the_review_live_and_each_attempt_asks_once and reversed_dates_refuse_without_moving_the_footer. A live monitor crossing, caption menu, system picker and focus/capture during real modality still need the main session's GUI lock.

## C. One accessibility tree per owner

car-ui/src/list/providers.rs walks the real tree once and adds virtual list children, menu levels and wrapped drop choices. The owner supplies their identity and location. A popup does not publish a duplicate tree. The same Providers instance resolves requests and publishes changes for each scene or dialog. car-platform/src/ui/access.rs exposes Said::into_owned so a borrowed combo can be released before publication. app/scene.rs resolves a request into a node and optional Part. Message::Access and Page::perform route rows, headings, cells, switches, chips and choices. Page::dialog_access handles the dialog variants. The tests wrapped_drop_has_one_provider_per_choice_and_keeps_the_same_key and virtual_menu_entry_uses_the_opening_row_once exercise stable keys, selection, focus and exactly one command. Live UI Automation and narration remain unverified.

## D and E. Work, look and layout

- Data::diagnostics owns a single sequence of plugin-copy, state-access, host-app and compatibility. Effect::Supplements and F5 join that sequence while its last read is pending. The last answer advances diagnostic_generation, retiring the local refresh result even after a tab change. Book counts working pages once in Busy. The maintenance worker rings the existing mailbox and the page receives its completion when hidden. The ordinary Tick is also forwarded to working pages.
- Book records whether each pending command is update. A successful settings object goes straight to Follow, including home changes. The editors retain their separate baseline. The tests hidden_worker_holds_busy_and_ticks_until_its_completion and update_supplies_the_look_before_another_poll_without_replacing_the_editors cover both paths.
- Dashboard.ShowPage sets footer visibility with the Settings tab. WindowReopen.ShowSaveLook changes the primary weight with dirty state. The existing W1 button supplies its colour transition. The deferred note gets the remaining width and at most six lines per SettingsPage.NoteHeight. car-ui/src/tree/label.rs keeps its full polite announcement even when shortened visually. See a_six_line_note_is_announced_in_full. The viewport test was moved to tree/viewport.rs to keep tree.rs below 700 lines.
- statistics/rows.rs now mounts header::Card for Statistics, Diagnostics and Compatibility, including Classic's mark and the lift outside the scroller.

## F. What W4 still owns

HostApp.HandOver.OpenOnce maps to car-window/src/app/update.rs open_dashboard. It first offers the open message to a matching executable, then checks for a process with no answering window, and starts only if neither exists. The old program's --page argument belongs on that last branch. The tray seat can use the same peer sequence. Neither the tray binary nor its launch path changed here.

The window listens to its installation's manual-reset CloseForUpdate event through car-platform/src/sync.rs UpdateNotice. The loop checks it on each turn, up to the ordinary one-second tick when still. It never resets the installer's event. A dirty window answers with update-unsaved-<pid>.txt. A clean window writes reopen-after-update-<pid>.txt in config, using Follow's current page, section, focus, bounds, design, theme and generation, then closes. An ignored request must fall before the next rise. Own setup and a replacement in progress defer the request. When a finished page is still present, a different install holding the installer mutex can have it dismissed. The request then takes priority over the finished page's choice.

Ledger dashboard_not_opened_twice, update_after_own_finish and upgrade_handover are covered at the decision boundary by the four app::update tests. W4 must signal/reset the matching event, own the install lock, wait for replies, validate and consume the records, and start the new executable safely. Supply Installation::Finished while its finished page stands and implement Page::dismiss_finish, then return Idle and the user's Finish choice. The current maintenance worker reports Running and hands off on successful setup. There is no live finished installer page here. No real setup, external handover or launch was tested.

## G. Repeated frames

car-ui/tests/readers.py now sends the generators' 22 window frames through car-window/examples/dashboard_job with recorded envelopes. The scroll is on the real Diagnostics export button. Pending and the Arabic tab are real pages too. The six surface jobs, image comparator and independent planted faults still use window_jobs. Build both examples before running the integration test. The comparison still checks every byte. The dashboard example provides the buttons' action aliases. In car-ui/src/clock.rs and light.rs an explicit light clock wins while a transition runs.

The old failure was reproduced at byte 1183751. Replacing the affected word removed the difference. The real program also varied at (104,89) and an adjacent pixel with fixed geometry and time. In a 12-process control one frame differed at four pixels. Differences followed a glyph across several locations, with two distinct coverage levels at the same ink edge. Pinning a processor initially gave 32 identical frames but another complete run showed the same variation in Russian. That experiment was removed. The final car-platform/src/ui/mod.rs Drawing::for_job requests an isolated DirectWrite factory. car-ui/src/render_job/window.rs and the actual dashboard example use it, leaving the live Drawing::new unchanged. The isolated job gave identical first frames in 32 fresh processes. This is a measured result. The internal Windows rasterization mechanism and permanence of the fix are unproved.

### Offscreen comparison

The reference tool was run for all eight looks and 18 frames each, with the same isolated job factory on both sides. For the control, the shell and widget changes were reverse-applied from the worktree diff, the examples rebuilt, then the diff immediately reapplied and checked byte-for-byte. The isolated job entry and its extra names stayed in both builds. All jobs exited 0. All reported the existing missing timeline answer. Counts below are final minus initial numbers of pixels differing from the supplied C# still, computed by comparing the full RGBA tuples, with no threshold. A negative number is an improvement.

| Look | F8 | F9 | F15 |
| --- | ---: | ---: | ---: |
| ar-soft-light | -97,846 | -43,352 | -65,545 |
| en-soft-dark | -82,864 | -46,751 | -64,846 |
| en-soft-light, ja-soft-light, ko-soft-light, ru-soft-light (each) | -98,182 | -46,062 | -67,675 |
| ko-plain-dark | 0 | 0 | 0 |
| en-classic-light | -2 | -2 | 0 |

Out of 144 frames, 123 were pixel-identical, 20 improved against C#, and one changed with equal differing-pixel counts (Classic F15). None regressed. Only the Statistics and Diagnostics frames changed. Overall there are 1,248,884 fewer differing pixels. The 144 final PNGs were also identical to the last full run of the experimental pinned build.

For transparency, comparing directly to the original unisolated build includes the glyph variation. In that comparison en-classic-light F7, F10–14, F16 and F17 gained 4, 3, 2, 3, 2, 2, 2 and 3 differing pixels respectively. In ru-soft-light F0–6 gained two each and F7, F10–14 and F16–17 one each. For example, at (104,89) in Classic the blue channel went from 212 to 233 against the reference's 214. No reference was altered. These variations and the unchanged timeline note preclude claiming full pixel parity.

## Proof in this worktree

Direct PowerShell with offline Cargo, -j 2, serial tests and the supplied no-engine, power, launch, process, secret and network guards. No GUI, capture, C# run, real core or installation. Paths below are relative to src/rust for Cargo.

| Command or group | Result |
| --- | --- |
| cargo test --locked -p car-window, short split | 129 passed, one ignored hidden main window/provider, 17 separately filtered. |
| Individual --lib splits | Passed all_catalogs_both_scales, Overview and Statistics audits, Diagnostics and Compatibility audits, maintenance dialog audit, timeline layout, row questions, History and Pending layouts, reversed dates, empty and loading states, and the Settings preview fault. Some ran before the final system preference wiring. |
| Settings matrix | The dialogs audit passed 1,980 combinations. All 9,900 section layouts and 39,600 power layouts passed in their separate runs. |
| cargo test --locked -p car-ui --lib | 181 passed. Hidden sessions and pop-out window tests ignored for the GUI lock. |
| cargo test --locked -p car-platform --features ui --lib | 12 selected tests passed, covering access document and event IDs, popup, desktop, letters, peer and kept mutex. Live UI Automation was excluded. |
| cargo build --locked -p car-window --example dashboard_job -p car-ui --example window_jobs | Passed. Both programs are needed for the reader test. |
| cargo test --locked -p car-window --example dashboard_job and cargo test --locked -p car-ui --test render_jobs | 3 and 9 passed, including the unmodified exact byte comparison after the earlier failure. |
| cargo fmt --all -- --check, cargo clippy --locked -p car-window -p car-ui -p car-platform --features car-platform/ui --all-targets -- -D warnings | Passed. cargo tree --locked -p car-window has no car-control, car-store, car-codex, car-engine or car-watcher. |
| cargo check --locked --all-targets under src/advanced/rust | Passed. |
| python -X utf8 src/rust/tools/check_groundwork.py | Passed for 20 standard and 3 advanced crates. |
| python -X utf8 -m unittest test_rust_structure test_rust_panic_boundaries test_rust_deep_threads test_repeat_coverage | 87 passed. test_rust_size_budget does not exist in this tree. |
