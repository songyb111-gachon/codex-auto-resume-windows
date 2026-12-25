# W2a · Dashboard and Settings shell · v0.6.29

`src/rust/crates/car-window` owns the standard form and the program entry. The library accepts a `WindowPlug`. The binary selects `NoPlug`. Neither is in the payload. Keep building the C# window until the pages, installer entry points and visual acceptance are complete.

## What crosses a process boundary

* `start::ORDER` records the order of the decisions in SettingsApp.Main, including the slots still reserved. Parsing runs before any Windows operation. Unknown switches return 2 without showing a window. A known switch with a malformed value keeps the last valid value as in ParseArguments. An unavailable core returns 1 with the existing installation message. A peer that took the request or a successful relaunch returns 0.
* The main class is `WindowsForms10.CodexAutoResume.Window`. Only that class has the released prefix. W0 owns the 512-byte UTF-16 WM_COPYDATA reader, the CARP mark, OPEN answer, same-program check, 3 s timeout, foreground rules and cloak. The shell accepts a page or a Pending row request after its first presented frame. The W0 reader ends text at a NUL. WindowReopen reads the supplied length. Released writers send the length without a terminator.
* A replacement carries the current page and section, normal bounds, measured frame, maximized flag, preferences, generation, focus, edition arguments and applicable outside/late flags. The old window holds input and pauses its data clock. The pump continues. Poll every 50 ms for a frame free of the application cloak. Close at 10 s if the process is still alive. An early exit releases the hold, resumes the clock and remembers the declined look.
* The platform Shell and local WMI paths are limited to the current executable. WMI is for an unavailable desktop Shell. Access denial, policy refusal, cancellation and a failed ShellExecute end the attempt. The original HostApp.Relaunch tried WMI on any false ShellRun. A failed relaunch keeps the package family for Diagnostics.
* The only bridge program is `app/bin/codex-auto-resume.exe`. One owner thread deals requests to `bridge serve`. Reader and writer workers carry lines, never decide retries or touch controls. An epoch rejects stale pipes. A 30 s late answer has another 60 s. The caller can time out while the pipe remains usable. Only the same read with no intervening action may join it. Replacement for silence requires 300 s age and 30 s of actual waiting. One polling slice counts at most a second across sleep.
* After three failures ordinary calls use a 60 s one-shot until the five-minute probe. Explicit one-shot work has 180 s. A sent action never falls back. Edition requests report reconnecting. `bridge/tests.rs` checks the action names against Dashboard.cs and replays the recorded bridge envelopes. The process tests use two anonymous pipes and a stand-in, with no installed program.
* Keep the library free of Windows bindings, unsafe code and dependencies on control, store, Codex, engine or watcher. Use only `car_surface::wire` from car-surface. `car-policy` is transitive. The future W4 edge goes from the remove and setup-progress arms of `app::run` to car-installer. Both arms recognize their formats and currently return 1 without running anything.

## Requests in submission order

Times below use the window's monotonic clock. The controller produces a queue. Completion order can differ, particularly when a call goes one-shot. The initial page does not wait for describe to finish. A fresh dashboard is less than 2,000 ms old. A read already in flight normally absorbs another request for it.

| Trigger | Commands and conditions |
| --- | --- |
| Construct | `strings` once. Wait up to five seconds. A successful late non-English answer can request one marked replacement. |
| Load | `describe`, then show the requested page using the rows below. Only a successful describe schedules `settings`. |
| Overview, Pending, History | `dashboard` if absent or stale. A row request is passed on to Pending after the read. |
| Statistics | `statistics`, then `dashboard` if absent or stale. Initially 7 days, then 30 or all. All sends an empty object. |
| Diagnostics | `plugin-copy` → `state-access` → `host-app` → `compatibility`, then `dashboard` if absent or stale. Skip the four while the compatibility read is in flight. |
| Settings | No page-entry dashboard. With editors ready, General asks `power-action`, Advanced asks `home-suggestion`, the other sections ask neither. |
| Editors | On-screen build asks `status`. At completion ask the visible card, then `status` even if another page is current. W2d must move those calls to the actual build milestones. |
| Continuation | `preview-continuation` after 350 ms without another edit. The editor supplies the payload. Ignore superseded replies. |
| F5 | `dashboard` on any page, followed by Statistics or Diagnostics reads if applicable. |
| Every fifth one-second tick | As F5 except Settings asks only `status` for unseen flags. |
| Every second tick | After the fifth-tick work, ask `settings` on a changed stamp once settings have loaded, outside a busy action, read or reopen. Observe the look without replacing edits. |
| Active with unseen failure or unconfirmed submission | `failure-seen` once in flight, at least ten seconds apart. Then `status` on Settings or without a snapshot, otherwise refresh the dashboard after change. |
| Change while reading | Discard the superseded dashboard and ask exactly once again. The statistics period does the same for its latest selection. |

