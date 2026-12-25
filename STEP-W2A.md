# W2a part 3 • Shell and Overview measurements

## Shared layout contract for W2b–W2e

* Use a bare `Style::of(Kind::Page)` on the page host for a full scrolling page. The shell supplies SettingsApp.PageRoom **inside** that viewport after mounting it. A host without that style still gets the inner rectangle for a custom arrangement. Avoid a second 16/17 margin. SoftPage's track lives by the outside edge in either reading direction. The scroll extent includes both vertical margins. A page that fits has no bar, no fade and no clip for shadows. On overflow the viewport clips, with FadeTop over the upper padding.
* Use `header::Card` for an elevated card. Its ground is opaque. `Widget::paint_lift` is the static underlay pass on each ground, through transparent containers, before any of the faces. `overhang` supplies the dirty margin and culling bounds. Paint the face, edge and Classic accent in the ordinary pass. No extra card round the flat Pending or History rows.
* Use `Measuring::up` for the integer pixel extent of a measured DIP size, including names used to align a value column. Use nearest-even on each design dimension scaled to pixels, before adding neighbours. `Kind::Pairs` accepts the whole gap in DIPs. It owns rounding the two halves. `Label` keeps the spoken name, clips ink to the client and fits the Windows three periods on a grapheme boundary for an elided line. Surface text keeps its own drawing rules.
* Use the W1 tab, button and pill. Do not compensate in a page for the button's fixed Windows allowance, mirror a slot twice or scale text twice. In the live shell the room DPI already includes the fitted text factor. In RTL the pill constrains the paragraph to the advance of its digits. Overview keeps a complete number with its percent sign in one directional embedding.

## Why the boxes moved

Numbers below are device pixels for a 1500 × 927 client at 144 DPI. The test `app::tests::dashboard_and_overview_follow_the_windows_device_measurements` uses controlled advances, the recorded dashboard and both directions. It checks the boxes before ink, independent of fonts installed on the test PC.

| Reference | What changed | Check |
| --- | --- | --- |
| SoftDepth.Ground.SeeThrough, Scrolling and Stamps, SoftLayout.SoftPage, SettingsApp.PageRoom | A fitting page used to crop the lift to the content. The renderer now stamps card lifts on their common ground before faces, so the next card cannot shade its neighbour's fill or border. | `a_page_clips_the_lift_only_while_it_overflows` crosses a 692 px viewport in both directions. The shorter 630 px window gives viewport 430, extent 638 and an 18 × 422 track at (1478,204) or (4,204). |
| Dashboard.NavButton.GetPreferredSize and WidthIn, SettingsApp.NavStart, NavEnd, NavTop | The tab takes the larger of both text styles, with the TextRenderer side allowances. The flat base button's additional width is 10 device pixels, previously 8. The value is inferred from the measured frames and line advances. The base implementation is in WinForms. | First Korean slot 36 + 12 + 54 + 10 = 112, then gap 3. Slots at 21, 136, 275, 390, 505, 620 with widths 112, 136, 112, 112, 112, 112. The 6 px ring is inside each slot. |
| Dashboard card margins and DashboardPages.OverviewHeights | Two separately rounded 7 DIP margins give 10 + 10, while rounding 14 once gave 21. The extra pixel formerly went into both gaps. | Columns at 24 and 759, both 715 wide. Rows at 209 and 560, both 331 high. |
| Flat button preferred size | Use the one-line advance instead of the wrapping width with 0.02 DIP clearance. The latter consumed an extra pixel on rounding. | Pause 162 + 12 + 48 + 10 = 232. Bounds (51,465,232,51), right exclusive 283. |
| SettingsApp.BuildHeader, W1 measured extents | A 31 px line returned as 31.000002 became 32. Use the layout pass's 0.0001 px tolerance in the shell too. | 31.000002 to 31, 31.1 to 32. Headline starts at (93,44), detail y 78. The 92 × 37 version pill starts at (1381,152). |

## Comparison with the supplied C# frames

From the worktree root, with Cargo offline and two jobs. Only the Rust offscreen examples ran. Reference data was read-only.

```powershell
cargo build --manifest-path src/rust/Cargo.toml --locked -j 2 -p car-window --example dashboard_job -p car-ui --example window_jobs
python -X utf8 D:/car-v0629-ref/against.py . src/rust/target/ref-try all
```

All eight jobs returned zero. Each look has 18 frames at 1500 × 927 and 150 percent DPI. Counts are pixels with any RGB difference, including one in one channel. F0, F1 and F2 are whole Overview, busy and hover. H is the range across the header, pill and tabs for all 18 frames (rows 0–199). F is the Settings footer sample (828–908 inclusive, frames 10–14, 16 and 17). Other seats' bodies and timeline are absent here. A body shadow reaching the tab strip from below is included in H. The other pages' full-frame differences cannot measure the shell.

