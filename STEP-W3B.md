# W3b · Popup and notification cards for v0.6.29

## Boundary

The existing Windows-subsystem target in `src/rust/crates/car-tray` now selects
`surfaces::Live` and handles the host picture protocol. The C# host still ships.
No package input, installer, version, identity, manifest, edition list, budget,
DLL contract, localization file or frozen test changed. Keep the test executable
away from the installation. No real core, icon, popup, notification or picture
was run for this step.

Paths in the table are relative to `car-tray/src`. The window only consumes
the core's snapshot, using `car_surface::wire::{PopupField, PopupView}`. R7's
readiness distinguishes an outstanding first read from a failure to display.
The popup does no store reads. Requests use the existing `pump::Actions` workers.
The host asks for the earliest due frame or expiry on its existing clock.
There is no new native timer, thread, private event pump or program launch.
The five car-tray entries in `tests/data/repeat_coverage.json` still account
for main, the event reader, action workers, log writer and icon builder.

## Where the members went

| C# in src/gui | Implementation and ownership |
| --- | --- |
| HostMain, HostSurfaces, ISurfaces | `start::run` checks render mode before the watcher command, image path, DLL and message loop. `surfaces::Live` supplies the existing Factory with Window and Stack. Views keeps the last popup until first use. Host owns attach, detach, close and the shared tick. |
| PopupWords, SurfaceBidi | Text comes from the wire and W3a catalog. `car_words::l10n` supplies direction and FirstStrong. An LTR conversation name in an RTL row uses a second DirectWrite typesetter and retains physical alignment. |
| PopupLayout | `popup/layout.rs` owns the plan, counts, task tiles, labels, chips, switches, button sizing, notes, hit areas, title press, day band, focus order, physical mirroring and dump. Lines keeps Korean wrapping. |
| PopupPlace | Placement uses `car_surface::popup::placement::place`. Layout::hit, Plan::hit, Painted::entries and input::next use the ordered rectangles for clicks, keyboard and context. |
| PopupMotion | `popup/window.rs` owns opening. `draw::MotionState` uses clock Glides for switch travel and button fill and edge, with the short press length. `halo.rs` uses car-brand light and restores saved rows. `render/cases.rs` also answers the closing curve and glide arithmetic. Hide is immediate as in the host. |
| PopupWindow | `popup/window.rs` owns create, present, snapshot, strings, settings, fit, monitor, placement, render, frame scheduling, row MenuWindow, native fallback, hide and drop. `popup/input.rs` owns select, double click, pending show, the drawn view's actions, busy keys, day overlay and seventh press. Hidden popups release the menu, picture, provider, class and HWND. |
| PopupMessages | Platform Layer queues input and display changes. Window processes UIA requests, mouse, keyboard, context, escape, deactivation and frame updates. `Model::begin/finish/snapshot` track outcomes. A channel replaces WM_POPUP_RESULT. The core owns refresh. The old paint, first-read and frame messages are deadlines on the host tick. |
| SurfaceRenderer | `paint.rs`, `draw.rs` and `halo.rs` measure and paint from the same plan. Roles, text size, wrap, clipping, contrast, card ground, accent, panels, wells, rules, notes, chips, focus rings, switches, buttons, day, sweep and halo use the WIC/D2D painter and car-ui skin. DirectWrite alpha replaces GDI text sealing. No GDI+ brush or handle counters. |
| SurfaceLayers | `layers.rs` uses notice_card shadow recipes, margin, depth and cached car-ui stamps. It composites scaled premultiplied BGRA with the body, provides separate job buffers and CardStill. The shadow lives in the same layered HWND. Its margin rejects input. There is no shadow procedure, owner chain, Settle message or orphan shadow to minimize. |
| SurfaceDrawn | W3a MenuWindow with car-ui Menu handles selection, submenus and dismissal. `tip.rs`, `tip_card.rs` and Halo provide tip layout, words, meters, day and light. Job drawing uses the same tip paint function. |
| SurfaceDays | `scene.rs` draws car-brand scene and speck frames at the current time with RTL placement and fade. `Aside` uses PressRun and `draw.rs` uses sweep_at. Holds stop movement. No second date or shape table. |
| CardPlan | `car_surface::notice_card` owns layout, hold, stack positions, direction, rise, motion, shadows and depth levels. `card.rs` adapts text measures and plans. |
| CardWindow | `card.rs` owns screen and text fit, preparation, drawing, setting changes, button and face hits, press/hover, URI request, UIA, light, frame and nonactivating presentation. `layers.rs` handles the scaled and shaded buffers. Rust drop releases the layer immediately. |
| CardStack | `cards.rs` owns admission, same-key replacement, overflow, slide retargeting, pause and grace, retire, completion, stack cleanup, display changes and scheduling. Admission rolls back a failed placement. A slot owns its notice id until completion. `visit` drops failed and gone windows in the current pass. |
| SurfaceAccess | `popup/tree.rs`, `access.rs`, `card.rs` and the platform UIA adapter supply root title and description, counts, rows, switches, notes, buttons, checked/busy/focus states, bounds and actions. Stable control keys retire when a row disappears. The platform disconnects providers before destroying a layer. The MSAA vtable, Walk probe and synthetic COM events fall away. |
| SurfaceRender | `render.rs` and car-ui host run car-surface-job/1 and --probe PATH [OUT]. `render/{cases,model,geometry}.rs` handle popup, card, tip, menu, place, popup_motion, card_room, card_life, icon, paint, shape, days and bidi. Missing recorded measurements are errors. Infinite holds use the JSON string `"inf"`. |
| SurfaceRenderServe | `render/session.rs` handles open_renderer, layout, tip_layout, draw, draw_halo, draw_tip, draw_tip_light, face_colours, pixels, card_still, open_card, card_motion, card_set, card_redraw, card_light, card_paint, card_layers and close. Handles and images are session-local. car-ui writes frame files, lengths and digests. |
| SurfaceRenderWindows, SurfaceRenderTray | The C# synthetic WindowCase scripts, fake shell, synthetic focus and COM walks are outstanding. They are separate from the picture maker's serve calls. Unsupported case names return errors. |

