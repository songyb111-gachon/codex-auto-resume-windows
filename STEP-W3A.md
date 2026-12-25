# W3a · Notification-area host for v0.6.29

## Scope

The library and the Windows-subsystem binary live in `src/rust/crates/car-tray`.
Cargo builds `CodexAutoResume.exe`. W2a's target is `CodexAutoResumeSettings.exe`.
The release still takes its host from `make_release.BUILT / HOST_EXE` in
`scripts/build/rust_release.py`. No release payload, budget, manifest, edition list
or build script changed. Keep using the C# program for shipping and live acceptance.

The workspace already includes `crates/*`. The new row in `src/rust/Cargo.lock`,
`src/rust/tools/check_groundwork.py` and `tests/test_rust_structure.py` puts
the host at the program layer, outside the advanced library set and inside
the checks for reachability of Codex and the send path. The only core connection
is ABI 1. The program starts no process. No process DPI mode or new shell identity
is set. The icon keeps UID 1 on its hidden top-level owner with no GUID.

## Where the C# members went

Paths below are relative to `car-tray/src` unless a crate is named. Platform paths
are under `car-platform/src/ui`. Rust drops own the resources that C# disposes.

| C# source in `src/gui` | Implemented here | Remaining or retired |
| --- | --- | --- |
| HostCore.cs | Platform `core_dll.rs` exposes Start, Stop, Bridge, NextEvent and PostAction. Request slices replace Bytes and Length. Take owns each non-null reply until Drop calls car_free with its original length, including zero and rejected lengths. | Retain the loaded DLL for process life as the C# host does. No direct Rust core dependency. |
| HostMain.cs | `main.rs` and `start.rs` implement Main, ImagePath, HomeOf, Load, StartRequest, Refusal and MakeSurfaces. `log.rs` handles Stamp, Complain, Note, PythonText, Crlf, SplitLines and HostLog Write, Drain, Taken and Flush. The minute report is in `pump.rs`. | W3c owns render and probe dispatch. CLR collections and managed bytes report zero. Managed GC and soak-only hooks fall away. Rust strings have no unpaired surrogates, so Unwritable has no direct equivalent. OS arguments use lossy conversion. |
| HostPump.cs | `pump.rs` implements Start, Run, LookAtImage, TryTake, Post and the loop. Identity and Same use `car_platform::files::file_identity`. `wire.rs` reads fields and delivers events. Platform `host_window.rs` owns CodexAutoResume.HostPump, its procedure, WM_APP+1, STA and the reader's MTA. | A channel and Waker replace the C# concurrent queue and delegate. The probe's FailedPulls counter is outside this step. |
| ISurfaces.cs | `wire::Surfaces` has Start, Snapshot, Strings, Settings, Notice, Demo and Close. `Action`, `PopupCall` and `pump::Actions` implement the closed request vocabulary, Post and replies. | W3b provides the popup and notification implementations. |
| SurfaceJson.cs | `wire.rs` uses car-machine JSON for Parse, Write, string escapes, numbers, arrays and objects. | No second parser or serializer. W3c can use the same values for render plans. |
| SurfaceNative.cs | Platform `tray.rs`, `tray/layer.rs`, `tray/native.rs`, `tray/placement.rs`, existing dpi, screen, edge, taskbar, text and painter code cover window creation, messages, icon pixels, IconRect, ScreenAt, DPI scope, layered blit, keyboard, mouse, timers, menu fallback and registry reads. | No duplicate P/Invoke signatures, GDI font set or HBITMAP converter. W3b owns popup and notification-specific calls. W3c owns picture/probe resource counts. |
| MenuPlan.cs | `plan.rs` and `menu.rs` implement Reach, Layout, Plan, Mirror, Place, Beside, Numbered and Letter. W1c Menu implements usable rows, Step, End, selection and activation. `access.rs` implements AccessibleItems. | The pure Letter adapter accepts a stale separator index for plan comparisons. Live input has only valid selected rows. |
| TipPlan.cs | `tip.rs` implements LineBox, Text, Layout, Plan, Anchor and TipText including chip baseline, wrapping, day band, meters and mirroring. | W3c can provide its own `plan::Measure` and consume `Plan::json(true)`. |
| TrayMotion.cs | `icon.rs` uses car-brand tray_motion for state, head and level colours, frame, cadence and eligibility. Its IconFrames owns the ring, angle and coverage calculations, heads, marks and BGRA Compose. | No second copy of the geometry or brand tables. |
| TrayWords.cs | `words.rs` implements TooltipParts, Tooltip, Joined, MeterRows and meter line, fallback and field substitution. Countdown, Left and WindowName reuse car-words. Cut and Length count Unicode scalar values. | The final shell buffer separately limits UTF-16 units and keeps a terminator. W3c can read the Parts fields directly. |
| TrayPlace.cs | Platform `tray/placement.rs` reads Subkeys and Value, checks promoted entries, UID, executable path and known folders, caches failed lookups and checks visible uncloaked overflow windows. Rust Instant, current_exe, platform paths and presence replace the clock, image, normalization and battery helpers. | No settings writes. Tests use a fake registry. Actual Explorer state and unusual Windows path casing remain unverified. |
| TipCard.cs | `words::light`, `tip.rs`, `tip_card.rs`, `paint.rs`, `halo.rs`, `scene.rs` and platform Layer implement SnapshotActivity, TipLight, TipPlace, TipAway, pointer and screen lookup, Show, Hide, Tick, Watch, look, holds, layout, rendering, push, placement, light steps, fades and accessibility. | The host clock replaces separate animation timers. Layers are recreated per opening. Probe-only screen hooks and Python exception types fall away. |
| MenuWindow.cs | `menu_window.rs` and platform Layer implement Open, Close, Dismiss, Activate, child placement and choice, hover and delay, look, drawing, fading, selection, point hits, keyboard and letter input, leaving, accessible actions and popup events. | W3b supplies row entries and handles the returned outcome. W3c owns the probe. Child layers drop when removed from the stack. |
| TrayIcon.cs | `icon.rs` and platform Tray implement creation, loading, version negotiation, notification, updates, hover probe, lock and session changes, day/frame worker, cadence, animation, Explorer restart and destruction. `surfaces.rs` handles select, double click, explicit open, unseen failure, hide, broken surfaces, cards and cleanup. | W3b supplies PopupSurface and CardsSurface equivalents. The real C# host leaves OnDemo unset. No named demo event or NameOf is needed for that route. The core's demo event follows Notice. No SOAK_TRAY_HIDDEN build was added. |
| TrayMenu.cs | `menu.rs`, `menu_window.rs`, `surfaces.rs` and platform `tray/native.rs` implement MenuItems, count, power word, ThemeMenu, app mode, drawn and native paths, Append, Act and teardown. | W3b enables the popup command by attaching its factory. The native path uses the same list on drawn failure or denied foreground. |
| HostSurfaces.cs | `surfaces.rs` implements all events, Ended and Post. Creation failure has no tray_started. Close posts closed once even after a failed creation. | Detached and attached are sent only for a constructed card stack. W3b registers its factory in the host constructor. |

