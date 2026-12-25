# W2d part 2 • Settings measurements

The first part's behaviour and bridge contract stand. This pass changes placement, field painting and the sizes of the two Settings-specific dialogs. The shipped window, shared shell and recorded answers are unchanged.

## Sources and implementation

| C# source | Rust change |
| --- | --- |
| SettingsApp.BuildColumns, FitSections, PageRoom and SoftPage | `settings/rows.rs` and `mod.rs` mount a full page. `car-ui/src/layout.rs`, `layout/columns.rs` and `tree.rs` give its rail and body independent viewports. The shell supplies the outer slot. Its PageRoom belongs inside the section scroller. The tab rail starts at Px(14) with Px(2) above the list. The body starts after another Px(244). FitSections reserves the gutter even with no overflow, recalculated on each layout. Only the children scroll. |
| Dashboard.NavButton.Face and TextBounds | `controls/tab.rs` uses the rounded section indent. Its text follows integer vertical centring. Horizontal tabs keep their original drawing. |
| SettingsPage.NewRow | `settings/rows.rs` keeps Px(6) above and below. The label centres within the editor height plus Px(2). The editor starts at the top of the reserved space. |
| SoftFields.SoftCheck and SoftCombo | `controls/toggle.rs`, `controls/words.rs` and `combo/draw.rs` leave the odd pixel below the block. Half-pixel origins used to round differently on successive rows. SoftTheme.SwitchLive already uses a floating-point ellipse. |
| SoftFields.SoftNumber.OnLayout and SettingsPage.GiveTextRoom | `controls/number.rs` centres the spin including its three device pixels, then positions the edit. EC_LEFTMARGIN stays on the physical left even in Arabic. The one-pixel vertical inset of the native edit is inferred from the digit bounds in F14. |
| SettingsHomes alias, SettingsOwn.OwnDialog, Dashboard.DialogBodyCard and SoftDialog.Gather | `settings/dialogs.rs` uses Px(420) or Px(440) plus Px(24). The card clears the old padding. Its foot replaces Px(16) below with Px(12) above. Alias starts at Px(170) plus Px(29) before gathering. Own measures the hint (including Value margins), editor and foot again on refusal. The weekday break, check margins, unit width and wrapping button row use the card's available width. W1 adds TitleRoom. |
| SettingsPower, WindowReopen and DashboardData | Power shares the corrected rows. No separate offset, new command, timer, thread or repeat source. The shell seat owns save-bar animation, outside lists, a refusal on the same live dialog and updated settings returned with an answer. |

## Numerical checks

* `settings/audit/geometry.rs` runs inside the existing section and dialog audits. Each section is checked at the top and after a jump to the end, then returned to the top. The checks include a fixed rail, an unobstructed footer, the reserved gutter even without a track, the last card's bottom clearance on overflow and the mirrored track. The custom dialog checks include the title strip, card, body and button edges. The opening and refused forms use the same checks.
* `the_reference_window_at_150_percent` uses the real layout and recorded data. At 1500 × 927 the five tab centres are y = 233, 296, 359, 422 and 485. The first 345 × 60 slot begins at (21,203). The body is (387,200) with size 1113 × 613. The first card starts at (411,209) and spans 1036 pixels. The track is [1478,1496) × [204,809) in LTR and starts at x = 4 in RTL. The continuation selector is (970,287), 450 × 52. Its label starts at y = 302. The scrolled last card ends at y = 787 exclusive.
* `interaction::short_window_scrolls_the_five_full_size_tabs_independently` checks a second viewport height. The existing planted clipped-preview fault still exercises the audit. W1 has separate numeric tests for the odd spare pixel and the spin in both reading directions.

## Recorded comparisons

Built the locked dashboard_job and window_jobs examples and ran against.py before and after over the same offscreen jobs. Entries count pixels with any RGB channel different from C#. F0–2 are Overview controls, with identical counts on both runs. F10–14 are General, Recovery, Continuation, Appearance and Advanced. F16 and F17 are the supplied 30-notch Recovery and General states. Recovery fits. There are no supplied C# end frames for the other three sections or Settings-specific dialogs. Those have numerical layout checks only. A missing home-suggestion answer in the reference job is not a live read.

