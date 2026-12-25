# W2a · Dashboard and Settings in Rust, part 2

Applies to `src/rust/crates/car-window`. This is unshipped. The C# window remains the release window. The first part's dispatch, peer, bridge and read tables stand. No new crate, installed file, release input or catalog key.

## One page for the four writers

Shared files are finished for the parallel pass. In `src/` these are `lib.rs`, `pages.rs`, `page.rs` and `page/`, `plug.rs`, `data.rs`, `display.rs`, `prompts.rs`, `app.rs` and `app/`, `header.rs`, `hero.rs`, `bridge.rs` and `bridge/`. The shared picture entry is `examples/dashboard_job/`. Work in the following slots, all already declared. Keep each existing `create() -> Box<dyn Page>`. The non-tab slots are library modules. Use `#[path = "..."]` for a sibling module beneath a page declared with `#[path]`.

| Seat | Own files under src/ | Entry |
| --- | --- | --- |
| W2b | pending.rs, history.rs, actions.rs, timeline.rs | pages::pending, pages::history, crate::actions, crate::timeline |
| W2c | statistics.rs, diagnostics.rs, compat.rs, maintenance.rs | pages::statistics, pages::diagnostics, crate::compat, crate::maintenance |
| W2d | settings/ | pages::settings |
| W2e | tools/, versions.rs, own_report.rs | crate::tools, crate::versions, crate::own_report. Tool messages instantiate tools without a tab. |

1. See `overview.rs` and `page/tests.rs`. `Book` retains each page object for the lifetime of this window. Keep the selected record's logical id, model, draft, editing position, validation and any private scroller state there. `Page::build` gets a **new** host under the tabs on a first visit, switch, resize, scale or structural change. Replace every stored NodeId then. The shell owns the tree, the page owns its descendants. `Page::update` runs at mount and on loop turns. Read `View.data` and change existing widgets only where the value changed. Keep draft values until the corresponding save or explicit reset. Changes of intrinsic size return `Change::Size`. `Effect::Rebuild` is available for a changed structure. No page timers, thread waits or message pumps.
2. Give stable, distinct names with `v.nodes.name`. `v.button` registers a Spoken W1 button, name and Tab stop. `v.enable` distinguishes Off from the busy hold. Remove hidden controls from `stops`. For custom controls register the stop, read `nodes.focused`, consume relevant events in `input` (true prevents normal dispatch), use `Capture` for a drag and handle `Message::Access`. Otherwise the shell routes input, tab changes, wheel, bar, focus and button presses. Set `nodes.scroll` to the page scroller. The book restores the target in DIPs and keyboard focus by key on remount. `Focus` requests a named stop. Save and Restore are `Press("save")` and `Press("restore")`. `dirty` holds a replacement and controls the save weight, `reopen_note` shows the settings reminder. Language and design changes use Follow and the released reopen protocol. Recreate a translated tree in the new process. Rebuild at the new DPI with the stored draft. Edition hooks are chosen at construction.
3. `receive` sees Shown, Tick, Input, Press, Access, Reply, Answered and Tool. Append effects and return. `Call(tag, call, work)` is asynchronous and keyed per issuing page. Only one outstanding call per tag. Replies go to that page even after a switch. Work::Action counts a global busy action, Card counts a working read and Read leaves the window usable. Supply a JSON string in Call.argument or the empty string for no argument. Use Mode::Once for the C# one-shot commands. `Show`, `Section`, `Period`, `Preview`, `Settings`, `Status`, `Refresh` and `AfterChange` use Data's read schedule. `Tool(key, value)` addresses W2e. `prompts::watcher` handles both Press("start") and Reply("start", ...). `display::Words` shares age, clocks, countdown, usage, watcher and record labels. `v.word` reads the adopted language. No new user strings.
4. Use `Wait` and `Fact` for first-read bars, W1 `Callout` and `Label` for in-page failures or notes and `v.tip` for unshortened hints. Keep the spoken content while waiting. Never report an empty result before a successful read. The state lives in Data even when a different page owns the visible tree. `WindowPlug::pages` adds PageSpec entries. Provide `nodes.extension` as the parent for `overview_cards` or `ListExt::parts`. Those are Pages too, with their own unique keys. W2b calls join, cells, open and clear at list operations.
5. `prompts::say` makes a notice or question. Or enqueue `Ask(tag, Ask::Dialog(factory))`. The factory takes the current setter, measure, room and skin and returns a W1 Dialog. Build controls under its body. `Page::dialog` receives the live Session with None on a loop turn or Some(event) on input. Session handles owner hold, minimisation, Escape, Tab, default answer and one ticket. `session.advance(session.ticket, fraction)` takes real progress. For a Windows file, folder, save or message prompt use `Ask::Windows(desktop::Native::File { title, save_as, folder })` or `Native::Message { title, text, question }`. A separate STA holds the native prompt. Wait for `Answered(tag, ResultOf::Dialog(outcome, checked) | Windows(picked) | Unavailable)`. Only an affirmative answer accepts. The host restores surviving focus after release. `Page::render` is the optional offscreen state hook, with frame, View, Answers and notes. Do not start a live process from it.

