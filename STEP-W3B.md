# W3b — the notification surfaces against the C# stills

This pass is in car-tray, car-platform and car-ui. The C# host remains the
shipping one. No edits to car-surface, car-window, car-watcher, packaging,
the word catalogs or the recorded answers. No new threads or repeating timers.

## What determines the boxes

- SurfaceFonts.cs chooses a face separately for normal and strong text.
  car-platform/src/ui/tray/fonts.rs uses the existing typeface functions for
  the Windows message font, installed names and the locale's missing letters.
  The five script overrides are Malgun Gothic, Yu Gothic UI, Microsoft YaHei UI,
  Microsoft JhengHei UI and Leelawadee UI. Outside these locales the message
  face is tried first. Only when it lacks letters that Segoe UI covers in full
  does the list go straight to Segoe UI. Otherwise Segoe UI Variable Text is
  next unless Segoe UI has already been reached. The regular last choice is
  Segoe UI. The strong fallbacks are Segoe UI Semibold at 400, then Segoe UI
  at 600. Japanese tries Yu Gothic UI Semibold and Yu Gothic UI at 600 first.
  Non-Segoe faces without a special strong rule take 700.
- GDI family names may be localized or include a weight. The DirectWrite GDI
  interop factory resolves the LOGFONT into a family and weight, so a face
  called Semibold by GDI can be a weight in the base family. When that lookup
  fails the suffix is stripped and mapped to 600, or the original family and
  weight are used. DirectWrite retains its own fallback for missing glyphs.
- paint.rs carries the event's letters across popup, menu, tip and notice
  construction and changes of monitor. render/session.rs accepts the same
  letters and the optional pinned UI face of a stills job. car-ui's host
  passes the pin before the first request. The default hook is empty.
- A title at 150% asks for 22.5 pixels. The C# popup takes 22, where the
  Dashboard rounds up to 23. Roles keep the existing dense-script increment.
  A private compatible memory DC selects the actual HFONT and uses DrawTextW
  with DT_CALCRECT and DT_NOPREFIX, plus DT_SINGLELINE (3104 in total) or
  DT_WORDBREAK and DT_EDITCONTROL (11280). GetTextMetricsW and GetGlyphOutlineW
  supply ascent, x-height and ink bearings. The old path also rounded up
  DirectWrite's line extent after scaling back to pixels.
- car-platform/src/ui/text.rs opts into the tray's faces and nearest-even size
  only for Typesetter::for_surface. The tray calls painter.rs opaque_labels on
  a clear bitmap because the text stands entirely inside the opaque card.
  draw.rs shares the same label code with tip_card.rs. It places a line on
  GDI's integer baseline and centres with integer division. A line that fits
  exactly does not lose its last letters to DirectWrite trimming. Truncated
  text uses three measured periods. A long hyphenated ASCII word splits at
  the last character that fits. RTL labels retain the plan's alignment and
  Latin names keep their own direction.
- SurfaceRenderer.GroundItem and SurfaceGdip.StrokeRound put the centre of
  the pen half its width inside the box. Skin::edge already did that. The
  difference was the width itself. car-ui/src/paint/mod.rs opts the tray into
  round-to-even with a one-pixel minimum, including inside shadows. At 150%
  this is two device pixels. Settings still uses one. Classic's inner cover
  is a second rounded rectangle, offset by 4.5 pixels at this scale. DrawTip
  omits that bar and the inner card shadow. Only a low or contrast meter
  gets a stroke. The scene clip follows the design's smoothing.

## Holding each rule

- Platform tray font tests supply the installed names and missing letters as
  functions. They exercise script overrides, a missing face, fallback when
  only Segoe covers all letters, both incomplete, localized defaults and
  Japanese semibold. No font installed on the CI machine is an expectation.
- surface_font_pixels_round_both_halves_to_even checks regular and dense
  roles at four scales. surface_flags_find_both_rows_in_the_recorded_korean_table
  looks up the 190 by 30 title, the 415 by 52 two-line body and 18/9 name
  metrics in the ko@1.5 recording. These are stand-in measures, independent
  of the letters installed here. Recorded and live calls use the same flags.
- exact_tip_heading_and_chip_keep_their_last_letter exercises a precise fit,
  shortening at a Unicode boundary and splitting a word. The RTL test covers
  the embedded clock boundary and the bare numeric percentage. The paint
  tests check seven pen widths and both Classic cover directions.
- The table job's tray_words and tray_place now answer the two corresponding
  WindowJob methods in tests/test_surface_windows.py. render/cases.rs calls
  the live words functions. render/placement.rs translates a supplied key set
  into a fresh FakeRegistry and resolves folders only from the job. The new
  Placement::recorded adapter in car-platform/src/ui/tray/placement.rs uses
  the live cache, with pre-expanded paths and a supplied instant. In a
  temporary comparison test I ran the two WindowJob generators against
  cases::plan, keeping the catalog keys for tray, activity, edition and usage.
  first_difference found no discrepancy in 2,094 words cases or 16 placement
  cases. The temporary harness is gone. Unit tests retain the null fields,
  countdown flag, folder lookup and the 16-window limit.

