# W2b part 2 • Pending, History and Timeline measurements

Scope is the Rust window and its shared controls, still unshipped. The first W2b handoff in the plan folder retains the per-command bridge table and the full behaviour ledger. This pass changes no commands, selection policy, dialogs' answers, shipped files or catalog entries.

## Where the numbers come from

All examples here use a 1500 × 927 client at scale 1.5. Coordinates start at zero. A width includes both end pixels when a range is written with an en dash.

| C# reference | Rust path under the crate's src | Measured contract |
| --- | --- | --- |
| SoftList.cs, Pinned and TextHeight. Dashboard.cs, HeadingWidth and CellWidth | car-ui/list/view.rs and car-window/actions/table.rs | Pinned measures the native text metric. The line occupies 25 px while Font.Height is 24 px. The native margin inferred from the frames is 6 px at 144 DPI. List::header_height uses the text line plus 4 scaled DIPs. The page supplies this height to Pending, History and Timeline. Row pitch stays 51 + 1 px. Text measurement uses Measuring::up before adding the separately rounded 14 DIP inset. |
| SoftTheme.cs, ChipSize and Chip. Dashboard.cs, DrawCell and GateList | car-ui/controls/chip.rs, controls/words.rs, list/view.rs and car-window/pending/explain.rs | The reference pill includes the line's side allowances despite NoPadding on the C# measurement call. A 156 px advance gains 5 + 7 px of overhang and 27 px of chip padding. The ink is centred without side allowances. Column sampling and painting now use the same Chip. An odd pixel of vertical space stays below the ink. |
| Dashboard.cs, DrawHeader and DrawCell | car-ui/tree/label.rs and list/view.rs | A cell uses the window label's wrap clearance and three-period truncation, with its own row ink. This keeps the complete Russian heading and category when the advance just fits. The original label and surface drawing paths retain their vertical alignment. |
| SettingsPage.cs, MakeCard. Dashboard.cs, Value and GateList. DashboardPages.cs, PendingSteps | car-window/pending.rs and pending/explain.rs | The title ends at 263. Its 10 DIP bottom margin and Value's two 3 DIP margins consume 15, 4 and 4 px. The check time starts at 282. The viewport starts at 311 even with no selection. Its rows use Font.Height plus 12 DIP. The track margin, width, gutter and note gap round separately. |
| DashboardData.cs, WithChoiceRoom and WidestHistoryPeriod | car-ui/combo/draw.rs and car-window/history/fields.rs | Each choice uses a single line without wrapping clearance. Round the 12 + 34 + 4 DIP allowance once. The range probe takes 209 + 12 + 75 = 296 px. The period editor uses the same rule. |
| DashboardData.cs, DrawSortArrow | car-ui/list/view.rs | The polygon's default GDI+ pixel offset puts integer points at pixel centres. At this scale its base is 10 px wide, its tip 5 px away. The Korean descending arrow starts at (1180.5, 313.5). |
| WindowRender.cs, RenderTask, RenderMenuPlace and RenderSelected. SoftMenu.cs, Fit and Inside | car-window/pending/menu.rs and pending/tests.rs | A still tries the physical right side of the row centre first in either language. The live menu keeps W1's direction preference. The first item starts 6 px in and 8 px down. F4 selects the second row, F5 clears it and F6 has no record for a journal. |
| DashboardActions.cs, BuildTimeline. Dashboard.cs, DialogListCard and ListCard. SoftChrome.cs, BuildTitle | car-window/timeline/tests.rs and actions/table.rs | The existing dialog already uses the 640 × 420 DIP client plus the title strip. The card keeps 16 DIP at the top and sides and 17 below. The list is another 8 DIP inside. Columns retain weights 140, 250 and 220. It inherits the same header and row drawing. |

## Coverage added to the W2b ledger

* `measured_cells_and_history_filters_follow_the_device_edges` covers history_range 8, 11–12, 15–22 and history_timeline 1–10, 14–18 with controlled advances. `the_sort_polygon_starts_at_pixel_centres_in_both_directions` checks each vertex in both sort directions.
* `measured_pending_rows_gates_and_menu_keep_their_device_positions` covers the geometry of gui_busy_light 1, popup_row_menu_parity 1–4, motion_window_scenes 1–2 and 4 and screenshots 1. It runs the selected, busy and unselected timeline sequence against empty canned answers. Both coordinate tests run in both reading directions.
* `timeline_layout_focus_columns_and_caption_only` now checks each layer of dialog_list_card 2, gui_layout 37 and gui_v0624_opening618 2 across the page matrix. `render_reads_only_canned_answers_and_releases_the_overlay` still opens the populated overlay separately.
* The existing audit matrices cover 22 locales, three designs, three appearances, five display scales and two text sizes. The planted ground and footer faults remain. The existing chip width assertions moved with the sizing code. No new recurring work, thread or repeat coverage entry.

## Offscreen comparison

Built the locked `dashboard_job` and `window_jobs` examples offline. From the worktree, ran `python -X utf8 D:/car-v0629-ref/against.py . src/rust/target/ref-try all 0,1,2,3,4,5,6,7` before and after. All eight Rust jobs exited zero both times. F6 returned the expected note about having no timeline answer for the selected record. No window was shown, captured or installed.

Counts include every pixel with any channel difference across the whole frame. F0–2 show final counts. They match the baseline except for Russian, where each was two pixels higher before. All 40 Pending and History counts decreased. Counts alone cannot identify a displaced box.

