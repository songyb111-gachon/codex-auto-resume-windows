# W3d • Advanced features

This is a separate, unshipped executable. Build in `src/advanced/rust`. The default target directories are independent. Even with one CARGO_TARGET_DIR the window targets use different stems, CodexAutoResumeSettingsAdvanced and CodexAutoResumeSettings. Only a future packaging step should give the advanced file its installed name. The lock adds the window and its two previously unreachable local dependencies car-window and car-ui. Enabling platform UI records the already locked windows-core and windows-numerics edges. No new external version, archive, manifest, size allowance or edition list.

## Handoff

| Dashboard partial | Destination |
| --- | --- |
| DashboardBuilt, EditionPageNamed, EditionPageFor, EditionPageSteps | Advanced.pages, PageSpec factory, Features.build. Book remounts the visible page. No WinForms hidden controls, idle preparation, redraw hold, cache file or hash of Python files. |
| ArgumentParsed, ReopenArgumentsWritten | Advanced.argument and reopen_arguments. Page and focus survive. The checked capability and chat target are each consumed once via take_target. W3e takes chat on its first build. |
| TabsHeld | W3e supplies Chat visibility and room. Shell needs to measure both held labels and wrap on narrow screens. |
| SnapshotApplied | The mounted page follows Data.snapshot_revision. W3e supplies Runs, Feed, GoalTries, reset counts and pending updates. |
| HeroTold | W3e Chat through hero. |
| PendingBuilt, PendingButtonsBuilt, PendingButtonsUpdated, HistoryButtonsBuilt, HistoryButtonsUpdated | W3e ListExt.parts pages and their update methods. |
| CellsWritten, ListRowsJoined, EditionRowOpened, ClearHistoryPressed, TimelineLineWritten | W3e ListExt.cells, join, open, clear and WindowPlug.timeline_line. |
| UsageAsked, UsageNoted, OverviewRoomAsked | See Early and Fleet below. |
| RenderStateNamed | Page.render. W3e adds the Chat branch. |

The advanced bridge is the source of all capability rows, policy, state, dependency proofs and localized text. W3e can extend Features.more for the extra reads (Resets, KeepGoing, PromptQueue, PowerTasks, Wordings), frame.cards for controls and Features.receive for replies. Keep one in-flight read per tag. A stale approval can never be used for another feature. No page thread or timer. Book and Data own the bridge and tick. No new repeating worker for repeat_coverage.json.

Shell requests for the other seat

* Header uses Data.word for every tab. Use plug.tab_text before this lookup on edition tabs. Load the edition words before exposing the tab. The current host does not ask for edition data until a page is shown.
* Request.arguments appends edition arguments. Put the edition page first to match C#'s exact argv ordering. Check the peer and focus filters and the footer on edition pages. Keep standard allowlists unchanged.

* Mount diagnostics_cards under the Diagnostics stack and drain take_read after usage_asked. Route the answer through the normal edition read path. The refresh of an early check is a read.
* Consult hold_reopen before replacing a window. Report check and send set it until the job ends. Keep sending page ticks to a page with a running job while another tab is up. The current Book sends them only to the mounted tab and its extension.
* Share the provided flag handles for the lifetime of one window. The Overview extension warms the listing until the shell has a startup path for all tabs. Keep feed refresh once per window. Overview hosts the status fact and Other PCs. To match C# exactly, make a slot in Right now for the status fact and share the last list, statements and Fleet reply between the two pages.
* The page has its own footer. Keep calling Page.update after shell placement so frame::fit can assign the measured slot above that row to the list and the stack. The first update at mount has no viewport yet. Resizing and restoring the selection need the second one.
* W3e adds its read continuations after the watch log, skipping the log for actions. In C# order the continuations are Wordings, Telegram, API, Accounts, Fleet, Power Tasks, Account, Analytics, Courier, Prompt Queue, Keep Going and Resets. They are conditional. The two account reads both apply to a standing account_switch. Add Examples in About, Runs and Chat after Send now, then Resets, Keep Going, Courier, Queue, Analytics, Account, Power Tasks, Accounts, Fleet and Remote before Choices.

## C# ledger

All names below are under src/advanced/gui. Replacement modules are under src/advanced/rust/crates/car-adv-window/src. All WinForms child disposal, drawing events, nested message loops and per-control timers fall away. The page uses the host's retained tree, clock, native file chooser and dialog session. None of these changes switches the shipped implementation.