## Job for the main session

The example takes no arguments. It reads CODEX_AR_RENDER_PLAN and uses W0's window runner for forms, variants, pinned scale, moment and light clocks, frame edges and Rim::cut_still. It uses the same Layout, Book, W1 nodes, wire decoders and bridge Client over a canned transport. No HWND. Use a prepared motion_window job with recorded forms in `job.json` in a fresh absolute scratch directory named by `$job`. From `src/rust` build `cargo build --locked -j 2 -p car-window --example dashboard_job` first. These are the two PowerShell commands for the main session inside its GUI lock, with a clean pair of output folders. The C# compiler and renderer belong there. This seat ran neither picture command.

```powershell
python -X utf8 -c "import sys,json,pathlib as p; sys.path[:0]=['..','../../scripts/build']; import motion_window as m; d=p.Path(sys.argv[1]).resolve(); j=json.loads((d/'job.json').read_text(encoding='utf8')); [m.render(exe,dict(j,out=str(d/name)),d/name) for name,exe in [('cs',m.compile_window(d/'cs-bin')),('rust',p.Path('target/debug/examples/dashboard_job.exe').resolve())]]" $job
cargo run --locked -j 2 -p car-ui --example window_jobs -- compare "$job/cs" "$job/rust"
```

Names include `page.<tab>`, `overview.toggle`, `start`, `save`, `restore`, `header.light`, `header.headline`, `header.detail` and `version`. Hover, pressed, busy, clock, light, sweep, page, section and page scroll feed real controls. Page-specific list selection, retry, explanation, combo, editor and dialog content await their owners. Other tabs have empty bodies for now. Whole-frame equality is not claimed.

## Overview reads and ownership

| Trigger | In order | Result |
| --- | --- | --- |
| Launch on Overview | strings, describe, dashboard, settings after describe, status after settings | Single dashboard supplies all four cards. First load uses bars. No list or live compatibility read. |
| Snapshot age at least 2 s on entry, F5, or fifth one-second tick | dashboard | Reuse fresh snapshots. A refresh after a change while reading queues one follow-up and drops the stale result. |
| Pending or History lead | show page, dashboard only when absent or stale | PendingSteps builds Pending itself in DashboardPages.cs. Overview calls ShowPage. The list, timeline, explanation and row actions are W2b. |
| Pause with known enabled state | enabled {"enabled":false}, dashboard | Counted. Refusal reports the catalog error then refreshes. |
| Resume with known paused state | confirm.resume, if accepted enabled {"enabled":true}, dashboard | Dismissal sends nothing. |
| Unknown | status, only if enabled then pause as above | A stopped or unknown watcher is never evidence of permission to resume. |
| Start | start-watcher once, status | Checking until status, then exited or unconfirmed detail if applicable. Failed start also asks for status and reports the failure. |
| Sixth version press choosing count | statistics {} | Independent all-time question. Discard when a newer press supersedes it. |