| Look | Overview F0 / F1 / F2 | Pending F3 | Selected F4 | Busy F5 | No selection F6 | History F7 |
| --- | --- | --- | --- | --- | --- | --- |
| ar-soft-light | 49183 / 48910 / 49205 | 104728 → 50870 | 104918 → 51067 | 54988 → 41926 | 55656 → 42594 | 83287 → 47264 |
| en-classic-light | 24683 / 24570 / 24683 | 84366 → 28339 | 84425 → 28325 | 33693 → 18265 | 33771 → 18343 | 67773 → 31724 |
| en-soft-dark | 36531 / 35372 / 36545 | 94246 → 39981 | 94282 → 39919 | 40035 → 25542 | 41062 → 26569 | 81006 → 45472 |
| en-soft-light | 54288 / 53970 / 54329 | 111692 → 54360 | 111777 → 54496 | 58377 → 42555 | 59039 → 43217 | 87404 → 50672 |
| ja-soft-light | 58254 / 57921 / 58304 | 112437 → 62548 | 112565 → 62605 | 59527 → 46222 | 60301 → 46996 | 96823 → 61455 |
| ko-plain-dark | 22155 / 22188 / 22155 | 75821 → 27797 | 75987 → 27945 | 29136 → 16263 | 29108 → 16235 | 65752 → 30854 |
| ko-soft-light | 50618 / 50229 / 50581 | 102563 → 52142 | 102756 → 52301 | 53621 → 40618 | 54260 → 41257 | 88471 → 53021 |
| ru-soft-light | 58032 / 57723 / 58095 | 115167 → 56639 | 115272 → 56681 | 60926 → 45700 | 61515 → 46289 | 91167 → 52799 |

There is no open row menu or populated Timeline reference among F3–7. The menu item geometry is pinned from SoftMenu and W1's supplied ToolStrip metrics. Native check and arrow allowances and live menu placement still need the main session's visual check. The title strip and resizable timeline list have source-based assertions. No claim of identical glyph rasterisation, curve antialiasing or shadows. High contrast native menu dispatch, drop list key routing and virtual accessibility children stay with the shell seat.

In Korean Soft light F3 both images have the list rules at y 251, 303 and 355, the first switch at (934,261) sized 60 × 33, the gate rules at 353 and then every 42 px and the track at (1425,315) sized 18 × 489. The thumb's central fill at x 1432 spans y 320–654 on both. The first state chip occupies x 256–450. The reference and Rust differ in coverage on the rounded end pixels. On F7 both have the header rule at 330 and the gap between date and Clear at x 1142–1155. A scan of the supplied looks found no change in rule positions between the C# and final Rust lists or between the gate rows. On Russian F5 and F6, GDI splits a word in the empty-selection explanation and DirectWrite moves that word to line two. The viewport and line count match. This line break remains for review.

## Proof in this worktree

PowerShell with the no-real-state guards, Cargo offline, two build jobs at most and one serial test run at a time. Rust commands ran under `src/rust` except the advanced check.

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check`, `cargo clippy --locked -j 1 -p car-window -p car-ui --all-targets -- -D warnings` | Passed. |
| `cargo check --locked -j 1 --all-targets` in `src/advanced/rust` | Passed. |
| `python -X utf8 src/rust/tools/check_groundwork.py` | Passed, 20 standard and three advanced crates. |
| `python -X utf8 -m unittest test_rust_structure test_rust_panic_boundaries test_rust_deep_threads test_repeat_coverage` | 87 passed. Repeat coverage reports zero uncovered. |
| `cargo test --locked -j 2 -p car-window --example dashboard_job` | Three passed. |
| `cargo test --locked -j 2 -p car-window -- --test-threads=1` | Interrupted after about 19 minutes during `questions_for_every_row_action_and_no_automatic_consent` to keep the 75 minute limit. No result for that matrix or the full crate. The two new measurement tests passed together. A separate run of the actions, Pending, History and timeline modules excluding seven matrix tests passed 22 tests including those two. |
| `cargo test --locked -j 2 -p car-ui -- --test-threads=1 --quiet` | 241 passed, five existing ignores, one failure in render_jobs. The remaining `--test same_bytes` passed separately. |
| `cargo test --locked -j 2 -p car-ui --test render_jobs the_generators_readers_take_what_a_rust_program_answers_twice_the_same -- --test-threads=1 --exact` | Failed again. The first difference in two renders was byte 1183751 of dark/00000.rgb on the full run and light/00000.rgb alone. The fixture uses window_jobs' own Overview. The cause is unconfirmed. No test or reference was relaxed. |
| `cargo test --locked -j 2 -p car-window --lib timeline_layout_focus_columns_and_caption_only` | Passed separately across the full matrix in 271 s. |
| Pending, History and period matrices | Stopped the separate five-test run during `reversed_dates_refuse_without_moving_the_footer` for the time limit. The main session still needs that test, `history_layout_and_questions`, `unavailable_then_loaded_empty_never_offers_clear`, `loading_failure_and_empty_are_distinct_and_bad_ground_fails`, `pending_layout_and_destructive_default` and the action question matrix. |

The car-ui ignores were hidden_sessions, pop_out_windows_are_separate_and_never_shown, write_the_pictures, every_state_is_one_picture_in_every_room and record. The car-window hidden main provider test was outside the completed checks. No live window test was requested. The render_jobs failure needs the main session's baseline check. The scratch comparison directory was removed. All 14 changed files were checked for UTF-8 without BOM, LF and length. `git diff --check` was clean.
