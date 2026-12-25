# W2f ? Days in the Dashboard

The reference is the C# window at this checkout, with WINDOW-DESIGN sections 2, 3.4, 3.10, 6, 7 and 13, MAINTAINER-2026-12-23 and OUR-CONTROLS. W2a supplies the header, clock, date change and input. W3b supplies the surface plan.

## Inventory

| Reference in src/gui | Port in src/rust/crates | Waiting | Falls away |
|---|---|---|---|
| SoftDays.cs | car-ui/src/days.rs evaluates the brand frames once per instant and draws the ground, tiles, motif, light and fade. car-window/src/day.rs fits the two ends independently, clips to the inside of the heading card, samples each caption and marks only the band on the shared clock. car-ui/src/theme.rs keeps the tint readable. car-ui/src/chrome.rs dresses both sizes through controls/mark.rs and car-platform/src/ui/taskbar.rs. | C# pixel comparisons and live checks below. | Parsing generated lines, owner traversal, separate child region and timer, duplicate drawing during PrintWindow and pixel recolouring of an installed bitmap. Brand already rasterises the icon in the day's colours. |
| SoftEggs.cs | The hidden ones in car-ui/src/days/hidden.rs. | Live checks for the hidden ones. | Separate WinForms infrastructure. |
| SurfaceDays.cs | car-brand/src/days.rs and days/paint.rs already supply paths, shapes, reach, motion and marks. car-tray/src/scene.rs hands its existing plans to the shared painter. It retains the layered card inset and fade endpoints, original RTL tile order and surface strokes. | Remaining GDI+ differences need the same picture review as W3b. | Second parser, shape cache, mark table and frame evaluator. |

Additional shared code is confined to the module export, clock, theme, chrome, tree and offscreen job. The optional tree backdrop prepares dirty bounds before paint. It also checks for a detail line that changed words and opacity together, so that a colour update cannot hide a change in measured width. The heading stays in its old place with no new action or spoken node. The shell already calls TaskbarMark on the live loop, even if the held scene requests no paint. That call samples ambient holds. A stopped clock and offscreen jobs do not poll the desktop. The small icon uses the width of the original small handle. This is the one additional platform getter.

## Frames for the main session

WindowRender.cs has a moment and no field choosing a calendar day. The C# day-header test supplies DayArt.Clock. SoftDraw.cs is absent in this checkout. SoftTheme.cs supplies Soft.Mix, Soft.WithAlpha and Soft.Rounded. InstallerWindow.cs has no separate call to the three sources.

For dashboard_job use the ordinary recorded Overview frame with an optional `day` of `birthday`, `new_year`, `christmas`, `seollal` or `chuseok`. Omit the field for an ordinary frame. `scene_ms` pins the art in milliseconds, defaulting to the nonnegative `moment` or zero. This field is a Rust job extension. The job never consults the machine date.

For example, copy frame 0 in the existing job, keep its replies and locale, set `"day": "new_year"`, `"scene_ms": 731` and give the copy the next index. For a sequence omit the job's `still` field. Set `CODEX_AR_RENDER_PLAN` to the JSON path, `CODEX_AR_STILL_NOW` and `CODEX_AR_STILL_CLOCK` to `1800000000.0`, and `CODEX_AR_STILL_LIGHT` to `0`. Run the offscreen `dashboard_job` example and apply the RGB rectangles in `frames.json` in order.

Please supply the C# Overview frame 0 with those five dates and a plain control, en and ar, Soft and Plain light and dark, scale 1.5, light 0, scene 0 and 731 ms. Use Classic as a control at zero. Include one narrow case with ground alone and one with no band. Compare actual word ends, the two outside corners, fade, day under the buttons, ink, tiles and the canvas. Use the hidden ones in SoftEggs.cs for their own private comparison. Direct2D edges, the concentric glow and the sampled curves still need these references. No C# or screen capture was run here.