## Additions shared with other seats

- `car-platform/src/ui/tray/notice.rs` reads SPI_GETMESSAGEDURATION and the
  taskbar corner. `tray.rs` exports it. `tray/layer.rs` adds Popup and Card,
  screen and context input, repeat suppression, row-menu activation handling,
  body bounds and provider teardown. `tray/plain.rs` keeps the opaque
  WM_PAINT bitmap on a layered update failure, restores the class shadow
  and requests DWM corners and frame colour. `ui/popup.rs` adds native_row.
- `car-ui/src/paint/depth.rs` exposes Floating, Skin::floating and inner_edge
  using the existing shadow cache. `car-ui/src/render_job/host.rs` exposes
  fixed_contrast and a default Surfaces::recorded hook. A paint case gets
  the table of its inner plan. Existing implementers keep their measure API.

## Defect and race checks

Tests below are in car-tray unless the entry names car-platform.

| Problem | Regression |
| --- | --- |
| First timeout used to draw an empty view on every click | `no_view_after_first_timer_waits_for_real_snapshot` waits past the deadline and presents once. `a_failed_read_can_be_shown_without_enabling_a_missing_status` keeps the dashboard available. |
| First read delayed or canceled, the closing icon click reopening the popup | `never_read_waits_only_three_hundred_and_a_cancel_wins` checks the 300 ms wait and the 500 ms close guard. `the_first_click_gets_the_last_view_without_a_second_read` covers the cached snapshot. |
| Double-click and duplicate Enter | `double_click_and_repeated_enter_only_open_once` and platform `repeated_activations_are_ignored_but_traversal_and_context_work`. |
| A click was queued before a changed list was painted | `pressed_row_cannot_be_retargeted_to_its_replacement` and `row_menu_uses_the_visible_row_and_current_rise_in_both_directions`. The keyboard anchor follows the rising row. |
| A reply overtakes a snapshot or two commands race | `every_outcome_keeps_busy_until_the_next_snapshot` checks success, refusal and missing answer. `row_calls_share_one_lock_and_dialog_requests_keep_the_payload` checks all six calls and both dialogs. |
| Opening, reduced motion and seventh press | `opening_ends_at_home_and_holds_do_not_fade` and `aside_needs_seven_close_presses_and_respects_still`. |
| Dashboard close left a minimized shadow strip | A single HWND owns the image. Platform `closing_a_popup_leaves_no_window_for_windows_to_restore` checks destruction under the GUI lock. The live Dashboard sequence still needs acceptance. |
| Old provider sees a new row or a closed window | `a_busy_switch_is_named_and_a_removed_provider_key_cannot_hit_another_row` and platform `retained_provider_loses_its_card_window_on_close` (hidden, ignored). |
| Failed card in stack or a closed card held until idle | `a_failed_replacement_leaves_the_previous_card_live`, `failed_frames_leave_no_slot_or_second_completion` and `closed_window_drops_in_the_same_pass_even_if_the_next_tick_is_never_due`. |
| Sticky, hover, replacement, scale, action | `sticky_survives_and_hover_holds_every_card_then_gives_grace`, `replacement_is_delayed_and_counts_as_shown_even_when_superseded_early`, `three_live_cards_retarget_the_slide_on_a_smaller_monitor`, `only_the_chosen_uri_goes_to_the_core`. |