| File | Implemented | Boundary or outstanding work |
| --- | --- | --- |
| AdvancedPage.cs | lib, page, model, frame, arm, options, rules, dropdown, input, wrap. Two measured columns with bridge order, chip state, selected feature, fixed commands and scrolling stack. Policy, grades, warnings, tried counts, dependency proofs, changed-statement retry bound, refusals, hourly pause, samples and watch history. | No separate category registry in the C# list. Header, startup and persistent words cache as above. Page redraws on changed data. W3e supplies Examples and the remaining special cards. |
| AdvancedKeepOn.cs | keep_on and arm. Explicit keep, confirmation choice, policy for sending again, release, waiting rows and confirmed Send now by interruption id. | No sender or watcher here. Buttons request bridge actions. |
| AdvancedEarly.cs | status, lib. Early result and time wording from the snapshot, plus the manual read hook. | Pending integration needs the shell callbacks. |
| AdvancedAnchor.cs | status and usage. Fixed, last attempt, tokens, retry, stopped and no occasion, clock options and log tool. | Host owns opening the log dialog. |
| AdvancedReport.cs | report. Editable login, exact text and digest, Save, check, checked writes, web steps, send gate, partial writes and job polling. | Reopen hold and ticks off the page need the shell. Read-only lines use the log editor. The native chooser contract has no JSON filter or overwrite setting. |
| AdvancedUsage.cs | options and usage. Percentages, time and number dialogs, previews, custom wording, line endings, blank reset. | Host file and dialog behavior has only been exercised through requests and layout. |
| AdvancedCourier.cs | courier and fleet. Channel fields, ports, tests, replace, forget, pairing, last event rule, status feed. Password editors start empty, are dropped on save, expose no public value and are never populated by render jobs. Only channel and pair are retained by the action. | No live Credential Manager, bot, SMTP, webhook or feed test. Feed fact placement as above. |
| AdvancedAnalytics.cs | analytics. Pace, lifetime route, project expansion, conversations, totals, CSV requests. | Native file chooser has no filter field. No filesystem export in tests. |
| AdvancedAccount.cs | account. Plan, address, switch, restart and delay choices, status reads. | Reads on page ticks. |
| AdvancedMeter.cs | meter. Per-profile remaining usage, time span, unavailable and low amounts and measured tracks. | No captured comparison with GDI. |
| AdvancedAccounts.cs | accounts. Current and saved accounts, read countdown, progress, add, save, selected and all deletion, switches, address visibility. | Full address switch is in Choices. Polling pauses off the page. |
| AdvancedFleet.cs | fleet. Folder, alias, validation, save and refusal, overview peer states and old counts. | Shared Fleet reply and slot placement as above. |
| AdvancedRemote.cs | remote. API state, host choice, token rotation, Telegram state, pairing and supported commands. | Private copy is disabled. The current car-platform clipboard has no suppression of history, monitors and cloud sync. Supply that primitive before enabling either copy button. No public clipboard fallback. |
| AdvancedLocalProof.cs | status. Local evidence lines and unavailable case. | Diagnostics slot pending. |
| AdvancedPageAudit.cs | audit and tests. Real W1 page controls, measured extents, focus and names, command order, refusal and scripted replies. | The old reflection driver, WinForms lifecycle and screen probes are not included. W3e owns other pages and dialogs. |
| AdvancedRender.cs | render. Select capability, recorded report build and check, validated custom number, show report or choices, scroll and glide. No wall-clock waits or live requests. | Shell needs to drive Book.render. W3e handles Chat. No pictures produced. |

## Bridge transcript

The table omits the advanced- prefix. Empty parentheses mean an empty JSON object. Optional entries depend on the previous reply. A fresh list follows ordinary writes including refusals. A separate read after a channel or account operation is scoped to that card. Action arguments below are field names in request order.