## W2f ledger

The numbers below are one-based positions after filtering test-ledger.json by step W2f in file order. All 59 rows are accounted for here. The shared ledger and the frozen C# tests stay unchanged. A source or offscreen check leaves any named desktop check open.

| Rows | Evidence or disposition |
|---|---|
| 1 | days/tests.rs `both_icons_follow_the_date_once_and_restore` and the existing controls/mark.rs tests exercise the date transition and the two pixel sizes. Real WM_SETICON and restoration still need the platform checks under the lock. |
| 2?5 | The hidden ones. SoftEggs.cs and days/hidden.rs. |
| 6?12 | `the_clock_holds_and_resumes_without_a_jump`, `a_live_hold_uses_the_existing_second_tick_and_releases_the_clock`, `a_mounted_day_moves_only_the_band_and_clears_it_when_words_grow` and app/arrival.rs. Real system changes remain for acceptance. |
| 13?41 | The hidden ones. SoftEggs.cs and days/hidden.rs. |
| 42 | days/tests.rs, day.rs, the existing controls/mark.rs tests and dashboard_job. The taskbar still needs the live check from row 1. |
| 43?48 | `day_frames_pass_the_dashboard_audit_in_both_directions`, `caption_room_changes_the_scene_but_never_cuts_the_band`, `all_days_move_and_a_clipped_caption_sees_its_own_patch`, the mounted WIC pixel checks in day.rs and the offscreen jobs. Verify the C# frames above. |
| 49?52 | `a_day_changes_only_the_canvas_and_keeps_the_words_readable`, the mounted day test and ordinary ? special ? ordinary frame runs. Check real midnight with row 1. |
| 53 | Caption patch test compares pixels and counts clipped fills against full fills. |
| 54 | `a_band_frame_costs_less_than_two_scenes` uses one WIC target. As in DayHeaderSceneAlone, alternate five batches of ten for the band and the scene alone and compare the fastest batches. |
| 55 | `the_settled_day_header_is_the_dashboards_in_both_reply_orders` forces the two completion orders with recorded replies and an unavailable status, then checks the settled words and light against the ordinary Dashboard. The W2a shell owns live arrival order. |
| 56 | Mounted day test in both directions and the 108 to 107 px threshold in day.rs. |
| 57 | The hidden ones. SoftEggs.cs and days/hidden.rs. Live check pending. |
| 58 | car-tray/src/scene.rs shape inventory, car-tray/tests/comparison.rs and surfaces.py. |
| 59 | The shared card outline in days.rs, the caption patch test and car-ui paint/shape.rs. The v0.6.26 Python source check in tests/test_squircle_parity.py remains on C# until the maintainer migrates it. |

## Offscreen checks

- The dashboard_job example audit uses all five days, en and ar, light and dark, Soft, Plain and Classic at 1, 1.25, 1.5, 1.75 and 2. That gives 300 mounted trees.
- Using the recorded en and ar Overview replies, 60 jobs gave 540 frames. Each job used an ordinary frame, the five days at zero and an ordinary frame again. At 1.5 each added the five pairs at 0 and 731 ms. Each ordinary image returned exactly. Soft and Plain changed in the header and the moving frames stayed within its height. Classic had no changed pixels.
- Against the same recorded C# controls, `against.py` gave identical metrics before and after for 144 ordinary frames. The raw RGB and PNG files were byte-identical. This is a regression comparison. The existing differences from C# remain.
- `surfaces.py` gave 168 identical plans and 166 identical BGRA pictures. All plans with a scene kept the same pixels. The other two pictures, card-limit-ar-soft-dark and card-limit-de-soft-light, changed at two and four pixels respectively. Each had one fewer pixel different from C#. Counts beyond 16 fell from 1543 to 1541 and from 1860 to 1856. The largest errors stayed 97 and 105. Neither plan contained a scene. The cause of those small changes is undetermined.