## Integration

- W3b can use `Host::new(actions).with(Box::new(...))` at the construction site in
  `start.rs`. Implement `surfaces::Factory` with the new `popup/` and `cards.rs`.
  Both get the catalog, locale, letters, edition, settings and Actions. The host
  remembers the latest non-null popup view and hands it over before the first Open.
  Use Open::Select with its keyboard bit, Show for an explicit request and Double
  for the second click. Drop cleans up on the UI thread. No factory is linked yet.
  A single click therefore has no popup, double click asks the core for the
  dashboard, and no card attachment is claimed.
- `Actions::ask` calls back on the worker. Send the reply to the UI and consume it
  in tick. The worker rings the shared bell. A tick returns the delay to the next
  change or None. Use the supplied Clock, `Icon::rect`, `Icon::held`, `Icon::content`
  and `icon::day`. Report the popup opening count through `Popup::openings`.
- For a row menu, use `menu::numbered` with an empty vector. The chosen command
  is one-based. Open `MenuWindow` with row true while the popup has foreground.
  Read take after tick, distinguish Chosen, Dismissed and Left, and drop when done.
  The window remembers the current foreground for explicit dismissal.
- W3c must insert render-plan and probe handling before normal argument validation
  in `start::run`. Today a nonempty CODEX_AR_RENDER_PLAN or unknown argument exits
  2 before loading the DLL. The allowed watcher forms are empty, run, --home PATH run
  and run --supervised-child. No new mode should fall through to a live host.