## Checks and limits

`car-tray/tests/record_popup.py` builds the fixtures from SurfaceJob using
synthetic inputs, a fixed time, UTC notice labels and the reference stand-in
measurer. From the root use `PYTHONPATH='src;tests' python -X utf8 src/rust/crates/car-tray/tests/record_popup.py`.
No screen or picture builder is needed. `tests/comparison.rs` compares the
entire 120 popup and 120 notification plans at 1, 1.25, 1.5 and 2 in five
locales (ar, de, en, ja and ko). Both include picture, long and scene.
Popup adds empty, error and narrow-scene. Card adds three, bare and no-chip. W3a's 180 menu and tip plans still run.
`render/tests.rs` checks 263 answers including those 240, with absolute
tolerance 1e-10 for numbers in the protocol test. It also exercises a serve
stream with no drawings. The file-job test covers a nested paint table,
a bad second case alongside a valid first one and a bad format (exits 0, 1
and 2 respectively). The reference plans come from Python's comparison
fixtures. This is no claim of live C# pixel or screen-reader parity.

Open checks for the main session include DirectWrite font selection and
wrapping (including missing glyphs and Korean), day fade and sweep,
anti-aliased corners, shadows, bilinear scaling, halo edges, high contrast,
row-menu focus return, taskbar and monitor changes, and live UIA announcements.
The implementation uses the Rust typeface rules. The C# pinned font and
letters-based fallback and the keyboard owner diagnostic around each notice
are absent. On UpdateLayeredWindow failure the popup logs and switches to
an opaque window on the same HWND. The test
`opaque_fallback_keeps_text_and_blends_the_shadow_against_the_canvas` checks
the buffer math. The real transition, DWM frame and corners need acceptance.
A failed plain popup closes and logs the failure. Card failure completes the
notice with shown=false. The specialized GDI+ and mask diagnostics gdip and
elevation and the legacy pixels, drawn and cards batch probes are outstanding.
Serve mode includes the separate pixels call. No screenshot manifest was changed.

From `src/rust`, `cargo test -j 2 --locked -p car-tray` passed 45 unit and
3 comparison tests. `cargo build -j 2 --locked -p car-tray --bin CodexAutoResume`,
`cargo fmt --all -- --check` and
`cargo clippy --locked -j 2 -p car-tray -p car-platform -p car-ui --features car-platform/ui --all-targets -- -D warnings`
passed. The advanced workspace passed `cargo check -j 2 --locked --all-targets`.
Platform UI tests excluding access::tests passed 101 with 38 ignored before
the plain fallback. The final ui::tray subset passed 5 with 3 ignored, including
the new fallback math in the passes. The car-ui depth, shape, clock and
render job selection passed 22. No ignored or filtered test counts as a pass.

## Commands for the main session only

Run in Git Bash at the worktree root on the picture machine. Set `PROOF` to
the absolute path of the shared plans/proof folder used by the main session.
Keep the guards set. The first host is the unmodified C# render entry compiled
from host.sources by surface_render.executable(). To compare an already built
C# host instead, set CODEX_AR_SURFACE_EXE to its absolute scratch path in place
of the unset below. No job uses a copy in the installation.