DashboardPages.BuildOverview, Lead, PlaceStartButton, ShowWatcherAction, FitOverview, OverviewHeights, FitRecentNames, FillRecent and ClearRecent live in `overview/` plus W1 Pairs. The four recent slots stay mounted. DashboardData's counts, per-part failures, countdown, managed/observe-only recovery, stopped causes, age and usage go through `data.rs`, `display.rs` and `overview/model.rs`. DashboardActions' TogglePause, SetEnabled, Report, ActivityWord, HeaderLight, BusyLight, Headline, AttentionCause and HeroFacts are in `overview.rs`, `prompts.rs` and `hero.rs`. SettingsPage's start and SettingsApp's opening sweep and pill sequence use `prompts.rs` and `app/arrival.rs`. W2f gets the empty burst and paint slots in `day.rs`. No special-day or confetti art was made here.

## Stored strings

SettingsApp's 5 s deadline and one extra late-language handoff remain. A late English answer records the preference. A late non-English answer waits for the settings read and does not translate a mounted English page in place. No persistent cache added.

Measured locally in an isolated, removed scratch tree. Compared a fresh native stand-in answering `bridge serve` with the recorded 103,508-byte strings reply against WindowJson.cs Json and StringsCache.Key + Read with all 22 catalogs. Used synthetic preferences and Windows language, no real core. C# parsed the answer on both paths. First pair 83.23 and 12.97 ms. The next 25 had medians 25.19 and 12.36 ms and nearest-rank p95 33.74 and 17.94 ms respectively. The native stand-in was only 352,256 bytes, had no product initialization, and lacked a release manifest. This measures the start/parse tradeoff, not Rust window time to first paint. Keep the overlapping strings request for now. Measure real packaged startup and first paint before adding hashing, invalidation and writes for a roughly 13 ms warm median advantage here.

## Overview and hero ledger

Rows below are from TEST-LEDGER.md. Numbers following a module are its row suffixes, inclusive. A row bundling several surfaces means **only its Dashboard or Overview part** here. Other pages, the shipped window and their tests remain in place. The named tests are in car-window unless qualified. Short names in the table refer to these test functions under `pages::overview::tests`.

| Short name | Rust test |
| --- | --- |
| Layout | `overview_audit_every_catalog_design_light_dpi_and_text_size` |
| States | `states::watcher_changes_and_a_short_window_leave_right_now_in_place` |
| Write | `a_read_changes_the_same_nodes_and_the_lead_stays_in_its_corner` |
| Counts | `waiting_counts_recent_outcomes_and_week_are_independent` |
| Parts | `partial_reads_keep_dashboard_facts_even_after_an_independent_status` |
| Words | `usage_calendar_and_hints_keep_the_fraction_until_floor` |
| Managed | `managed_paused_and_stopped_are_not_the_same_state` |
| Toggle | `recorded_open_pause_confirm_resume_and_reread` |
| Unknown | `an_unknown_toggle_can_only_pause_and_navigation_reuses_the_snapshot` |
| Start | `watcher_once_holds_the_checking_light_until_status_then_explains` |
| Switch | `changing_the_tab_never_redirects_an_answer_or_repeats_an_action` |