### What survives a failure

| Input | Result for the page |
| --- | --- |
| One dashboard part fails | Keep the other parts. A missing status preserves the previously known enabled state. No counts from unreadable Pending. Failed lists give the unavailable reason, or upgrade pending if indicated. A failed week has no figures. |
| Whole dashboard fails | End its wait, clear snapshot, status, enabled state, unseen flags and statistics. Show unavailable. Keep settings and card results. |
| Settings or describe fails | Hold the load error and returned detail until a new status replaces it. Failure-only polling never clears it. |
| Standalone status | Use its own header without mixing in pending rows. A failed status makes the header unavailable. Failure-only polling changes unseen flags alone. |
| Card or supplement fails | Keep the last power and home answers. Remove a failed supplement's result. Keep live compatibility separately until 4,500 s on failure. |
| Work in progress | Count actions and card reads separately. Both affect the header light. Actions immediately refuse buttons, with the W1 busy hold of 150 ms for the look and pointer, immediate under reduced motion. A card read keeps buttons usable. Taskbar activity has its own failure and attention precedence. |

## C# ownership

Paths in the first column are under `src/gui`. Names group related overloads, handlers and helpers.

| Source | In W2a or reused from W0/W1 | Later work | Falls away |
| --- | --- | --- | --- |
| SettingsApp.cs | Main order, TakeOwnTaskbarIdentity, Bridge availability and Call, AskStrings, AdoptStrings, TakeLateWords, OpeningPlace/Screen, display and text sizing, SettingsForm frame, BuildHeader, BuildFooter, BuildVersionPill, TabWidthAt, FitVersionPill, PillToHeader and taskbar identity. See start, app, header and hero. | W2d BuildColumns, FitSections, ShowSection, dirty Save and Restore, footer reveal with actual editors. Still needed are the special day scenes, VersionPressed, hint, eggs, light sweep, render and profile hooks, durable UiFaults reporting and first-input checks. W4 owns remove and progress. | CLR switches, font warming, WinForms buffering, Pad, docking, layout suspension, handle recreation and Application.Run. |
| WindowJson.cs | Parse, Escape and Write use car-machine JSON. Envelope, Reply, Strings, Dashboard and StatusSnapshot use wire. | The old StringsCache key, stamp, stored preference, preferred language check, disk read, write and refresh are absent. Verify startup latency before deciding on a cache. | The handwritten JSON parser, writer and string scanning. |
| WindowReopen.cs | ParseArguments, RowDialogRequest, ParseFrame/Bounds, IsFocusName, ReopenArguments, PlaceOnScreen, InvisibleFrame via W0, Observe, Remember, CheckReopen, generation and late limits, open requests, foreground, behind, first frame, AwaitWindow and FinishReopen. Scale decisions and bounds have pure tests. | W2d Dirty, WatchEdits, FollowPanelTheme, ChangesJson, save note and editor focus. Pending owns row-dialog opening. The installer/update seat owns unsaved notices, update event ownership and CloseForUpdate. Check restore on multiple monitors. | WinForms WndProc, P/Invokes, BeginInvoke and worker sleep. W0 handles a DPI change in place. |
| HostApp.cs | Decide, Inside, parent and package lookup through platform kernel, Arguments and Quote through cmdline, Relaunched, Relaunch, ShellRun, WmiRun, window search, same-file handover and ordering through desktop, handover and peer. | Installer callers of StartInFront and HandFront, live container, foreground and other-desktop verification. | Reflection, hand-declared COM interfaces and duplicate process enumeration. |
| CoreExe.cs | Path is `start::core`. | No remaining path logic. | Assembly-relative path helper. |
| Dashboard.cs | PersistentBridge queue, Ask, Call, CallAdvanced, CallOnce, TakeTurn, Send, Hear, Silent, replacement, stop and reconnect policy. BuildDashboard, ShowPage, MarkTab, NavButton and edition hooks use pages, plug and W1. | W2 pages supply list rows, notes, skeletons, tips, chart, gates, cell drawing, active-page updates and dialogs. Integrate incremental preparation when there is content to build. | Raw envelope member scanning, WinForms paint handlers, double buffering, row suspension and nested layout passes. |
| DashboardPages.cs | BuildOverview, BuildPending, BuildHistory, BuildStatistics and BuildDiagnostics each have their own empty host and request dispatch. | Overview is next. PendingSteps, recent rows, watcher action, History, statistics chart, DiagnosticsSteps and cards remain with their pages. | Manual disposal of WinForms controls. |
| DashboardData.cs | StartClock/StopClock, RefreshNow, RefreshAfterChange, Reread, ApplySnapshot, MarkUnavailable, UnreadableReason, PendingCounts, SetBusy, SetCardRead and worker delivery through Data and the Waker. Header and taskbar also use DashboardActions and SettingsPage rules. | Pages own duration and usage wording, countdown labels, lists, selection, retry eligibility, history filters, period dialog, sorting, timeline, confirmations and actions. Still capture hooks belong to the proof seat. | Dictionary casting helpers for typed parts, WinForms timers and cross-thread control invocation. |