| Look | F0 | F1 | F2 | H | F | Largest channel delta in F0–2 / H / F |
| --- | ---: | ---: | ---: | --- | ---: | --- |
| ar-soft-light | 49,183 | 48,910 | 49,205 | 14,248–37,841 | 2,476 | 107 / 107 / 46 |
| en-classic-light | 24,683 | 24,570 | 24,683 | 6,113–6,430 | 1,009 | 119 / 123 / 16 |
| en-soft-dark | 36,531 | 35,372 | 36,545 | 9,274–13,319 | 3,585 | 113 / 109 / 13 |
| en-soft-light | 54,288 | 53,970 | 54,329 | 15,709–39,218 | 2,494 | 115 / 115 / 12 |
| ja-soft-light | 58,254 | 57,921 | 58,304 | 15,099–38,859 | 2,623 | 42 / 42 / 23 |
| ko-plain-dark | 22,155 | 22,188 | 22,155 | 4,642–4,746 | 898 | 76 / 32 / 19 |
| ko-soft-light | 50,618 | 50,229 | 50,581 | 13,925–37,595 | 2,466 | 77 / 42 / 23 |
| ru-soft-light | 58,032 | 57,723 | 58,095 | 16,563–39,669 | 2,792 | 111 / 104 / 12 |

Korean Soft light F0 started at 201,707 differing pixels. The reference and Rust now both have RGB (237,241,246) at (12,300), (218,226,234) at (1476,300), (239,243,246) at (700,201) and (228,233,240) at (284,905). On the face at (737,300) both have (246,248,251). At (612,539) both have the edge (211,220,231).

### Residuals and limits

* A separate numerical check compared horizontal groups of ink within the two hero lines, tabs, version, Overview text rows and Settings actions. Mirrored the sampling rectangles in Arabic. For each row, grouped occupied columns of either image up to 22 px apart and took groups wider than five pixels. Used mean RGB below 180 for light and above 105 for dark. In 2,224 groups (278 per look), 2,082 matched on all four edges and 142 differed by at most one pixel. No width differed by more than one. All 278 matched in Korean Soft light, including Pause ink at x 87–243 and y 483–499. These are ink bounds, a proxy for vertical alignment, not a direct reading of GDI baseline metrics. The measurement includes repeated headers. Results depend on threshold. For example, the antialiased top of the Korean recent names at y 667 measures 148 vs 131 in light, so a cutoff of 145 would miss five rows on the C# side.
* Raw pixels remain different. Text edges dominate the larger deltas. In F0, the largest per-channel differences in the caption glyph area were 32–42 across looks, the light 19–29 and the version area 9–34. The caption uses the same DIP strokes and nearest-even origins in SoftChrome.CaptionButton.Glyph and car-platform's frame/buttons.rs. GDI+ and Direct2D rasterize the curves and caps differently. No per-look offsets or replacement bitmaps.
* The four outside samples above match exactly. Across the full top 18 rows, the side strips at x 0–23 and 1475–1499 over y 240–499 and the bottom 34 rows, F0 differs by at most one channel level in all looks. Between the columns (739–758, y 235–513) and rows (x 60–699, y 540–559), the maximum is two. Flat looks match in those strips. Overlapping blurred masks and their compositing still differ, e.g. Korean Soft light (748,320) is (232,236,242) vs (232,237,242). In F0 outside the text, button, tab and caption rectangles, all differences above 15 are on the status light. These observations support matching geometry with remaining edge coverage and compositing differences. They do not establish byte equality, or pixel parity at text size 150 percent. That text size has layout proof only.

## Shared file changes

All paths below are under `src/rust/crates`.

* `car-ui/src/controls/{mod,button,tab,pill}.rs` owns the Windows size allowance, single-line advance and RTL version paragraph. `layout.rs` and `layout/pairs.rs` own the measured ceiling, padded page and pair gap.
* `car-ui/src/tree.rs`, `paint/mod.rs` and `chrome.rs` separate the ground pass from the face. The Spoken adapter forwards lifts too. The dark inset light remains between fill and edge. `tree/label.rs` owns clipping and the ellipsis. No car-platform change.
* `car-window/src/header.rs` uses both light and dark brand shadow reaches plus one pixel of clearance, mirrors the Classic stripe, owns PageRoom and rounds the chrome dimensions. `overview/cards.rs` uses the same ceiling. `display.rs` embeds the rate. `app/tests.rs` and `overview/tests.rs` check the actual margins. `day.rs`, `app.rs` and `app/{preferences,scene,arrival}.rs` connect special-day slots, the clock and pill.