| Flow | Requests in order |
| --- | --- |
| Opening | words(locale) → list() → optional feed-refresh() once if armed → statement(capability, locale) → optional rules() → optional samples() → watch-log(capability) unless action |
| Tail selected by feature | wordings(capability), remote-pair-state(), api(), accounts() then account(), fleet(), analytics() or courier() |
| Consent | statement for each missing requirement → arm(capability, state, revision, generation, engine_version, warnings, optional also, optional keep_on). Each also item repeats capability, revision, engine_version, warnings. A stale proof needs a fresh answer and a fresh choice. |
| Off and keep | disarm(capability), disarm-all(), keep-on(capability, keep_on, send_again, optional generation and confirmed), send-now(interruption_id) |
| Choices | option(capability, key, value, generation), ceiling(global_hourly, generation), wording(capability, key, words, generation), rule-add(tag, status_from, status_to, category, generation), rule-remove(rule, generation) |
| Sign-in | account-switch() or account-restart(now) → account(). accounts-read(), accounts-add(), accounts-save(), accounts-switch(id) or accounts-delete(id or all) → accounts(). Delete in order, stopping on refusal. |
| Local changes | fleet-save(alias, folder, generation), analytics-csv(days, path, replace), api-token-new(), remote-pair-start() → remote-pair-state() |
| Notifications | courier-save(channel, url and optional token, or token, or host, port, user, password, from, to, or pair) or courier-forget(channel) → courier(). courier-test(channel) updates its own result. |
| Report | report-build(login) → report-job(job) until settled. report-save(sha256, path). report-check(sha256) → report-job(job). Only after check and the exact word, report-send(sha256, writes, word) → report-job(job). |

The standard bridge goldens contain no advanced page transcript. audit.json takes the account, saved accounts, analytics, fleet and both report examples from src/advanced/tests/pagecase.py with a fixed time and synthetic thread id. The unit tests drive typed bridge replies and compare emitted commands and compact arguments. The table also includes source comparisons. No byte-for-byte claim for every scenario, no C# process, no GUI and no external writes.

## What the source leaves open for integration

* The standard catalogs have no page.nav. A tab shell that only calls Data.word cannot label it. The host has to use the plug's translated caption before fitting the strip. The page cannot supply a safe installation key for the old source cache from a View.
* car-window owns editor routing and standard prompts. The edition uses its public controls with a local adapter for Settings' private dropdown, number input and separate switch caption. No car-ui files changed. app::run still owns startup, peer arguments, UI Automation, tabs and reopening.
* Bridge data drives the option rows. These bounds are key slots for the retained controls, not a source of capability state. There are 32 option and saved-profile slots apiece, 64 waiting and project slots apiece, 31 notice bits and ten rule buttons. The current project and rule limits in the Python control and choices modules are 50 and ten. Check any higher limits with the shell seat before shipping. Longer arrays than the slots would need additional keys.
* The repeating work uses Message::Tick and existing bridge dispatch. The ceiling waits 700 ms after editing, report jobs request their next read at one second, accounts at two seconds and the Overview Fleet list at 60 seconds on snapshot changes. No detached document worker, system timer, new Rust thread or new repeat_coverage.json entry.
* The packaging table in scripts/build/rust_release.py maps the advanced GUI from the C# build. A workspace build can compile the Rust candidate, but its distinct executable name is absent from the payload table.

## Checks

The fixture and scripted tests build request effects in memory. All 45 distinct literal AdvancedCall names in the listed C# files have a Rust counterpart. That name comparison does not verify arguments. See tests.rs for ordered read tails, stale and failed proofs, refusals, selected deletion, wordings, feed, credentials and the report job sequence. The report rendering test mounts the real Layout and Book, checks the mirrored 784-DIP shell and uses only supplied answers. No screenshot job or image write is required.

The retained-tree audit covers 22 catalogs and 55 states per catalog (53 name keys, the second report and the unread list). For each state it pairs all five display scales from 1 to 2 in quarter steps with both text sizes, rotating styles across those ten pairs. All states also run together in the baseline skin. A separate pass rotates the open feature through all 1,980 language, design, light, DPI and text combinations. The combined checks visited 15,136 page layouts. They do not run the full 108,900-state Cartesian product. The listing and statement fixtures exercise the controls and catalog, not every real registry answer. This does not certify pixel, focus, native clipboard or live bridge parity.

In the guarded offline worktree, cargo test --locked -j 2 passed 31 tests for car-adv-window and 165 for car-window. Standard ignored hidden_main_installs_the_provider_and_names_caption_commands, which needs a real hidden window and the GUI lock. Both workspaces passed cargo fmt --all -- --check and cargo clippy --workspace --locked -j 2 --all-targets -- -D warnings. No install, release build, screen capture, live desktop, new thread or GitHub action was used.

check_groundwork.py accepted 20 standard crates and four advanced crates. The Python runs passed all 87 cases from test_rust_structure, test_rust_panic_boundaries, test_rust_deep_threads and test_repeat_coverage and all 18 from test_advanced_rust_placement and test_advanced_stack.
