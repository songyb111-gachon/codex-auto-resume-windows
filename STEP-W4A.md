# W4a part one — the Rust installer window for v0.6.29

The C# setup remains the shipped program. The standard workspace now has
`src/rust/crates/car-installer`, a library below `car-window`. It uses
`car-brand`, `car-machine`, `car-platform` with UI, `car-ui` and `car-words`.
The graph, ranks, surface and send guards, groundwork table and standard
lock include it. All drawing and platform changes are local to this crate.
There is no installer binary, new archive member or dependency from a
shipping program. No W4 test-ledger row is retired by this step.

## Source by source

| Source | Here | Next part or caller | What falls away |
| --- | --- | --- | --- |
| `src/gui/InstallerFlow.cs` | `flow.rs`, `words.rs`, `notes.rs`, `progress.rs`, `lines.rs`, `runner.rs`. Pages, defaults, switches, notices, step and count parsing, end codes, refusal text, changelog formatting, handover protocol and the clock that excludes reading Notes. | Supply observations of the selected home, verified archive, installed edition, kept records, account state, owned shortcut and stored language. Read the localized changelog if present. Check ownership again before changing a shortcut. | WinForms types, a second locale list and the C# JSON reader. Catalog words and language resolution come from `car-words`. |
| `src/gui/InstallerWindow.cs` | `window.rs`, `pages.rs`, `sheet.rs`, `view.rs`, `input.rs`, `language.rs`, `reveal.rs`, `native.rs`. Two cards, heading, edition, light, own caption, seven pages, numbered points, rules, step marks, fill, log, warnings, answers, focus, keys, access names and result. | The application loop, owner lifetime, worker, system settings, icon resources, Guide action and editor context menu. Track the foreground setup peer while a Dashboard run waits. | WinForms layout, child handles, the composited redraw workaround, private animation timers and bitmap covers. A page changes in one frame. The source changes the step marks in place and uses the header light for the result. There is no separate animated success glyph. |
| `src/setup/window/SetupWindow.cs` | `Flow::setup`, interrupted-install inputs, presets and maintenance choice. The window receives notes and progress and returns answers and effects. | Read the app marker and manifest, verify files, supply the installation look, implement the run, post-install shortcut action and Dashboard launch. Map a cancelled setup before a run to 47. | The C# runner delegate and duplicate form wiring. |
| `src/setup/window/Setup.cs` | Only the codes and output the window understands. | Entire program entry, digest before parsing, ZIP and resource checks, held temporary directory, unpack, hooks, arguments, exit and cleanup. Keep the silent path independent of UI construction. | The managed loader and .NET configuration disappear only when the executable is replaced. |
| `src/gui/SettingsRemove.cs` | Direct removal starts at Confirm and uses the shared purge answer, run, log and result. A kept uninstaller has no unpack step. | The Dashboard entry, copied program, validation of the kept script, cleanup and silent uninstall path. | A separate removal view is unnecessary. |
| `src/gui/SetupHandover.cs` | `Flow::progress_window`, `lines::relay` and `handover_line` cover the three requests, already verified steps, final line and missing end. Success closes after filling. Failure keeps the log. | Feed UTF-8 lines, append the handover summary, forward the code, bind the owner, find the other window and return on failed handover. | No second progress form. |
| `src/gui/SetupStart.cs` | Refusal, blocked-file and handed-folder recognition. A folder in output is a display observation only. | Validate the agreed source, held download, token, executable and switches. Grant foreground, start once, return the PID and actual exit and handle timeout. | Consolidate the launch gate shared with version picking. An observed log path never authorizes a start. |
| `scripts/build/motion/InstallerRender.cs` | Feature `render-job` and example `installer_job` consume the job from `scripts/build/make_install_motion.py`. They use the window's own flow, layout and controls on a bitmap, including frame times, pointer states, counts, fill, cuts, bounds, RGB deltas and optional stills. | W4b can point the picture caller at this example after reviewing the differences below. | Parking window, capture hooks and the picture-only C# worker. No picture code is enabled in the normal library. |

The milestones were transcribed by hand in source order. The Rust tests
reconstruct the 40 C# constructor rows, including prefixes, percentages
and repeated steps, and compare them directly with `InstallerFlow.cs`.
The 18 active messages and 17 list names also compare with its English
tables. Retain an independent copy of those expectations before the
eventual removal of the C# source. The protocol consumed from
`src/setup/rust/install.ps1` remains unchanged. Only a recognized count
leaves the log, even when it belongs to another step. Counts stop at 99%.
Only a successful end requests 100%. A skipped step cannot earn a check.

## Connecting the next part

* Construct `Facts` from the run's actual observations. `Facts::kept` takes
  ordinary non-link records from the reader. `Facts::pending` uses the app
  marker and manifest presence. Set the notes for an upgrade before
  showing Options. The update runner may call `Window::ask` once. A pick
  starts directly on Progress and never asks for notes or approval again.
* `Native::prepare` takes the receiver, fitted room scale, work area, theme,
  motion and icon pair. Keep the icon handles alive. `Native::show` submits
  the first progress frame before returning Start. Route events and UI
  Automation requests on the UI thread. Dispatch effects outside window
  borrows. A worker receives the plain answers and `Flow::switches`.
  The original arguments still determine whether the program is silent.
* Drain `runner::Run` through `Native::deliver` on the UI thread. Preserve
  the queue across lost handles. The 30 ms delivery interval, 20 ms
  budget and coalesced unpack shares are independent of the animation
  clock. Feed real lines and shares, then the code and fresh shortcut
  observation. Drive `Native::tick` from the shared clock, respecting its
  pace and the bar's wakeup. Deliver shortcut results through `changed`.
  The toggle keeps the room for the log. Step changes keep the editor.