```bash
set -e
: "${PROOF:?set PROOF to the shared plans/proof directory}"
export CARGO_NET_OFFLINE=true PYTHONPATH='src;tests;scripts/build'
export CAR_NO_REAL_ENGINE=1 CAR_NO_REAL_POWER=1 CAR_NO_REAL_LAUNCH=1
export CAR_NO_REAL_PROCESSES=1 CAR_NO_REAL_SECRETS=1 CAR_NO_REAL_NETWORK=1
export CODEX_AUTO_RESUME_CODEX_EXE=D:/car-no-codex/codex.exe
unset CODEX_AR_SURFACE_EXE CODEX_AR_RENDER_PLAN CODEX_AR_RENDER_OUT
(cd src/rust && cargo build --locked -j 2 -p car-tray --bin CodexAutoResume)
scratch=$(mktemp -d -t car-v0629-w3a-compare.XXXXXXXX)
export W3B_OUT="$(cygpath -m "$scratch")"
export CODEX_HOME="$W3B_OUT/codex" LOCALAPPDATA="$W3B_OUT/local"
export CAR_NO_REAL_REGISTRY="$W3B_OUT/registry"
mkdir -p "$scratch/codex" "$scratch/local"
cat > "$scratch/car-v0629-w3a-compare.py" <<'PY'
import hashlib, json, os, subprocess
from pathlib import Path
import surface_render as sr

out = Path(os.environ["W3B_OUT"])
rust = Path("src/rust/target/debug/CodexAutoResume.exe").resolve(strict=True)
hosts = [("cs", sr.executable()), ("rs", rust)]
data = Path("src/rust/crates/car-tray/tests/popup.jsonl")
rows = [json.loads(s) for s in data.read_text(encoding="utf8").splitlines()]
case = next(r for r in rows if r.get("id") == "popup/picture/en/1.0")
expected = case.pop("expected")
name = case["table"]
table = next(r["table"] for r in rows if r.get("name") == name)
job = out / "car-v0629-w3a-job.json"
job.write_text(json.dumps(dict(format=sr.FORMAT, cases=[case], tables={name: table})), encoding="utf8")
frames = []
for tag, exe in hosts:
    answer = out / f"car-v0629-w3a-{tag}.json"
    env = dict(os.environ, CODEX_AR_RENDER_PLAN=str(job), CODEX_AR_RENDER_OUT=str(answer))
    subprocess.run([str(exe)], env=env, check=True, timeout=60, creationflags=sr.NO_WINDOW)
    plan = json.loads(answer.read_text(encoding="utf-8-sig"))["cases"][0]["plan"]
    print(tag, "recorded plan matches", plan == expected)
    session = sr.Session(exe=exe)
    try:
        renderer = session.renderer(theme="light", design="soft", lone=True)
        layout = renderer.layout(case["vm"], case["scale"], case["locale"])
        renderer.draw(case["vm"], layout)
        w, h, bgra = renderer.card_still(layout)
        renderer.close()
        assert len(bgra) == 4*w*h
        (out / f"car-v0629-w3a-{tag}-{w}x{h}.bgra").write_bytes(bgra)
        frames.append((layout, w, h, bgra))
        print(tag, w, h, hashlib.sha256(bgra).hexdigest())
    finally:
        session.close()
a, b = frames
print("live plans equal", a[0] == b[0], "sizes equal", a[1:3] == b[1:3])
if a[1:3] == b[1:3]:
    print("different pixels", sum(a[3][i:i+4] != b[3][i:i+4] for i in range(0,len(a[3]),4)))
    print("max channel delta", max(abs(x-y) for x,y in zip(a[3],b[3])))
print(out)
PY
bash "$PROOF/gui_lock.sh" python -X utf8 "$scratch/car-v0629-w3a-compare.py"
```

The first invocation per host answers the very same table job. The second uses
`serve: true` and the same layout, draw and card_still requests with actual fonts.
Read the two raw files as premultiplied BGRA at the sizes in their names.
A dimension change needs review before any per-pixel comparison. The temporary
directory holds the answers and both buffers for the main session.

The three ignored layer checks each create only hidden HWNDs. Under the same
environment run them one at a time.

```bash
for test in closing_a_popup_leaves_no_window_for_windows_to_restore retained_provider_loses_its_card_window_on_close layers_start_hidden_and_drop_their_classes
do
  (cd src/rust && bash "$PROOF/gui_lock.sh" cargo test -j 2 --locked -p car-platform --features ui --lib "ui::tray::layer::tests::$test" -- --exact --ignored --test-threads=1)
done
```