- A null timed pull and an error object are not exits. The 250 ms reader keeps
  waiting for ended and requests stop once on image displacement. A disconnected
  reader without ended or a broken UI loop requests stop and returns 1. A blocked
  DLL cannot be diagnosed from ordinary idle timeouts. Normal exit preserves the
  core's code. Log writes keep their order. After five seconds any unacknowledged
  lines go to launcher.log, including a still in-flight line that could also be
  accepted later by the core.
- Platform additions are the five files named above plus `host_window.rs`,
  three module exports in `ui/mod.rs` and a crate-local icon handle accessor in
  `ui/taskbar.rs`. No car-ui, car-surface, car-window, watcher or core source changed.

## Evidence and limits

The tests in `car-tray/tests/comparison.rs` consume `plans.jsonl`. From the repository
root with PYTHONPATH set to `src;tests`, `python -X utf8 src/rust/crates/car-tray/tests/record_plans.py`
recreates it from SurfaceJob.menu and SurfaceJob.tip. The generator supplies a
synthetic waiting task and a fixed time in memory. It never runs the screenshot builder.
There are 60 menu and 120 tip plans in five locales at four scales, 420 menu
placements, keyboard, numbering and accessibility answers, plus the full and
short tooltip text for 396 cases across 22 catalogs. The measures are the
reference tests' recorded stand-ins. No live reference program was run.

The following need visual or native acceptance by the main session before shipping.

- DirectWrite measures and paints on the WIC bitmap. The GDI font fallback based on
  the sample letters, side bearings, x-height, line breaks, ellipsis and antialiasing
  may differ. The layout tests hold these metrics fixed. They prove no pixel match.
- W1c paints the tray menu. Confirm its shadows, border, arrow, disabled and hot
  colours, dotted check, motion, and RTL under each design and High Contrast.
  The tip uses the popup-size 4.5 DIP light, saved background band, day shapes at
  time zero, rounded clipping, scene fade and meter wells. Rasterization of the
  arc ends, scene glow, ellipse, clip, subpixel edges and depth needs comparison.
- Platform Access provides UI Automation and menu events. The C# OBJID_CLIENT
  MSAA object is not reimplemented. Verify screen-reader announcement, native
  focus handback and submenu traversal. Explorer handshake, fallback theming,
  overflow, session changes and the actual companion DLL have no live proof here.
- Run the ignored platform tests `ui::host_window::tests::posted_wake_ends_with_the_owner`
  and `ui::tray::layer::tests::layers_start_hidden_and_drop_their_classes` under
  gui_lock. The platform UI run excludes `ui::access::tests` because it uses
  real hidden HWNDs. No tray icon or visible window was shown.

## Checks in this worktree

- `cargo test --locked -j 2 -p car-tray` passed 24 unit and two comparison tests.
  `cargo test --locked -j 2 -p car-platform --features ui --lib -- ui:: --skip ui::access::tests:: --test-threads=1`
  passed 100 with 36 ignored. The real DLL and Windows shell were outside the test.
- The tray binary built. Workspace formatting, Clippy with warnings denied on
  both crates, the advanced all-target check, groundwork, Rust structure, panic
  boundaries, fastcheck parts, Windows languages and the Python word scan passed.
  Three launcher comparisons and one resource check lacked built artifacts.
- `python -X utf8 -m unittest test_rust_deep_threads` reports the two ordinary
  thread starts in `src/rust/crates/car-window/src/bridge.rs` line 433 and
  `bridge/process.rs` line 42. Both are present at a26025de8. W2a owns those
  starts. No exception was added to the check.