| Ledger rows | Rust check and boundary |
| --- | --- |
| gui_layout 5–7, gui_versions 9, gui_diagnostics_watcher_button 3–5 and 8 | Start, Write, `bridge::tests::edition_never_falls_back_and_explicit_once_has_three_minutes`, `hero::tests::light_and_words_follow_the_same_answer`. Diagnostics' own control belongs to W2c. |
| gui_v0624_dashboard 10, gui_v0611_tools 8, gui_layout 39 | Managed, States, Write, Parts, Start. Overview shows the short stopped cause, and the action swaps in the existing corner. |
| gui_layout 22, 33–34, 38, 44–45, 48, 52, 55–56, 59–64, gui_v0626_optical 3 | Layout, States, Write, Counts, `app::tests::all_catalogs_both_scales` and `car_ui::layout::pairs::pairs_keep_their_content_and_stop_at_comfort`. Check the narrower column, device pixels, row needs, lead clearance, equal fact columns where possible, first-install and recent results. Widget order and spoken names are checked in the tree. UIA screen reader traversal is still a live check. |
| gui_layout 46, 49, 53–54, 57–58, gui_v0624_opening618 1–5 | Layout and States use W1 Checks and natural sizes. States injects paragraph-length engine text and requires the height and scroll to change. Exact WinForms audit fault injection and one-pixel canaries remain C# tests. Row 6 covers the README canvas elsewhere. |
| gui_v0624_dashboard 1–7, 9 and 12, gui_pill_room 1–10, gui_v0623_round_two 2 | Layout, States, `app::tests::pill_moves_below_caption_and_returns` and `all_catalogs_both_scales`. Covers row, caption, hero and footer geometry. The lift fade and a real later edition tab need picture review. |
| gui_layout 26, 28 and 71, gui_hidden_pages_wait 3–4 and 6–7, gui_pages_ready_ahead 7, gui_v0614_hang 1 | Unknown, Switch, Toggle, `data::tests::age_tick_f5_and_settings_file`, `opening_orders_and_lazy_settings` and `page::tests::content_survives_reads_and_remount_and_a_question_answers_once`. WinForms' construction of hidden controls and its layout holds fall away. Only the mounted page owns live nodes. `edition_cards_own_their_controls_question_and_late_reply` covers a plug with a drag, answer and read spanning a switch. |
| gui_pending_before_read 1, gui_decisions 1, gui_layout_codex_changed 1 | Counts, Parts, States, Write, `data::tests::independent_parts_and_a_whole_failure` and the light vectors below. An independent header read never supplies the Now facts. A partial failure preserves them through successive failures. A whole failure clears them. |
| gui_v0611_access 1, usage_left 1–3, usage_reading 1 | Words, Counts, Write. Fractional usage, age, awake and reset times, all words retained for the tip and accessible value. Other consumers retain their own tests. |
| gui_skeleton 1, 3–4, 10–12, 14–17, 20–21 | Write, Counts, `car_ui::skeleton::tests::short_wait_is_invisible_and_one_band_crosses_every_bar` and the job tests. Covers first read, width, labels and wait end. Jobs settle before the frame. Native timing and actual painted bars await comparison. |
| gui_busy_light 1, gui_v063 1 and 10, light_parity 1–3, gui_v065_taskbar 1–2 | Start, `hero::all_released_light_vectors_and_each_catalog_headline` (54 recorded states and 22 catalogs), `hero::priority::attention_precedes_pause_and_work_and_idle_precedes_attention`, `hero::tests::light_and_words_follow_the_same_answer` and `taskbar_uses_the_unseen_flags_and_never_the_busy_override`. Taskbar state only. No live taskbar or popup. |
| gui_v063 2–6 and 11, gui_v0610_designs 8–9 | W1 `car_ui::light` tests and the arrival tests below. No new glow drawing. |
| gui_v0624_light_sweep 1–7, gui_v0624_dashboard 8, 11, 13–16, 18 and 20 | `app::arrival::the_opening_detail_and_only_a_watching_light_arrive`, `opening_and_pill_drive_the_mounted_light_only_when_motion_is_allowed` and `the_sixth_press_holds_the_line_and_the_count_cannot_overwrite_a_newer_answer`, plus W1's light tests. Generation zero, inactive to watching, busy exclusion, reduced motion, 1,800 ms gap, delay and stale statistics. |
| gui_v0624_dashboard 17 and 19, gui_day_scene_follows 4–5 | W2f owns the drawing and input transparency. Only the `day.rs` slots are here. |
| motion_render_clock 1–7, motion_window_scenes 3, 5–7 and 13, pinned_stills 13 | `dashboard_job` example tests `the_actual_tree_takes_the_job_without_drawing_a_picture`, `a_paused_form_and_busy_frames_drive_the_real_button_and_light` and `once_uses_the_same_recording_without_a_process`. Real tab state, hover and press input, populated frames, paused and busy with 149 and 151 ms samples. Frame pixels, transitions, outer corners and committed still comparisons are the main session's. |
| gui_layout 40–42 and 65–68 | `app::replacement::tests::late_english_adopts_preference_and_other_words_wait_for_their_locale` and `a_late_non_english_answer_gets_one_extra_chance` cover late answers. Cache-specific checks stay with C# pending the decision above. |