## Special-day slots

`day.rs` now supplies the physical band to W2f. `Heading` paints it **on** the card before the caption buttons, and creates no hit target or accessibility node. Use `Band::paint` for the day art and `Shell::day_band` for the caption samples that feed W1's `CaptionButton::scene`. The previous `start` and top-level `paint` slots remain for bursts. No art, tint or new timer in this change. A band can fit even when its focal scene cannot. Layout reserves the caption reach plus DayWideGap for the scene and uses the card edge for the band. Recheck after text changes and on re-layout. Suppress the band for a pill in the header, Classic, high contrast and an ordinary day. The one-second live tick follows the date without throwing away page state. Keep the spoken egg day even in high contrast. Ordinary still jobs take no date from the machine.

`caption_room_changes_the_scene_but_never_cuts_the_band` checks both directions and the 108 to 107 pixel threshold at 144 DPI. `opening_and_pill_drive_the_mounted_light_only_when_motion_is_allowed` also checks a mounted ordinary window moving into New Year and out again, including the first press.

## First offscreen paint

A temporary, removed timing harness in the dashboard job ran the current Canned transport on the bridge owner with the golden English strings answer (103,230 bytes compactly reserialized). It overlapped Drawing initialization with the request, then mounted the busy Overview before dashboard data, sent Shown and drew the tree once onto an opaque 1500 × 927 WIC target. No readback or file encoding. The comparison bypassed transport and parsed the same JSON directly from memory after Drawing initialization. Both paths started the client. Alternated order over 26 pairs in one optimized Rust example test process. Times in milliseconds from client start, first pair separate, median and nearest-rank p95 of the next 25.

| Path | First strings / layout / paint | Median strings / layout / paint | p95 strings / layout / paint |
| --- | --- | --- | --- |
| Canned owner | 12.29 / 21.52 / 102.82 | 6.99 / 9.34 / 71.32 | 9.87 / 12.23 / 83.87 |
| In-memory parse | 7.04 / 8.09 / 52.53 | 7.94 / 10.48 / 65.58 | 12.83 / 14.41 / 91.19 |

The first pair ran owner first, so the second path already had warm system resources. No product process, disk cache, registry, HWND, presentation or packaged startup was timed. The debug medians to paint were 680.61 and 685.05 ms. This test does not establish a benefit from a persistent strings cache. Keep the existing overlap and measure a packaged launch before deciding.

## Verification

Ran directly from PowerShell with two offline Cargo jobs, the no-real-* guards, a nonexistent Codex path and no GUI. No changes to the shipped C# app, catalogs, wire, packaging, size lists or frozen tests.

| Check | Result |
| --- | --- |
| `cargo test --locked -j 2 -p car-window` | 58 passed, hidden main/provider test ignored for GUI lock. Includes the 1,980 Overview layouts (22 catalogs, Soft/Plain/Classic, light/dark/high contrast, 100 to 200 percent DPI in 25 point steps and text 100/150 percent). |
| Same with `--example dashboard_job` | 3 passed. |
| `cargo test --locked -j 2 -p car-ui --lib -- paint::depth:: layout:: light:: tree:: controls::button:: controls::tab:: controls::touch:: controls::words:: controls::pill:: skeleton:: audit::hero:: dialog::keys::` | 29 passed. |
| `cargo test --locked -j 2 -p car-ui --test layout --test mirror --test catalogs --test looks --test paint` | 32 passed. The local DirectWrite recorder stayed ignored. |
| `cargo test --locked -j 2 -p car-platform --features ui --lib -- ui::desktop:: ui::window::raw:: ui::peer:: ui::taskbar:: ui::screen::` | 14 passed, two message-only taskbar tests ignored for GUI lock. No platform source changed. |
| `cargo fmt --all -- --check`, `cargo clippy --locked -j 2 -p car-window -p car-platform -p car-ui --features car-platform/ui --all-targets -- -D warnings` | Passed. `cargo tree --locked -p car-window --prefix none` shows the six direct CAR dependencies and car-policy, no control, store, codex, engine or watcher edge. |
| `cargo check --locked -j 2 --all-targets` in `src/advanced/rust` | Passed. |
| `python -X utf8 src/rust/tools/check_groundwork.py` and `python -X utf8 -m unittest test_rust_structure test_rust_panic_boundaries test_rust_deep_threads` | 20 standard and 3 advanced crates, 83 tests passed. No test_rust_size_budget module here. `git grep -l car-ui -- tests scripts` also finds the rustdiff helper's temporary prefix. |