## Where the next work attaches

* `pages.rs` lists `overview.rs`, `pending.rs`, `history.rs`, `statistics.rs`, `diagnostics.rs` and `settings/mod.rs`. Each builder gets a Tree, its host id and Data. Set the host style before adding children. Use logical coordinates. The tree mirrors once. Keep Pending and History as flat hairline rows.
* The shell builds the visible subtree. Add page-specific update and input handling when the first populated page lands. Header updates currently change only the header. Rebuilding on every tick would discard selection, focus, scroll and in-progress edits. No actions are attached to the empty Save, Restore or pill handlers.
* Provide the edition label through `WindowPlug::hero` until status supplies it. The standard window reads the local manifest version without looking for another edition's files. The plug and ListExt are empty hooks. Wire additional page names into selection and reopening when introducing edition pages.
* W0 owns the main frame, cloak, message queue, window ownership and UI Automation provider. Use the same pump for owned dialogs and keep their owner held while minimized. A hidden or covered owner is not a close event. `Window::hold_input` shares the dialog hold count for replacement. The hidden provider test requires gui_lock.
* `car-platform/ui/desktop.rs` adds per-process identity, pointer monitor, local calendar, animation and contrast queries, missing-core notice, UIA connection and the desktop relaunch paths. The WMI feature is scoped to ui. Taskbar additions load and install the original two icon sizes. A raw-window unit test pins the main class. `car-ui/tree.rs` adds arrange_slots for exact header and page rectangles with the existing layout pass, scaling and mirroring.
* `scripts/build/rust_release.py` collects the stamped C# artifact. No wildcard payload collection of this workspace binary was found. There is no standalone test_rust_size_budget module in this tree. The workspace and no-send guards include car-window. The advanced dependency set excludes it.

## Limits of this proof

The no-window audit uses DirectWrite, the W1 tree and chrome checks for every catalog, all six pages, all three designs in light and dark, 1000 × 618 and 800 × 420 at 1× and 2×. It checks the settings note and a separate wide-pill transition. It cannot settle pixel equality with GDI, type baselines, the edges of shadows, actual system caption metrics, animation timing, taskbar scaling, high contrast on a desktop, combined Windows text and monitor scales, or the first frame seen on a monitor change. The live shell uses the fitted text factor in the drawing scale. It has no day artwork beyond the day-aware W1 controls. Behind takes precedence over maximized on a combined after-update request. The W0 frame helper accepts measured borders through 64 px while the released arguments accept 99.

No installed product, native window, desktop relaunch, monitor transition, screenshot, or actual bridge process was exercised. Run the ignored hidden test with gui_lock in the main session. Compare the filled Overview with the shipped C# window there. Keep screenshots, wire goldens and release inputs unchanged in this step.

## Checks in this worktree

The guarded Windows sandbox used offline Cargo with two jobs and the no-real-world test switches. Commands below are relative to `src/rust` except where the directory is named.

| Check | Observed |
| --- | --- |
| `cargo build --locked -p car-window --bin CodexAutoResumeSettings -j 2` | Linked the unshipped debug binary. It was never launched. |
| `cargo tree --locked -p car-window --prefix none` | Six direct project edges and transitive car-policy. No send path. |
| `cargo test --locked -p car-window -j 2` | 35 passed. One hidden main-frame test ignored. Golden replay covered 171 replies and 10 framed replies in 52 files. |
| `cargo test --locked -j 2 -p car-ui --test layout --test mirror --test catalogs` | 19 passed. The fixture writer record was ignored. |
| `cargo test --locked -j 2 -p car-platform --features ui --lib -- ui::peer:: ui::screen:: ui::taskbar:: ui::desktop:: ui::window::raw::` | 14 passed. Both message-only taskbar window tests were ignored. |
| `cargo fmt --all -- --check` and `cargo clippy -j 2 --locked -p car-window -p car-ui -p car-platform --features car-platform/ui --all-targets -- -D warnings` | Both passed. |
| `cargo check --locked --all-targets -j 2` in `src/advanced/rust` | Passed. |
| `python -X utf8 src/rust/tools/check_groundwork.py` at the root | 19 standard and three advanced crates passed. |
| `python -X utf8 -m unittest test_rust_structure test_rust_panic_boundaries` at the root | 81 passed. The pre-existing reminders to lower unrelated line-count pins remain. |