## Additions to existing controls

* `car-ui/src/layout.rs` and `layout/pairs.rs` add Kind::Pairs for the two cards per row and their content floor and 24 DIP comfort limit. `tree.rs` adds Tree::needed for the audit and dirty for scheduling a repaint after a read or input.
* `car-ui/src/controls/button.rs` adds Button::set_weight so a newly dirty Save keeps its interaction state. `tree/label.rs` adds Label::arrival for the detail's eased rise and ink. `light.rs` adds Light::pin_sweep for WindowRender's explicit still moment.
* `car-platform/src/ui/desktop.rs` and `desktop/picker.rs` add the native message, file, folder and save requests. Only the platform owns Win32 and COM calls. No new crate or Cargo feature.

## What still needs a window

No screen, hidden HWND, installed core or rendered picture was used in this pass. The main session owns the GUI lock. Compare DirectWrite and WinForms text baselines, overhang, line breaking, full versus shortened pill, mirrored edges, card lift where scrolling starts, contrast, corner cuts and moving ink. Exact pixels and timing cannot be established from source. W1 tips here use the client area and a five-second lifetime. Check against SoftTip on a monitor edge. Check focus after a real owner resize, native STA prompts, veil, restore from minimised, keyboard and UIA with the GUI lock. The job clock uses the pinned calendar for stills and the live window uses local time. The example does not provide later pages' dialogs, list selection, menus, editors or art.

## Verification in this worktree

PowerShell, offline, two Cargo jobs, the no-real-engine, power, launch, processes, secrets and network guards, one test run at a time. From `src/rust` unless indicated.

| Command | Result |
| --- | --- |
| `cargo test --locked -j 2 -p car-window` | 55 passed. One ignored hidden main/provider test for the GUI lock. |
| `cargo build --locked -j 2 -p car-window --example dashboard_job` and `cargo test --locked -j 2 -p car-window --example dashboard_job` | Built, 3 passed. These tests stop at the stage. |
| `cargo test --locked -j 2 -p car-ui --lib -- layout:: light:: tree:: controls::button:: controls::touch:: skeleton:: audit::hero:: dialog::keys::` | 18 matched and passed. |
| `cargo test --locked -j 2 -p car-ui --test layout --test mirror --test catalogs` | 19 passed. Ignored measurement recorder unchanged. |
| `cargo test --locked -j 2 -p car-platform --features ui --lib -- ui::desktop:: ui::window::raw:: ui::peer:: ui::taskbar:: ui::screen::` | 14 passed. Two taskbar HWND tests ignored. |
| `cargo fmt --all -- --check` and `cargo clippy --locked -j 2 -p car-window -p car-platform -p car-ui --features car-platform/ui --all-targets -- -D warnings` | Passed. |
| `cargo tree --locked -p car-window --prefix none` | No control, store, codex, engine or watcher crate. |
| `cargo check --locked -j 2 --all-targets` from `src/advanced/rust` | Passed. |
| `python -X utf8 src/rust/tools/check_groundwork.py` and `python -X utf8 -m unittest test_rust_structure test_rust_panic_boundaries` from the worktree root | 19 standard and 3 advanced crates, 81 tests passed. Existing long-file pins on six unrelated files could be lowered. No size-budget module in this tree. `git grep -l car-ui -- tests scripts` found the structure test and a temporary directory prefix in rediff_ui_tests.py. |

Layout ran 22 catalogs × 3 designs × 3 appearances (light, dark, system high contrast palette) × 5 DPI factors (1 to 2 in quarter steps) × 2 text factors (100 and 150 percent). All 1,980 populated openings at 1,000 × 618 scaled by DPI and text passed. The separate States test applies 13 successive replies per catalog at each of the five DPIs in light Soft, then cycles the height through 420 and back, then checks that injected overflowing content really does scroll. It does not cross every status with every design. No catalog, release, packaging, golden or frozen test edit.