| Look | F0, F1, F2 | F10 | F11 | F12 | F13 | F14 | F16 | F17 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ar-soft-light | 49183, 48910, 49205 | 129348 → 59541 | 71655 → 46374 | 125037 → 58286 | 130147 → 64212 | 121109 → 49471 | 71655 → 46374 | 123542 → 57278 |
| en-classic-light | 24683, 24570, 24683 | 87181 → 38835 | 33390 → 27575 | 84544 → 36268 | 94340 → 48109 | 73086 → 27292 | 33390 → 27575 | 63138 → 26832 |
| en-soft-dark | 36531, 35372, 36545 | 113483 → 52300 | 54193 → 38154 | 124419 → 63928 | 117536 → 59605 | 104326 → 40805 | 54193 → 38154 | 112639 → 41785 |
| en-soft-light | 54288, 53970, 54329 | 137481 → 65967 | 85035 → 53772 | 136161 → 66175 | 140994 → 73405 | 128497 → 54602 | 85035 → 53772 | 132297 → 63382 |
| ja-soft-light | 58254, 57921, 58304 | 140649 → 70575 | 88805 → 59009 | 138326 → 70196 | 150780 → 87854 | 129825 → 57608 | 88805 → 59009 | 137242 → 69656 |
| ko-plain-dark | 22155, 22188, 22155 | 83449 → 30437 | 30789 → 22494 | 78763 → 27495 | 87888 → 38975 | 74114 → 19555 | 30789 → 22494 | 60925 → 23786 |
| ko-soft-light | 50618, 50229, 50581 | 131130 → 61273 | 77426 → 47333 | 129203 → 61149 | 134786 → 68702 | 123235 → 51122 | 77426 → 47333 | 125941 → 59364 |
| ru-soft-light | 58032, 57723, 58095 | 149197 → 78855 | 101925 → 69044 | 140458 → 69520 | 151601 → 85734 | 131979 → 57501 | 101925 → 69044 | 139149 → 71145 |

All 56 Settings counts fell, from 5,804,381 to 2,936,090 in total. The numbers include differences anywhere in the window, including header, text antialiasing and the shade of a shadow.

* With Arabic reflected for sampling, the largest channel difference in either shadow strip (x = 369–410 and 1447–1477, y = 230–783) was one. Between the viewport and footer (x = 387–1498, y = 813–827) it was one. Above the first card (y = 200–208 in F10–14) it was three. In Korean Soft light F10, both have (238,241,246) at (400,320), (211,220,231) at (411,305) and (1446,320), and (228,232,239) at (1460,320). The bar at (1480,240) is (206,216,228) in both. Track edge coverage still differs, by up to 63 channel levels within the track across all looks.
* An ink check used mean RGB below 180 in light and above 105 in dark, y = 200–812. It grouped occupied rows up to two pixels apart and occupied columns up to 22 pixels apart in either image, keeping groups wider than five. It checked the rail (x = 24–381) and the contents (x = 430–1433, except F12 where the selected choice border joins the lines). Of 1,150 groups, 1,121 matched within one pixel on every edge. The other 29 occur in Japanese and Russian help text. This checks ink bounds, not the font's baseline directly.
* The remaining large differences inside the viewport occur in Japanese F10, F12, F13, F17 and Russian F10, F11, F13, F16, F17. In Russian F11, WrapLabel lets GDI divide a Cyrillic word across two lines. W1 Label uses DirectWrite word breaks. Japanese glyph advances also change which characters fit. The control and line positions match, but the words at the ends of those lines do not all match. Soft.BreaksItself has its own rules for Korean and RTL. No per-language offsets, replacement text or reference images are embedded. Review shared text layout separately for these line breaks.

## Proof in this worktree

PowerShell with the requested engine, power, launch, process, secret and network guards and Cargo offline. No visible window, capture, real bridge run, installation or git write.

| Check | Direct result |
| --- | --- |
| `cargo build --locked -j 2` for car-window's dashboard_job and car-ui's window_jobs | Passed. Both examples were used for the frame comparison. |
| `cargo test --locked -j 2 -p car-window settings::interaction` | 8 passed. Includes alias and weekday controls, preview fault, independent tab scroll, policy and keyboard editing. |
| Same with `the_reference_window` | Passed. Includes the 150% Korean dialog sizes. |
| `cargo fmt --all -- --check`, `git diff --check` | Passed. |
| `cargo clippy --locked -j 1 -p car-window -p car-ui --all-targets -- -D warnings` | Passed. |
| `cargo check --locked -j 1 --all-targets` in `src/advanced/rust` | Passed. |
| `python -X utf8 src/rust/tools/check_groundwork.py` | Passed, 20 standard and 3 advanced crates. |
| `cargo test --locked -j 2 -p car-window` | Observed passes include the full section geometry and layout matrix (22 catalogs × 3 designs × 3 colour modes × 5 DPI factors × 2 text sizes × 5 sections), 20 power states throughout the matrix, all Settings interaction and model tests, and the Overview matrix. The hidden main/provider test requires the GUI lock and was ignored. |

The 75-minute seat limit left the full car-window result unconfirmed. The timeline audit passed. The last pending case was `pages::settings::audit::dialogs_every_catalog_design_light_scale_and_text`. No failure appeared in the output received. The one-test-process rule kept the separate car-ui and dashboard_job tests and the Python modules (test_rust_structure, test_rust_panic_boundaries, test_rust_deep_threads and test_repeat_coverage) queued. Please include those and confirm the full dialog matrix in the main run.