- WindowJob.host_surfaces in the same module now runs through
  render/host_case.rs. It uses Content, the registration callback, Life and
  Action::request. car-platform/src/ui/tray.rs exposes Change::recorded to
  inspect the flags and bounded tooltip produced by the real data builder
  with null handles. No notification is sent. The job simulates an accepting
  version-four shell and queues the close until the posted step, as the
  C# script expects. The Korean start through English refresh and close
  matched all seven recorded steps via first_difference. The unit test also
  checks a repeated tick, repeated close and repeated dispatch.

## Repeating the comparison

From the worktree root in PowerShell with the offline and no-real guards set,
use the main session's existing C# output. The comparison writes into target.

```powershell
Push-Location src/rust
cargo build --locked -j 2 -p car-tray --bin CodexAutoResume
Pop-Location
python -X utf8 D:/car-v0629-ref/surfaces.py . src/rust/target/ref-try
```

The scope is 150%, five locales (ko, en, ar, ja, de), Soft light and dark
for all, Classic light and Plain dark for Korean and English. There are
five popup states, six tip states and one limit card per look. The reference
driver gives the cards an empty plan. For these 14 pictures the live check
is dimensions and BGRA only. Card layout has separate recorded tests.
The host_surfaces adapter was added after this image comparison and does not
participate in the painter. No live HWND, tray icon, core, install, C# run or screen capture is involved.

## Observations on the reference machine

The last surfaces.py pass made all 168 pictures. I compared the complete
decoded JSON documents as well as the driver's shared values. The case sets,
dimensions, keys and values all matched. In particular the Korean picture
changed from 608 by 715 to 608 by 711, and English error now measures 608
by 817. I visually checked examples including Korean picture, English long,
error, idle tip and Classic, Arabic long, error, waiting tip and card,
and the Japanese day scene. The table counts pixels where the largest
absolute BGRA channel difference is nonzero or exceeds 16.

| Kind | Cases | Pixels | Different | Over 16 | Maximum |
| --- | ---: | ---: | ---: | ---: | ---: |
| Popup | 70 | 35,491,392 | 2,875,287 | 280,300 | 155 |
| Tip | 84 | 7,751,624 | 941,065 | 88,260 | 112 |
| Card | 14 | 3,537,344 | 341,608 | 22,974 | 122 |
| Total | 168 | 46,780,360 | 4,157,960 | 391,534 | 155 |

Rasterization still differs. Of the pixels over 16 in popups and tips,
315,438 are inside text boxes and 53,122 outside. I used the reference
text rectangles with the still's padding added. The cards have no such
rectangles in these jobs. The peak in popup-picture-ja-soft-light is in
the title at (304, 99). DirectWrite and DrawTextW differ in glyph coverage.
Outside the text, the peak of 122 occurs on the Classic accent corner, for
example (59, 59) in popup-picture-en-classic-light. Other examples are
the status dot edge at (88, 99) in the Korean picture (70) and the idle
tip curve at (291, 147) in English (41). Direct2D edges, the composited
light and the shadow masks differ from GDI+. There is no byte equality claim.

I rebuilt dashboard_job and window_jobs and ran
`python -X utf8 D:/car-v0629-ref/against.py . src/rust/target/ref-try ko-soft-light 0`.
Overview is 1500 by 927 with 50,618 different pixels, largest difference
77 at (115, 594), the same as STEP-W2A-3.

## Proof and scope

Ran in the offline sandbox in PowerShell with the no-real guards. The
standard Rust commands use src/rust and two build jobs.

- cargo test --locked -j 2 -p car-tray passed 52 unit and 3 integration tests.
- cargo test --locked -j 2 -p car-platform --features ui --lib -- ui::
  --skip ui::access::tests:: --test-threads=1 passed 104 with 38 ignored.
  The ignored window and layer tests and the access suite were not used to
  establish appearance. There was no live test of menu, monitor or shell.
- car-ui library filters paint::inside_pen, paint::classic_cover,
  paint::depth::tests, paint::shape::, clock::tests and render_job::tests::a_
  passed 23 tests. The render_jobs integration case
  a_host_plans_from_the_words_a_job_measured_and_no_others passed.
- cargo clippy --locked -j 2 -p car-tray -p car-platform -p car-ui
  --features car-platform/ui --all-targets -- -D warnings passed.
- cargo fmt --all -- --check passed. In src/advanced/rust the command
  cargo check --locked -j 2 --all-targets passed.
- python -X utf8 src/rust/tools/check_groundwork.py passed. The unittest set
  test_repeat_coverage, test_rust_deep_threads, test_rust_panic_boundaries,
  test_rust_structure, test_fastcheck_parts, test_rust_windows_languages,
  test_rust_launcher_twins, test_rust_version_resources and test_pyword_scan
  ran 116, with four skips for unbuilt MCP launcher and release resources.
  These skips do not check the layered painter.

The remaining W3c callers are tests/test_surface_windows.py for tip_window,
popup_window, menu_window, card_stack and tray_icon, and
tests/test_surface_parity.py for gdip and elevation. The synthetic window,
COM and shell scripts still need a fixture path through the corresponding
live state machines. The latter two jobs expect GDI+ object counts and
pixel or coverage digests from the old painter. Those two jobs are still
unsupported. A duplicate painter would not verify the live Direct2D path.