* Supply close reasons when known. EndSession may close a running window.
  A person's close on Notes answers Later. A running install warns and
  stays. An owned modal Finish survives an owner or task-manager close.
  Observe the peer every 250 ms and restore after 10 seconds alone or
  immediately on a failed run, as in Follow. The native message loop and
  that observation belong to the next part. Start document-bearing
  workers through `car_machine::stack`. The only program here is the
  headless example, which uses `run_deep`. There is no new product timer
  or thread to register for repeat coverage.
* W4a part two owns the setup binary, both uninstall entries, hooks,
  `-Silent`, `-Answers`, `--loaded-modules`, `--unpack-into`, the script
  handoff and the exit table including 40–47. Keep console children
  hidden. Preserve the existing start chain without adding PowerShell
  launch sites. Check the real transitions and loaded modules in a VM.
* W4b owns the embedded archive and digest, icon, version and DPI-aware
  asInvoker manifest, System32 loader policy including
  `/DEPENDENTLOADFLAG:0x800`, signing policy, reproducibility, budget,
  bootstrap, winget and release checks. Packaging and edition lists are
  untouched here.

## Dashboard boundary

Let `car-window` depend on the library when its caller is ready. Replace
`versions/progress.rs` with this progress window and share the installer
headline in `versions/words.rs`. Keep listing, offers, version comparison,
the deletion threshold for older releases, pick flags, conversion text,
failure tails and the outcome that closes the Dashboard with the caller
in `versions/parse.rs` and `words.rs`. The installer owns the threshold
constant and the fact that accounts can be offered for deletion only
when leaving the advanced edition with saved accounts.

Move the reusable account probe, refusal and validated single start from
`versions/setup.rs` into the next installer part. Extend its current
another-version path to update. The caller retains its confirmation,
unsaved changes and outcome handling. Resolve the distinction between
the C# gate's `no` before agreement and the W2e gate's `refused` for an
invalid request with the bootstrap owner. Never turn a refused start
into a retry. No launcher or fallback is implemented here.

## Limits of this proof

The W1 top-level `Kind::Main` has Windows sizing and maximize styles.
The installer plans a centered 600 × 600 client at scale one, grows for
measured content, and disables the maximize caption action. The platform
has no fixed, unowned, taskbar top-level kind equivalent to FixedSingle.
It also gives one Close event for several sources. The precise native
style, close provenance and owner visibility need platform integration
before shipping. The language list uses the available client as its work
area. Test monitor edges, live keyboard and IME, UI Automation, high
contrast, actual icon lifetime and owner transitions in the hosted window.
The source does not settle these Rust host choices or an acceptable
pixel tolerance. No window was shown. There was no setup, bootstrap,
install script, registry write or live clipboard test.

## Checks in this worktree

* `cargo test --locked -j 2 -p car-installer` passed 19 tests with no
  skips. They include a bounded stand-in run, failure, refused user close
  and shutdown at every distinct step, late output, shortcut refusal,
  maintenance, consent, Notes, the handover start, fill and result.
* `tests/audit.rs` in the crate measured 28 page cases with DirectWrite
  for each of 22 locales, scales 1, 1.25, 1.5, 1.75 and 2 and fitted text
  factors 1 and 1.5. Each geometry was audited with Soft, Classic and
  Plain in light, dark and high contrast. All 55,440 checks passed.
  The metric includes the fitted text factor once. The shared editor
  needs at least 96 DIPs in addition to the four-line constraint.
* `cargo clippy -j 2 --locked -p car-installer --all-targets --all-features -- -D warnings`
  and `cargo fmt --all -- --check` passed in `src/rust`.
* `src/rust/tools/check_groundwork.py` passed. The four unittest modules
  `test_rust_structure`, `test_rust_panic_boundaries`, `test_rust_deep_threads`
  and `test_repeat_coverage` passed 87 tests.
* The main session supplied 18 C# jobs. Each copied job wrote to a
  separate Rust scratch directory. `window_jobs compare` with `--pass 8`
  reported differences in all 18 sets, exit 1. All 154 frames agreed on
  page, index and 900 × 900 client, all 90 bar values agreed, and all 36
  log rectangles and native-bar reference rectangles agreed. The latter
  describe the C# clip for consumers. The Rust editor draws its own bar.
  Ten Korean log extents differ by one line. The observed scroll triples
  were 0/8/7 and 0/13/12 in C#, 0/7/7 and 0/12/12 here.
  The jobs did not ask for forward-button bounds. No pixel parity claim.

| Frame | Count | Pixels differing by more than 8 in any channel, min–max |
| --- | ---: | ---: |
| Welcome | 18 | 5,068–11,944 |
| Options | 10 | 3,818–9,574 |
| Progress with log folded | 72 | 3,293–11,300 |
| Progress with log | 18 | 21,193–27,840 |
| Finish with log folded | 18 | 3,457–5,124 |
| Finish with log | 18 | 29,297–38,630 |

The total was 1,605,905 of 124,740,000 pixels (1.29%). The largest
differences are on frames with the editor. In the English light sample
the Rust log starts about five device pixels earlier. Text rasterization,
the gap before the edition and the light also differ. The references
sample long holds. They cannot establish intermediate-frame equality
between the shared glide and the C# 16 ms timer. No reference or shipping
picture was changed.
