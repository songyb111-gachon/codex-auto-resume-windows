# Window merge checks for v0.6.29

These changes concern the Rust prototype. The shipping C# window and the reference files are unchanged.

## Number field

The controls kit already supplies the scale through `Tree::arrange` and `Tree::paint`. The error was using the
height of a hinted paragraph. In `gui/SoftFields.cs`, SoftNumber sets BorderStyle.None. The installed .NET
Framework's UpDownBase.PreferredHeight adds three device pixels to FontHeight in that case. PositionControls
gives the buttons the full client height. OnLayout centres the spin control with integer division, leaving the
odd pixel below it. SpinPainter gives an odd extra pixel to the lower button.

`car-platform/src/ui/letters.rs` reads the face's design line spacing. `Typesetter::font_height` scales it by
the unrounded em and rounds the result up once. `car-ui/src/controls/number.rs` uses it in both layout and paint.
Recorder and Recorded keep that measurement separately at each scale. For 9 pt Segoe UI, System.Drawing gave
16, 24 and 32 px at 100, 150 and 200 percent. The resulting strips are 19, 27 and 35 px tall.

Checks include `reference::every_control_is_the_c_sharp_windows` with its original samples and limits,
`font_height_rounds_the_design_line_after_scaling_the_em` including 110 percent, and the recorder round trip.

EN — The number field's arrow buttons and their hover and press highlights line up with the C# window at different display scales.

KO — 화면 배율을 바꿔도 숫자 입력란의 화살표와 마우스를 올리거나 누를 때의 강조 표시가 C# 창과 같은 위치에 나타납니다.

## Right-to-left controls

`gui/SoftMirror.cs` reflects coordinates. Soft.SwitchLive calculates the knob's new x and draws it there.
ChoiceCard.OnPaint uses Mirror.Box for the radio mark and leaves the card in place. A horizontally reversed
bitmap also reverses the sampling of the edges. The GDI+ chords in `ui/chords.rs` keep the same sampling offset
in both directions. Even the plain light C# sample at 150 percent has different colours at the two ends of
the white knob (`6491d1` and `82a6d9`).

`tests/controls/states.rs` checks both stationary sides of the card byte for byte, keeps the separate radio
mark comparison, and compares the whole on switch to the C# geometry drawn at each position at 100, 125, 150
and 200 percent. `tests/controls/reference.rs` also checks the knob and both radio states against the recorded
Plain light and dark rows at 150 percent, translated without reversing their order. No pixel limit changed.
The controls themselves already draw in the required direction.

For direct full RTL references the main session would need to extend `rust/tools/record_looks.py` (currently
bodies and words) to record Plain light, text 100 percent, Arabic RightToLeft.Yes, at 100/125/150/200 percent.
Use the settled SoftCheck switch “Notify” on at rest and ChoiceCard “Minimal” with help “Only asks Codex to
retry, without saying why.” at 300 DIPs, selected and unselected at rest. Record the whole 40-DIP track area
and the card's two 11-DIP edge strips and 21-DIP radio area as cropped by `tests/controls/states.rs`.
Keep pixel order and the control bounds. No new C# recording was made here.

## Host measurements

The first height pass used the setter's previous scale. Window label padding and the 0.02 DIP allowance also
changed the question sent to the surface table. `layout::Pass` now sets the scale for height and arrangement.
Surface labels in `examples/window_jobs/pages.rs` reserve rounding room before placement and ask for the
allocated width without TextRenderer margins. Window labels retain their original measurements.
The label now lives in `tree/label.rs` and is re-exported as `tree::Label` to keep the tree under 700 lines.
`render_job/host.rs` reads SurfaceText's DrawText flags and pixel dimensions as well as the example's DIP rows.
A wrapped width is looked up in device pixels and the result converted back using the same effective scale.
The job folds text size into the display scale once.

Checks include `a_host_plans_from_the_words_a_job_measured_and_no_others` with equivalent scales, fractional
products and a missing width one pixel away, and `a_surface_height_uses_the_recorded_scale_before_it_is_arranged`.
The text tests distinguish `Line.end`, the caret limit, from the range of visible text at spaces and breaks.

EN — Notification surface previews use the same scale for text measurement and drawing when display or text size changes.

KO — 화면 배율이나 텍스트 크기를 바꿔도 알림 미리보기에서 글자 크기를 잴 때와 그릴 때 같은 배율을 적용합니다.

## Repeatability

The reported `light/00000.rgb` mismatch did not reproduce in ten isolated first frames or two full reader tests
after building the example and before changing the job's drawing. The clock is supplied by the job and the example
paints the whole canvas. I could not attribute the earlier mismatch to a particular pixel or cause.

One input left unspecified was the initial contents under a tree that does not paint the entire target.
`render_job/window.rs` explicitly clears each bitmap to the theme's canvas or transparent black. A blank-tree
test checks both grounds. The readers still compare every file byte for byte and now report the first differing
byte on failure. The clear protects uncovered pixels. Its effect on the original failure remains unproven.

EN — Render jobs give uncovered pixels the window background or a transparent background for layered surfaces.

KO — 렌더링 작업에서 그리지 않은 부분은 창 배경색으로 채우고, 투명 레이어에서는 투명하게 유지합니다.

## Verification

- `cargo test --locked -p car-ui` passed 146 tests. The three ignored tests are the exhaustive controls matrix,
  writing the controls' pictures and re-recording the layout measurements.
- `cargo test --locked -p car-platform --features ui --lib ui::` passed 93 tests. The 31 ignored window tests
  belong to the main session. No live visual checks, screen capture or C# picture generation ran.
- `the_generators_readers_take_what_a_rust_program_answers_twice_the_same` passed ten consecutive runs after
  clearing the target. It also passed in the final suite. A standalone integration run needs
  `cargo build --locked -p car-ui --example window_jobs` first on a fresh checkout.
- Formatting checks and Clippy with warnings denied passed in both workspaces. The standard Clippy run covered
  car-ui and car-platform with ui and all targets. The other workspace was checked with all targets.
  `python -X utf8 rust/tools/check_groundwork.py` passed.
- The extra `test_rust_ci_deal` check found an unrelated mismatch in
  `TheRefreshWorkflowTests.test_it_reads_what_rust_yml_keeps_and_deals_as_many_parts_as_rust_yml_runs`.
  The unchanged `.github/workflows/rust.yml` assigns three proxy parts (line 441), while the refresh in
  `.github/workflows/rust-durations.yml` expects four (line 114). Left for the maintainer.
- `test_rust_structure` passed all 58 tests after the label split. No size pin or frozen test changed.
