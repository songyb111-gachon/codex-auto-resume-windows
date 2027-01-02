# The standards

These are the rules the product keeps, by id. The **standard edition** keeps every rule in families 0
and A to J. The **advanced edition** is the standard edition plus capabilities, each of which departs from
at least one of those rules on purpose. Every capability names the rules it departs from, and each is off
until a person turns it on in the Dashboard after reading what it does ([EDITIONS.md](EDITIONS.md)).
Family K holds the advanced edition's own rules, which every capability keeps and none departs from.

Each rule says how it is held:

- **tested** - a test fails if the rule is broken; the tests are named.
- **code** - the code holds it, but no test checks it yet.
- **docs** - promised in these documents; nothing mechanical checks it.
- **model** - an instruction to the model in the plugin's skill, which code cannot enforce.
- **planned** - not built yet.

The ids do not change, because capability statements, the registry and the other documents cite them. A
new rule takes the next number in its family, and a rule the maintainer changes says so, with the date. The
list was reconciled on 2026-09-23, and family K was added on 2026-09-28. The whole page was reworded at the maintainer's word on 2026-11-11, and each rule kept its meaning; a rule whose old sentence did not match the code says so. Nothing reads this file at run
time. `src/advanced/rust/crates/car-adv-policy/src/standards_gen.rs` holds the ids as a count for each family, and
`src/advanced/tests/test_advanced_registry.py` reads this file and fails when the two differ or when a test
named here is not in the repository ([CONTRIBUTING.md](CONTRIBUTING.md) says how a rule is added or
changed).

## 0. The edition boundary

**0.1** The standard edition is the product as it is, and everything added to it keeps every standard. The advanced capabilities' code is left out of its archive and its setup program, and every release build proves it (K1).  
*tested*: `scripts/build/edition_audit.py`, `test_edition_audit.py`, `test_edition_build.py`, `test_edition.py`

**0.2** Everything the product already does keeps its existing constraints. The default never changes: the product never sends again when the first continuation may already have been delivered.  
*docs*

**0.3** The standard edition holds nothing these standards forbid. In the advanced edition, each capability that does such a thing is off until a person turns it on after being told what it does (K3, K4).  
*tested*: `test_advanced_arming.py`, `test_advanced_registry.py`

**0.4** Each edition has its own archive, setup program and pinned digest, under one build attestation. An installation updates within its edition. Changing edition is a deliberate reinstall (K2).  
*tested*: `test_edition_bootstrap.py`, `test_edition_installer.py`

**0.5** The standard edition never retries unknown failures or sign-in failures, shares an app server, wakes an unloaded conversation through thread/resume, uses thread/inject_items, changes a goal's state, recovers subagents, replays model, provider or permission settings, dispatches several tasks at once, or recovers an empty response. The advanced edition offers some of these as capabilities that say they depart from 0.5.  
*tested in part*: `test_recovery.py`, `test_failures.py`, `test_engine.py`, `test_control_continuation.py`, `test_compat.py`

**0.6** The deciding line is that the engine stays small, local, conservative and fail-closed. Complexity is spent on install and control.  
*docs*

**0.7** The Rust core (v0.6.27) replaces the implementation, not the behaviour. Exact-thread, fail-closed, the registry's semantics and both editions are kept (amended by the maintainer on 2026-10-21, 2026-10-26, 2026-10-31, 2026-11-04, 2026-11-11, 2026-11-18 and 2026-11-21).  
*planned*

## A. What it may send to Codex, and when

**A1** Only the watcher sends. Engine.dispatch hands on every standard recovery message to core's backend. In the advanced edition it can ask the plug once for a different channel. The separate sends documented in EDITIONS.md belong to that edition alone. The control layer, bridge, MCP server, popup and card have no send path. (amended by the maintainer on 2026-12-28)  
*tested*: `test_structural_invariants.py`, `test_control.py`, `test_mcp.py`, `test_tray_popup.py`, `test_notice_card.py`, `test_rust_structure.py`

**A2** There is one send channel: the official `codex queue --thread <uuid> --message <text>` (with `--remote unix://` where Codex's managed daemon runs). The backend's send and send_shared in src/rust/crates/car-codex/src/transport/mod.rs use one starter for the queue command, send_start, through car-platform, with an argument list and no shell. The --help probe is the one other `queue` process, and the App Server delete is the one other call that touches the queue (amended by the maintainer on 2026-11-10 and 2026-12-05). (amended by the maintainer on 2026-12-28) (corrected to match the code on 2027-01-01)  
*tested*: `test_structural_invariants.py`, `test_windows.py`, `test_rust_structure.py`

**A3** A conversation is identified by its exact canonical UUID. The product never uses --last, a title, a project, a folder or recency to identify one.  
*tested*: `test_structural_invariants.py`, `test_windows.py`, `test_mcp.py`, `test_rust_structure.py`

**A4** Each interruption carries one marker `[codex-auto-resume:<16 hex>]`, and delivery counts only when that marker is in that thread. From v0.6.11 the marker holds the first 16 of the interruption id's 64 hex digits, or the whole id if another marker in that conversation already uses the short form. A record made before keeps, and is still found by, the whole id's `<64 hex>`. `downgrade-state --to 3` writes every marker back to the whole id's. The advanced edition's opt-in marker-free sending is its own capability. The recovery turn is the marker row's turn, never "the latest turn". Two markers, a marker at or before the failed turn, or a client-id mismatch is ambiguous. (amended by the maintainer on 2026-12-28)  
*tested*: `test_source.py`, `test_correlation.py`

**A5** The interruption is claimed durably (BEGIN IMMEDIATE, synchronous=FULL) before any process can accept the message. A crash after the claim never resends.  
*tested*: `test_engine.py`

**A6** The product never resends when delivery is uncertain. A send can be tried again only when the process provably never started or a confirmed withdrawal and the full observation window show the message never ran. A non-zero exit, unmatched receipt, timeout or exception after spawn becomes submission_unknown, is watched for 24 h and is never sent again. (amended by the maintainer on 2026-12-28)  
*tested*: `test_engine.py`, `test_windows.py`

**A7** A withdrawal (thread/queue/delete) that cannot be confirmed becomes submission_unknown and is never re-sent, even though Codex may still deliver it.  
*tested*: `test_engine.py`

**A8** The 13 gates have a fixed order for reporting refusals, independent of the order of keys in stored JSON. The order is consent, engine_compatible, single_owner, submission_safe, identity, known_failure, schedule, chain_budget, attempt_budget, no_progress_budget, thread_available, no_newer_user_work, usage. The schedule (the due time, a postponement, quiet hours) is looked at right after consent, and while it waits none of the others is evaluated. A gate never evaluated counts as a refusal. The store re-checks consent, submission_safe, schedule and budgets inside the claim transaction (amended by the maintainer on 2026-12-22). (amended by the maintainer on 2026-12-28)  
*tested*: `test_engine.py`

**A9** A change between the claim and the send hands the claim back unsent. Such a change is a cancel, a pause, a conversation switched off, a superseded failure, history lag, someone's queued input, our marker already there, or a lost home lock. Attempts are returned, and the claim time is kept for the caps.  
*tested*: `test_correlation.py`

**A10** Inside the dispatch lock the watcher re-checks the app process identity, the loaded state and live usage (from a reading at most 30 s old).  
*code*

**A11** The watcher sends only while the desktop app is running and the exact thread is loaded. notLoaded or unknown waits at waiting_for_loaded_thread, and nothing is queued on the off chance.  
*tested*: `test_engine.py`

**A12** The watcher never sends before the real reset time, and it re-checks live usage. The real reset is the newest one Codex reports, read when a recovery is due or when a person asks for it (Retry now). A reading that says the limit has not lifted, or cannot be told, or fails, changes nothing (amended by the maintainer on 2026-10-24).  
*tested*: `test_engine.py`, `test_retry_now_usage.py`

**A13** Only classified kinds are recovered: usage limit, connection failure, timeout (408/425), rate limit (429, including responseTooManyFailedAttempts carrying 429), 5xx, and stream disconnect. The structured code comes first. Message text is used only when there is no code, against a fixed phrase list.  
*tested*: `test_failures.py`, `test_plug_points.py`

**A14** These are never retried: anything unclassified, user cancellation, permission, approval, content policy, invalid request, context length, 401/403, badRequest, sandboxError, and responseTooManyFailedAttempts without a 429.  
*tested*: `test_recovery.py`, `test_failures.py`, `test_settings.py`, `test_plug_points.py`

**A15** Only desktop-app user conversations are detected. Codex's `thread_source` label is not required: a desktop conversation with no label, or with ChatGPT's handoff label, is the person's own. Subagent, archived and non-desktop threads are never detected. A thread an agent made is detected only when the person started its failed turn from the input box, which makes it theirs, or when the person has switched on the setting that takes up such threads whatever started the turn; that setting is off by default, and every other check still applies (clarified on 2026-10-15; amended by the maintainer on 2026-10-28, issue #54, and on 2026-12-29, pull request #87).  
*tested*: `test_engine.py`, `test_source.py`
<!-- A15 clarified, not changed, at the maintainer's word on 2026-10-15, after issue #27 (2026-10-13): the label is Codex's analytics classification, not a mark of whose a conversation is. -->

**A16** A newly detected failure must be the latest turn and have completed at or after arming minus the look-back (default 6 h, at most 7 days). Arming again preserves known pending recoveries. (amended by the maintainer on 2026-12-28)  
*tested*: `test_engine.py`

**A17** Newer human work wins. A later turn supersedes the failure. Someone's queued input makes it wait. A turn or queued input after ours makes the watcher take ours back. A queued item the person edited becomes theirs and is not deleted.  
*tested*: `test_engine.py`, `test_recovery.py`

**A18** A history that has fallen behind its rollout blocks a new send. A missing projection table blocks as incompatible.  
*tested*: `test_engine.py`

**A19** One continuation is in flight per conversation, dispatched in sequence under one lock. There is no bulk retry. Cancel all requests cancellation for each pending recovery by its exact id, including those already in flight, and stops its chain. *Rescan* checks only waiting, unsubmitted recoveries with no cancellation requested. Neither sends. (corrected to match the code on 2026-11-11) (amended by the maintainer on 2026-12-28)  
*tested for bulk actions; code for the in-flight gate*: `test_control_continuation.py`

**A20** Caps are engine constants, not settings. A conversation takes at most 5 claims in any 24 h, at least 15 min apart. The limit is five failed launches per recovery budget. An explicit budget restoration also resets the failed launch count. With no known reset, a usage chain expires after seven days of measured unavailability. With a known reset it expires after a day of unavailability following the latest reset, excluding quiet hours. (amended by the maintainer on 2026-12-28)  
*tested*: `test_engine.py`

**A21** Budgets are settings with capped ranges: transient attempts 4 (1-20), recoveries in a row with no progress 3 (1-10), continuations per task chain 6 (1-10, never higher). A usage limit spends no attempt, and no continuation when the turn it ended had made progress (amended by the maintainer on 2026-12-05).  
*tested*: `test_engine.py`, `test_recovery.py`, `test_chain_usage_progress.py`

**A22** Waits are bounded. A transient wait comes only from a preset ladder or from Custom's five waits, each picked from a closed list or typed within a fixed range: 5 seconds to 2 hours for the first, 15 minutes to 6 hours for the others. A Retry-After or jitter only lengthens a wait. The first automatic wait for a rate limit is at least a minute. A person can move the schedule forward with Retry now (amended by the maintainer on 2026-12-22). (amended by the maintainer on 2026-12-28)  
*tested*: `test_recovery.py`, `test_ladder_and_guards.py`

**A23** One failure is recovered once. The same Codex turn under a new identity is refused. A chain child inherits its counters. It is created already stopped if its parent was cancelled or out of budget, or handed over by a person who joined before the recovery turn made any progress (amended by the maintainer on 2026-10-22).  
*tested*: `test_store.py`, `test_recovery.py`

**A24** Attempts are given back only for exhausted records, at most 3 per task, and never for cancelled or possibly-sent ones. Giving them back sends nothing and never switches a conversation on.  
*tested*: `test_store.py`

**A25** Retry now moves the schedule. For a recovery waiting for a usage reset, the Dashboard also asks for one usage reading when a read is allowed (A12). The MCP tool only moves the schedule. It sends nothing, skips no gate and opens no usage window (amended by the maintainer on 2026-11-10). (amended by the maintainer on 2026-12-28)  
*tested*: `test_mcp.py`, `test_store.py`

**A26** The continuation text has three sources: shipped templates, the Custom message, and the words a person added for one waiting interruption, which follow the text once. It is made only for a recoverable category before the claim. If the one-time entry cannot be removed, the watcher waits and retries. After five minutes of trouble with the file it can continue without those words. It cannot change what is recovered (amended by the maintainer on 2026-10-10). (amended by the maintainer on 2026-12-28)  
*tested*: `test_continuation.py`, `test_once_words_engine.py`
<!-- A26 amended at the maintainer's word, 2026-10-10: "대기 중인 메시지 중 하나를 골라서 이번 한번만 한도가 풀렸을 때 기존 재시도 메시지에 추가로 보내고 싶은 말을 보내고 싶은거야" - words for this time, added once to one waiting recovery's continuation. -->

**A27** The Custom message, a conversation's own message, and the words a person added for one waiting interruption are written through the Dashboard and its bridge. MCP update_settings refuses them and the preview tool takes no text. Each is at most 2000 characters. The editor converts CRLF to LF, and filling a placeholder with no value can remove surrounding whitespace. Placeholders come from a whitelist ({reason},{category},{attempt},{max_attempts},{reset_time}), and dangerous ones are refused by name. The text is re-checked on read, and text that fails the check is treated as not set (amended by the maintainer on 2026-10-10). (amended by the maintainer on 2026-12-28)  
*tested*: `test_continuation.py`, `test_mcp.py`, `test_conversation_message.py`, `test_once_words.py`
<!-- A27 amended at the maintainer's word, 2026-10-10: the words for this time are a Custom message in every way, kept in config/once-words.json beside the state. -->

**A28** A notification or card button cancels the recovery chain named by one exact interruption (an opaque 64-hex id), stops the power action for one batch (named by its opaque 16-hex id, replaced at every batch end), or opens one page from a fixed list. Anything else is ignored and logged. A button never causes a send (amended by the maintainer on 2026-10-03). (amended by the maintainer on 2026-12-28)  
*tested*: `test_notify.py`, `test_notice_card.py`, `test_cli.py`
<!-- A28 amended at the maintainer's word, 2026-10-03: "예, 버튼 넣기" - a stop button for one batch, named by that batch's nonce, on the power action's notice and card. -->

**A29** A switch click carries the exact interruption and conversation. A stale, finished or other-conversation click is refused and changes nothing. A switch sends nothing.  
*tested*: `test_control_continuation.py`, `test_tray_popup.py`

**A30** An engine is accepted only while `codex queue --help` still offers --thread and --message. Anything unproven is refused. There is no version pin.  
*tested*: `test_windows.py`

## B. What it reads, and how

**B1** Codex SQLite is opened read-only: mode=ro, PRAGMA query_only=ON, trusted_schema=OFF.  
*tested*: `test_source.py`

**B2** No Codex database, rollout or config file is ever opened for writing. The WAL -shm update is disclosed.  
*code*

**B3** Codex's state changes only through official interfaces: codex queue, thread/queue/delete, and the codex plugin CLI at install and uninstall.  
*code*

**B4** The App Server is a separate, short-lived stdio helper. The product sends it only initialize (plus initialized), account/rateLimits/read and thread/queue/delete, and, only while a Codex history or queue database or a column it requires cannot be read (B5), thread/turns/list, thread/items/list and thread/queue/list, each for one conversation named by its id. While those reads are used, one helper is kept open, and it is closed after a minute with none. Requests from the server are refused. A wrong codexHome is refused (amended by the maintainer on 2026-12-29).  
*tested*: `test_windows.py`

**B5** Only the newest database generation is read, and only if every column it reads exists. Paths stay inside the Codex home.  
*tested*: `test_source.py`

**B6** Rollout files are read only under <home>\sessions. The product reads the first line (at most 256 KiB: id and origin). For a usage limit or a newly encountered error code, the reader can look back 8 MiB in memory before the end of that turn. For an unfamiliar code only, if the history lacks the end-offset column, it first looks for the turn end in the last 32 MiB. It keeps the reset time, limit id and the numeric usage evidence needed by C9. Only when a person presses *Rescan*, and only for a waiting recovery whose history has not caught up, it reads that conversation's rollout file from start to end, a line at a time, up to 32 MiB, and a larger file is not read. Each of those lines is parsed in memory and dropped, and the product keeps only whether a message of the person's that carries no marker of its own follows the failed turn's end. To follow conversations split across files it lists names under <home>\sessions and checks the id on the first line of candidate files within the same 256 KiB limit. For a conversation an agent made, it reads the file's last 32 MiB at most, a line at a time, and keeps only how the failed turn was started (corrected to match the code on 2026-10-22; added for A15's amendment of 2026-10-28; amended by the maintainer on 2026-11-10). (amended by the maintainer on 2026-12-28)  
*tested for the path; code for the byte caps*: `test_source.py`

**B7** Queries that return message content are bounded by instr(col, marker)>0. Where a read goes through the App Server instead (B4), its answer is examined in memory only for the marker and for the fields the database query would return, and the rest is dropped at once, never written, logged or shown. Other people's rows come back only as counts or booleans (amended by the maintainer on 2026-12-29).  
*tested*: `test_source.py`

**B8** The product never selects title, preview or first_user_message. Labels come only from threads.name, the project or the cwd basename, are one line of at most 72 chars, and never identify a thread.  
*tested*: `test_failures.py`

**B9** The raw error is classified and dropped. The category, fixed classification fields and numeric Retry-After can continue. For an unfamiliar code the watcher shows its bounded tag and a count among the latest failures per conversation in the last day, as of its last successful check. Progress comes from lifecycle columns, a fixed item-type list and whether a message carries our marker, and from no other content (amended by the maintainer on 2026-11-23). (amended by the maintainer on 2026-12-28)  
*tested*: `test_failures.py`, `test_recovery.py`

**B10** From the usage response the product keeps numeric windows, reset times, the bucket name, whether usage is available and a fixed code for what blocks it. (amended by the maintainer on 2026-12-28)  
*tested*: `test_windows.py`

**B11** The product never reads auth.json, tokens, cookies, authorization headers, credential storage or process memory.  
*docs*

**B12** Loaded state comes only from the Restart Manager inventory. No byte-lock API is used to determine loaded state, and the app's writer lock is never taken. Ambiguity, PID reuse or an unavailable API reads unknown. (amended by the maintainer on 2026-12-28)  
*tested*: `test_windows.py`

**B13** The product has no GUI automation, input simulation, UI Automation, OCR or screen capture, and nothing reads what another window shows or drives another window. About another window it asks Windows for facts: the class and program file name of the window in front, and the class of its focus, around a card being shown, and the class and visibility of the overflow flyout for the icon's motion. After repair or update, setup can request a non-activating Dashboard reopen. It checks the foreground process, visibility, minimised and topmost states and class, and tries to place the Dashboard directly behind that window when possible. A maximised window asks the shell whether the taskbar hides itself and on which edges, and the card asks where the taskbar is. To find this program's own windows, opening one that is already open lists every top-level window's class, visibility, owner and program file, keeps none of it, and messages only this program's own windows. The run outside another app's private view (F6) asks Explorer's desktop shell (ShellExecute) or WMI to start this product's own program. When a wait of the window ends, it asks which window is under the pointer and that window's thread, and gives it its cursor only where it is one of this program's own. The popup and the icon's tooltip card answer screen readers about themselves. The one PrintWindow is in a build-only tool. (corrected to match the code on 2026-11-11; amended by the maintainer on 2026-11-13; amended by the maintainer on 2026-11-22; amended by the maintainer on 2026-11-23) (amended by the maintainer on 2026-12-28)  
*tested*: `test_surface_properties.py`

**B14** The product has no web stack: no browser control, WebView, listening socket, localhost server or second runtime. The windows are built only from this repository's Rust crates and the crates its lock files name, draw with Windows' own libraries (Direct2D and DirectWrite), and load no .NET. (amended by the maintainer on 2026-12-22)  
*tested*: `test_surface_properties.py`

**B15** Compatibility probes read only the schema's table and column names, whether folders exist, and whether the newest state database holds any conversation (that a row exists, never a column of one); never a row's content (amended by the maintainer on 2026-11-23).  
*code*

**B16** Windows is asked only content-free questions. AppsUseLightTheme, TrayNotify and the notification-area icons' own settings (NotifyIconSettings) are read, never written. For the icon, Windows supplies a GUID or, if absent, an icon number. Candidate registry key paths are cached and the program path is checked again on reuse. The power action asks four more questions. Whether this account holds SeShutdownPrivilege and which sleep states the PC offers are asked when the Dashboard shows the power action's card or turns it on, and while it is armed. How long ago the last input came (a time, never what it was, with no hook) and how many other sessions are signed in (a count, never a user name) are asked only while it is armed. To suggest a Codex home this PC's Codex uses and the watcher does not yet watch, an installed copy's Dashboard also reads the account's CODEX_HOME value (HKEY_CURRENT_USER\Environment), read-only and never written, when it shows Settings > Advanced and its suggestion switch is on. The running product asks about process ids, parents, creation times and program paths. It also checks its own package, job and sign-in, and measures memory use. The heartbeat can include a sign-in identifier and peak memory count. It does not read another process's environment or memory contents. It asks of every ChatGPT.exe and codex.exe, to pair the app with its server. It asks of every process this account can open before it deletes a folder an update set aside, so as never to delete one a program runs from. It asks of this process's own ancestors, to tell whether it runs inside another app. It keeps none of it, except the app's layout, which the watcher keeps in config/codex-layout.json to say when Codex runs in a layout this version was not tested on, or when the first looks after an update of this product pair no server where the version before paired one: how many of the app's main processes and helpers ran and how many engines ran under the main, under a helper and elsewhere; whether the main was renamed, whether the engine is the app package's own and whether the look paired a server; the shape it names, or none, and whether that shape is one this version was tested on; the app's version, the Codex engine's and this product's; the same for the last look that paired; the version of this product it was updated from, and whether the looks since pair none. The watcher's log says the same counts and whether the look paired when the engine or the app's version changes, the app's version where the layout is one not tested on, and the version updated from where nothing pairs since. Counts, versions and fixed words only: no path, id, command line or text. Windows' text size (TextScaleFactor, HKEY_CURRENT_USER\Software\Microsoft\Accessibility) and the administrator's policy values under Software\Policies\CodexAutoResume (HKEY_LOCAL_MACHINE and HKEY_CURRENT_USER) are read, never written (corrected to match the code on 2026-10-22; extended on 2026-10-22 for the Codex homes suggestion the maintainer asked for; corrected to match the code on 2026-11-11; amended by the maintainer on 2026-11-13; amended by the maintainer on 2026-11-22; amended by the maintainer on 2026-11-23) (amended by the maintainer on 2026-12-28)  
*tested partly*: `test_power_action_windows.py`

**B17** The layers are fixed. The engine imports no sqlite3, ctypes or subprocess (car-engine has no dependency on rusqlite, car-store or car-platform) and reaches Codex only through its injected adapters (the Store, Source and Backend of car-engine's seam.rs). The UI and MCP never import Codex's readers (car-surface and car-bin have no direct dependency on car-codex). The domain layer is pure standard library (car-machine depends on no crate of ours, only on indexmap, serde_json and serde, which serde_json is built on). Only listed modules import subprocess. In the Rust core only car-platform's spawn.rs creates a process directly. The shell and WMI launches are listed in F6. The Rust crate graph, which src/rust/tools/check_groundwork.py checks, and the Python layers both hold it. (amended by the maintainer on 2026-12-05 and 2026-12-07) (amended by the maintainer on 2026-12-28)  
*tested*: `test_structural_invariants.py`, `test_rust_structure.py`, `src/rust/tools/check_groundwork.py`, `src/rust/crates/car-platform/tests/golden.rs`

## C. Network

**C1** The standard edition has no network code at all: none of its files under src/ and no scripts/*.py but scripts/codex_early.py imports a networking module, and no standard binary built from src/rust/ imports or links a networking library: the standard core and car_core.dll import neither winhttp nor ws2_32, because car-platform's winhttp.rs and tls.rs (and the address lookup in network.rs) are used only by the advanced courier. scripts/codex_early.py is in no release: GitHub's own daily check runs it to ask npm which Codex versions there are. The advanced edition starts its networking service only for an enabled capability. An explicit compatibility refresh also asks for the edition-specific compatibility data when that edition is installed (amended by the maintainer on 2026-11-10 and 2026-12-05). (amended by the maintainer on 2026-12-28) (corrected to match the code on 2027-01-01)  
*tested*: `test_privacy_claims.py`, `test_advanced_network_off.py`, `test_rust_release.py`

**C2** Of the files the standard edition ships, scripts/bootstrap.ps1 is the one that reaches the network. Up to v0.6.26, the build scripts downloaded the pinned Python while a release was built; from v0.6.27 the release run builds no Python archive (release.yml runs scripts/build/make_release.py with --rust), so it downloads none. The install scripts and the setup program reach nothing. (corrected to match the code on 2026-11-11; amended by the maintainer on 2026-12-05) (corrected to match the code on 2027-01-01)  
*tested*: `test_privacy_claims.py`, `test_setup.py`, `test_release_rust_payload.py`

**C3** The product has no telemetry, analytics or crash reporting, and shipped files name no unexpected host. The shipped README's badges are pictures on img.shields.io, which a viewer that renders the README fetches and nothing in the product does; the shipped documents (the README and docs) are not scanned for hosts, on purpose. api.github.com is named for two addresses, both this repository's list of releases: the update check's ten newest, and the version picker's pages of thirty (amended by the maintainer on 2026-10-03 and 2026-11-23).  
*tested*: `test_privacy_claims.py`, `test_privacy_bare_hosts.py`

**C4** No network request happens on its own: there is no update polling, no schedule, nothing at start and no automatic compatibility refresh. (corrected to match the code on 2026-11-11)  
*tested*: `test_convergence.py`, `test_gui_update.py`

**C5** The update check runs on an explicit request in the Dashboard or on the command line. It sends one HEAD to a constant releases/latest URL and reads the version from the redirect under this exact repository, rebuilt from its integers. Within the remaining time it checks the repository's releases for a newer pre-release. The Dashboard offers a newer stable release first. A pre-release requires explicit confirmation. After a successful version comparison, it also requests a C7 compatibility refresh if time permits. Opening the version picker or confirming a choice reads at most twenty pages of thirty releases, up to 60 seconds per page and 400 seconds overall. It stops when the last valid version on a full page is below the oldest offered, so all releases at the boundary can be included. It installs the version and edition they picked, a release or a pre-release, older or newer, only after that confirmation, which is the yes (amended by the maintainer on 2026-09-28 and 2026-10-03; corrected to match the code on 2026-10-22; amended by the maintainer on 2026-11-23). (amended by the maintainer on 2026-12-28)  
*tested*: `test_update_check.py`, `test_convergence.py`, `test_prerelease_offer.py`, `test_version_picker.py`, `test_gui_versions.py`

**C6** The setup download uses HTTPS and at most 5 redirects. Its URL is built from constants and the manifest version, or from a version in the list of releases, rebuilt from its integers. Its host is one of three GitHub hosts. Each redirect is checked against them before it is followed, and where the .NET request cannot be made the final host is checked after the download, which is disclosed. It fetches at most the archive and its .sha256 (amended by the maintainer on 2026-10-03; corrected to match the code on 2026-11-11)  
*tested*: `test_convergence.py`, `test_update_check.py`, `test_version_picker.py`

**C7** Compatibility refresh runs only on request. Each compatibility document is fetched by one GET to a fixed raw.githubusercontent.com URL without a query or redirects. The limit is 256 KiB. The reader may check one more byte to detect overflow. An installed advanced edition can request a second document. PowerShell never parses or runs the answer, and the watcher and MCP tools never start the refresh. (amended by the maintainer on 2026-12-28)  
*tested*: `test_compat_bootstrap.py`, `test_compat_surfaces.py`

**C8** Requests carry no product-invented identifier. GitHub sees the IP, the time and PowerShell's User-Agent, which is disclosed.  
*tested for the constant URLs; no custom header exists in bootstrap.ps1*: `test_update_check.py`

**C9** OpenAI is reached only through official Codex: a usage read when a recovery is due, when a person asks (Retry now, Rescan), or when an error this version does not know is at most 15 minutes old and its own turn recorded a Codex limit at 90 % or more, reused for 30 s, identified as codex_auto_resume with the real version (amended by the maintainer on 2026-11-10 and 2026-12-22).  
*code*

**C10** Every `codex queue` send, App Server helper and codex plugin command the product starts runs with OTEL_SDK_DISABLED, analytics off, OTel exporters none, log_user_prompt=false and chatgpt_base_url pinned. The --version and queue --help probes run with OTEL_SDK_DISABLED. (corrected to match the code on 2026-11-11)  
*tested*: `test_privacy_claims.py`, `test_windows.py`

**C11** The installer refreshes only this product's marketplace, by name.  
*code*

**C12** Translations, the panel and the window fetch nothing. The MCP manifest declares no environment or network.  
*tested*: `test_l10n.py`, `test_mcp.py`, `test_plugin.py`

**C13** When run inside a Codex conversation, tool and command results may be sent to OpenAI as part of that conversation. The host determines which summaries and structured results it includes. A standalone command does not send its output to OpenAI. (amended by the maintainer on 2026-12-28)  
*docs*

## D. Privacy and the data it keeps

**D1** Nothing goes to the developer: no prompts, replies, files, ids, credentials, raw errors, titles, paths or statistics.  
*docs*

**D2** State holds ids, enums, counters and times, and its text is bounded and free of control characters. State holds no prompt, reply or error text. Notifications show the conversation title, which is disclosed. (corrected to match the code on 2026-11-11)  
*tested*: `test_store.py`, `test_engine.py`

**D3** Logs are written from a fixed message table. Untrusted values that are not hex or digits are masked. The main log records exception classes. Rust records the class and message in errors.log. The Python versions through v0.6.26 recorded tracebacks there. The state directory path and the engine version appear in the logs, which is disclosed. (amended by the maintainer on 2026-12-28)  
*tested*: `test_engine.py`

**D4** Journal entries contain closed codes, integer flags, record and chain identifiers, timestamps and optional numeric readings. It is bounded to 5,000 entries and 90 days, and it is never read to decide anything. (amended by the maintainer on 2026-12-28)  
*tested*: `test_store.py`, `test_surface_properties.py`

**D5** Diagnostics are exported only on request, to a chosen path, never overwriting, and nothing sends the export. Ids become per-file aliases. Paths, the user name and e-mail addresses are redacted. A Custom message is recorded as set, never quoted.  
*tested*: `test_diagnostics.py`

**D6** A notification holds up to 2 one-line labels of at most 72 chars plus the UUID, and no error or account text. It has at most 3 lines and is XML-escaped. The card shows what the toast shows.  
*tested*: `test_notify.py`

**D7** get_status carries the compatibility summary as codes only and no install path. It does return the settings, including the Custom text and whether a codex_exe path is set (never the path), read-only, which is disclosed (amended by the maintainer on 2026-10-22).  
*tested*: `test_mcp.py`, `test_compat_surfaces.py`

**D8** Constant inline PowerShell scripts receive dynamic values in environment variables. Verified script files can also receive arguments. PowerShell is run by its full System32 path. (amended by the maintainer on 2026-12-28)  
*tested*: `test_pwsh.py`, `test_gui_update.py`

**D9** Errors that reach a front end are static codes, and every refusal carries a code from one closed set.  
*tested*: `test_control.py`, `test_mcp.py`

**D10** Uninstall keeps settings and pending state by default. Purging is opt-in.  
*tested*: `test_installer.py`

**D11** The repository and its evidence use synthetic UUIDs and placeholder homes only, and live evidence is content-free.  
*tested*: `test_repo_hygiene.py`, `test_screenshots.py`, `test_live_evidence.py`

**D12** The language is never inferred from the IP, time zone, user name, country or keyboard layout. An explicit language preference or override takes precedence. Automatic selection uses the first Windows UI language, falling back to LC_ALL, LC_MESSAGES, LANG, then English if no Windows language is available. (amended by the maintainer on 2026-12-28)  
*code*

**D13** Users are told never to paste credentials, conversations or unredacted logs into public issues.  
*docs*

## E. Failure behaviour

**E1** The product fails closed: unknown loaded state, unknown usage, an unavailable probe, a missing projection table, corrupted state or a compatibility evaluation that could not run all mean waiting or refusing, never sending.  
*tested*: `test_engine.py`, `test_compat_io.py`

**E2** The product would rather miss a resume than resume twice.  
*docs*

**E3** A corrupt, empty, symlinked or malformed state, a newer schema without an explicit compatibility declaration or an unknown record state fails closed and is never reset. Migration runs only under the watcher mutex, after a forensic copy, in one transaction. (amended by the maintainer on 2026-12-28)  
*tested*: `test_store.py`

**E4** While an older watcher still owns an older schema, only actions that reduce automation work.  
*tested*: `test_control_v3.py`

**E5** A settings file that holds no JSON, is larger than 4 MiB or cannot be read just now is never taken as the defaults. The watcher keeps the settings in force (with none, it builds no engine). A save is refused until the file reads again or Restore defaults sets it aside, and what only shows the settings shows the defaults. A value of the wrong type in a file that reads is taken as its default and refused on write. A gate vector that does not decode reads UNKNOWN. (amended by the maintainer on 2026-11-22)  
*tested*: `test_settings.py`, `test_control.py`, `test_settings_unreadable.py`, `test_settings_size.py`, `test_self_check_settings.py`

**E6** A turn that never finishes and produced nothing is outcome_unverified, never a success. A turn with progress is recovered like a failed turn with progress once a later turn or a restart of the PC confirms it was cut off. Closing the app alone does not prove it ended. Unreadable history never becomes "no progress". (amended by the maintainer on 2026-12-28)  
*tested*: `test_outcomes.py`, `test_cut_off_turns.py`

**E7** Uninstall stops before removing anything, registrations included, unless the watcher is definitely not running. A process whose path cannot be read is skipped, never killed.  
*tested*: `test_cli.py`

**E8** Stopping the watcher is always a request. An upgrade waits up to a minute and never kills. Force ends this plugin's own MCP launchers (by path), its own short-lived Codex helpers, a child the product itself started that overran its bound or did not bring the watcher up, and the installer's own answer process if its streams cannot be set up, the probe times out or the window closes. (corrected to match the code on 2026-11-11) (amended by the maintainer on 2026-12-28)  
*tested*: `test_control.py`, `test_installer.py`, `test_upgrade_handover.py`

**E9** Bootstrap runs nothing from the archive until every check passes, and any failure deletes the download. For an older version the state is converted only after the archive passed every check, while nothing from the archive has run yet (amended by the maintainer on 2026-10-03).  
*tested*: `test_convergence.py`, `test_version_picker.py`

**E10** If the download fails, the skill stops. It uses no other source and no hand-assembled install.  
*model*

**E11** Notifications, the tray and the failure-seen file never decide or delay a recovery. The card falls back to the toast when unsure. Turning notifications off changes nothing.  
*tested*: `test_notice_card.py`

**E12** A mutex, stop event or wake event planted by a lower-integrity process is refused. Taking over a running watcher's mutex is not covered, which is disclosed.  
*tested*: `test_named_objects.py`

**E13** An update check that could not ask never reads as "up to date". The check has four answers and four exit codes.  
*tested*: `test_gui_update.py`

**E14** A transient adapter, store or probe failure at logon defers the tick and never ends the watcher.  
*tested*: `test_cli.py`

## F. Footprint on the machine

**F1** The product needs no administrator rights and installs per user only. It adds no service, no scheduled task and nothing machine-wide.  
*tested*: `test_installer.py`

**F2** Every registry write is under HKCU. The writes are the Run value (only if chosen, removed only while it is ours), Software\Classes\codex-auto-resume, Software\Classes\AppUserModelId\CodexAutoResume.Watcher, and the one Software\Microsoft\Windows\CurrentVersion\Uninstall key that lists the installation in Add or remove programs. That key is CodexAutoResume, or CodexAutoResumeAdvanced for the advanced edition, never both. It is written only where the installer has kept an uninstaller for it to name, and replaced or removed only while it names this installation (amended by the maintainer on 2026-10-16).  
*tested per key; code that no other key is written*: `test_cli.py`, `test_notify.py`, `test_plugin.py`, `test_add_remove.py`

**F3** The product's own files are config/ and logs/ with a provenance marker, program files in the home (%USERPROFILE%\.codex-auto-resume, never AppData), a Start Menu shortcut, a Desktop shortcut only where a person asks for one, and diagnostics only where asked. The one place outside the installation directory is %LOCALAPPDATA%\codex-auto-resume\homes\: empty lock files, one per watched Codex home, named by a hash of its path (and one by the folder's identity). Uninstall -Purge removes them, except those another installation holds (amended by the maintainer on 2026-11-05 and 2026-11-13).  
*tested*: `test_plugin.py`

**F4** Paths are confined: an owned directory that is a link or resolves outside the home (NTFS junctions included) is refused.  
*tested*: `test_cli.py`, `test_installer_ownership.py`

**F5** Nothing is destroyed without proven ownership. Per-user singletons are replaced by name and the marketplace is repointed without that proof, and both are disclosed.  
*tested*: `test_installer_ownership.py`

**F6** The processes the product starts are its own (the watcher host app\bin\CodexAutoResume.exe with the car_core.dll it loads, the settings window, and car-legacy's stand-ins runtime\python.exe and runtime\pythonw.exe); codex app-server --stdio, codex queue, and the --version and queue --help probes; the codex plugin commands when it installs and uninstalls; PowerShell by its full path with constant scripts, and the system cmd.exe /d /s /v:off /c for the install batch file, which the one-file setup program runs only for a removal and inside an app installed as a package. The Rust core, the windows, the watcher host and the setup program start every process through one starter (car-platform's spawn.rs, the only file that calls CreateProcessW), each as an argument list except for the install batch command line, as the Python code of v0.6.26 and earlier did. On a person's click the product also starts explorer.exe to show the logs folder or open the conversation link, hands the guide link to the default browser, and starts a copy of its own Dashboard from a temporary folder to remove the installation. The setup program installs in its own process. From v0.6.31 the Dashboard puts an ordinary update in its place in its own process, and starts nothing from the temporary folder for it. Only where the Dashboard does not do it does an archive's setup program start from the temporary folder the archive was unpacked in, with its core once before a file moves and its window program to show the progress. Inside another app's private view (the Codex app, Claude desktop), the Dashboard opens again through Explorer's ShellExecute, or through WMI's Win32_Process.Create where Explorer does not answer, and the archive's install.ps1 and bootstrap's repair branch run again through WMI's Win32_Process.Create (since v0.6.17); what runs again is this product's own program (corrected to match the code on 2026-10-22; corrected to match the code on 2026-11-11; amended by the maintainer on 2026-11-13, 2026-12-05 and 2026-12-22) (amended by the maintainer on 2026-12-28) (corrected to match the code on 2027-01-01)  
*tested*: `test_structural_invariants.py`, `test_pwsh.py`, `test_rust_structure.py`, `src/rust/crates/car-platform/tests/golden.rs`

**F7** One instance runs, held by a per-user, per-state-directory mutex, a stop event and a per-Codex-home lock. A second watcher exits, the send gate requires the lock, and a second installation is refused.  
*tested*: `test_engine.py`, `test_surface_properties.py`, `test_plugin.py`

**F8** The product has no resident helpers: one watcher process hosts the icon, popup and card, with no tray process, supervisor, service, web UI or second engine for the same Codex home. The same watcher runs one engine per configured home. Codex helpers are short-lived, and the one B4 keeps open is closed after a minute with no read. (amended by the maintainer on 2026-12-29)  
*tested partly*: `test_tray_popup.py`

**F9** An upgrade or repair never switches recovery back on and never re-adds a removed sign-in entry (--keep-state). An older plugin never replaces a newer install without -Force.  
*tested*: `test_installer.py`, `test_plugin.py`, `test_update_check.py`

**F10** Windows starts the registered watcher host in this installation at sign-in. The host checks for this installation, this product's marketplace copy or the recorded copy before it starts watching. It stops if it finds none. It runs its own installed core. (amended by the maintainer on 2026-12-28)  
*tested*: `test_plugin.py`, `test_upgrade_handover.py`

**F11** The skill runs bootstrap.ps1 only by its absolute path, after checking the manifest names this product.  
*model*

**F12** An install is held by a named installer lock (including the bootstrap repair branch), a move-aside journal before the first move, rollback on failure, and the root claimed before the first write. State directories are never replaced.  
*tested*: `test_installer.py`, `test_convergence.py`, `test_installer_ownership.py`

**F13** No interpreter ships: the product is Rust programs, the core and the windows alike. runtime\python.exe and runtime\pythonw.exe are car-legacy's stand-ins, which accept only the command lines published versions used and refuse any other with nothing run. A system Python never sets up a second installation. (amended by the maintainer on 2026-12-05 and 2026-12-22)  
*tested partly*: `test_installer.py`, `test_rust_structure.py`, `src/rust/crates/car-legacy/tests/published.rs`

**F14** The standard edition does not offer starting the watcher when Codex starts. A watcher started from inside Codex ends when Codex closes (measured on Codex 26.915), so the setting exists and is not offered. The advanced edition's start-with-Codex uses WMI to leave a job that would end it and does not allow breakaway. It can start directly in other cases, including when the job is unknown. (amended by the maintainer on 2026-12-28)  
*tested*: `test_start_with_codex.py`, `test_settings.py`

**F15** The power action is the watcher's own call of SetSuspendState or ExitWindowsEx(EWX_POWEROFF) with no force flag, after enabling SeShutdownPrivilege on its own token. It offers no action to an account that does not hold that privilege. It starts no process, task or service, needs no administrator, changes no Windows setting and never shuts down while another person is signed in.  
*tested*: `test_power_action_windows.py`

## G. The Compatibility Registry's authority

**G1** Data can only restrict. A failed local check wins for the capability it checks (INCOMPATIBLE, or FAILED_HERE where the data vouched for the version). Either result for engine_present or exact_thread_recovery blocks every send through that engine. (amended by the maintainer on 2026-12-28)  
*tested*: `test_compat.py`, `test_compat_io.py`

**G2** Data may raise only a local PASS, only for an exact version, only to CHECKED or VERIFIED. That changes the word, not what is sent. Ranges only restrict.  
*tested*: `test_compat.py`

**G3** The gate sends on verified, checked or structurally_compatible. failed_here and incompatible block. Anything else is UNKNOWN, which sends nothing, and a failing evaluation fails closed.  
*tested*: `test_compat_io.py`

**G4** VERIFIED needs a cited evidence file recorded on that exact version from a real recovery that exercised the capability. CHECKED also needs evidence. URL citations are not accepted. The build refuses data the validator would refuse.  
*tested*: `test_compat.py`

**G5** Every write of compat-cache.json goes through the validator (the core's `bridge compat-import`; up to v0.6.26, controlcli compat-import). The validator refuses the whole document for an unknown format, malformed content, over 256 KiB (checked before parsing), a duplicate key, a non-finite number, excessive depth, a trust-granting range, requires_signature, rollback, a date more than 1 day ahead, or a newer product. A refusal leaves the cache untouched (amended by the maintainer on 2026-12-05).  
*tested*: `test_compat.py`, `test_compat_io.py`, `test_rust_compat_refresh.py`

**G6** The cache is validated on every read. Expired or future-dated data keeps its restrictions and loses its trust. No clock lifts a restriction. A bad cache is ignored, never deleted.  
*tested*: `test_compat.py`, `test_compat_io.py`

**G7** The watcher's report is bound to the executable (path digest, size, mtime). Readers refuse one that is damaged, stale or about a changed binary.  
*tested*: `test_compat_io.py`

**G8** Everything shown to a person or model is a closed-list code, never document text. MCP reads codes only and cannot refresh or import.  
*tested*: `test_compat.py`, `test_compat_surfaces.py`

**G9** Every installed release takes the newest data on main whole. Behaviour tests read a frozen copy.  
*tested*: `frozen_registry.py`

**G10** With the bundled data, the gate decides what it decided before the registry existed.  
*tested*: `test_compat_characterization.py`

**G11** The data is unsigned. The signature slot is reserved and requires_signature is refused. A restriction may stop recovery for every build in a version range and can remain in force after the data expires. (amended by the maintainer on 2026-12-28)  
*docs for the residual risk; tested for the refusal*: `test_compat.py`, `test_compat_io.py`

**G12** Capabilities without checks (empty-response, notLoaded, Goal, subagent) stay tier 'unsupported'.  
*tested*: `test_compat.py`

**G13** Reports from others are shown apart, never raise a version to Verified or Checked, and change nothing the product does. The standard edition sends nothing for them.  
*tested*: `test_community_report.py`, `test_compat.py`, `test_compat_surfaces.py`

## H. User control

**H1** The defaults are recovery on, every recoverable category ticked, notifications, card and icon on, the Standard message in the interface language, and sign-in start unless -NoStartup. A fresh state starts disabled until setup enables it.  
*tested*: `test_settings.py`

**H2** Settings are policy only. No setting can retry unknown failures, resolve by title, resend an uncertain submission, force a send, skip revalidation or move an engine constant. Writes are strict: a bad value is refused, never clamped.  
*tested*: `test_engine.py`, `test_settings.py`

**H3** Three surfaces write one settings file through one validator. Only the Dashboard offers a screen for editing Custom text. Restoring defaults in Codex keeps the saved text. This includes conversation messages. The Dashboard uses the local bridge. update_settings does not offer the engine path, look-back, tray icon, Reduce motion, card, Design or Custom text, and refuses them even if the schema is ignored. (amended by the maintainer on 2026-12-28)  
*tested*: `test_mcp.py`

**H4** Global pause is an immediate kill switch that keeps pending records. It withdraws a queued continuation. A confirmed withdrawal returns the record to waiting with its attempt back. A pause over an uncertain submission ends it final.  
*tested*: `test_engine.py`, `test_pause_unknown.py`

**H5** The conversation menu’s off-and-cancel action cancels what waits there. Re-enabling that conversation takes up again the one recovery this action itself had cancelled for the conversation’s latest failed turn, if it was still waiting and not handed to Codex, the turn is inside the look-back and nothing else waits there. That sends nothing by itself, keeps the attempts already used and passes every check. Any other cancellation stays final, and budget restore refuses it. The row checkbox and the command-line switch pause that conversation and keep its waiting items for when it is enabled again. (amended by the maintainer on 2026-12-28) (amended by the maintainer on 2027-01-02)
*tested*: `test_engine.py`, `test_store.py`

**H6** Cancel needs a writable store. An individual request normally requires current state, but a notification can cancel by exact id in an older store. The conversation menu can also cancel there. A write timeout can prevent confirmation. Cancellation covers the chain, withdraws a still-queued item and never stops a running turn. (amended by the maintainer on 2026-12-28)  
*tested*: `test_store.py`

**H7** Doing nothing resumes a recovery. A setting can hold a recovery for the person in these cases: a conversation set to Ask me first or Only notify me; a project that Projects that may resume does not allow, or, under either list, one whose project cannot be read; a task the task-changed guard finds changed, set to Hold it for me; a conversation past the context-cost guard's Hold above; and what fell due during a sleep longer than Ask me after a sleep longer than. While Observe only is on, nothing is sent. Don't resume / Don't retry only cancels.  
*tested*: `test_notify.py`, `test_postpone_and_tiers.py`, `test_observe_and_admission.py`, `test_ladder_and_guards.py`, `test_power.py`

**H8** MCP tools that add automation or cannot be undone carry destructiveHint (resume, enable_conversation, update_settings, restore_default_settings, cancel_recovery, reset_recovery_budget, start_watcher, release_hold, clear_recovery_history). pause, conversation-off, retry_now, postpone and turn_off_power_action are unmarked. This is a request, not a lock.  
*tested*: `test_mcp.py`, `test_mcp_v3.py`, `test_postpone_and_tiers.py`

**H9** If a marked tool is declined, the model does not run the matching command, never "forces" a resume, and does not work around a missing safety setting.  
*model*

**H10** Clear history only hides rows. Hidden rows count for every cap and duplicate check, and anything that may still change is never hidden.  
*tested*: `test_store.py`

**H11** Switch commands accept only real JSON booleans, so the string "false" never turns automation or the Run value on.  
*tested*: `test_control.py`

**H12** Each recoverable category has its own switch, and a switched-off category is never recorded.  
*tested*: `test_engine.py`

**H13** An explicit interface-language choice wins over Windows and CODEX_AUTO_RESUME_LANG and survives restarts, repairs and updates. Motion stops under Reduce motion, when Windows disables animations and in High Contrast. The icon also stops in a closed overflow flyout. Battery saver and a locked session stop repeating motion but allow a single window transition (amended by the maintainer on 2026-10-22). (amended by the maintainer on 2026-12-28)  
*tested*: `test_locale.py`, `test_tray_icon_motion.py`

**H14** The power action after usage-limit recoveries is off by default and armed only in the Dashboard, once or always. MCP, the icon and a notice may only turn it off or stop it for its batch, and a stop is honoured before anything else is looked at. It acts only when every usage-limit recovery of its batch has ended as the person chose, no recovery is open or followed, each watched home has caught up on the batch and recent activity, no turn from this Windows session is running and no input from this session is queued, no other session is signed in, nobody has used the PC for two minutes and a notice's countdown has run out. An item with no creation time counts as queued. The watcher requires the notification system to accept the countdown notice. It cannot guarantee that Windows displays it. If a required check fails, the watcher does nothing. The power action sends nothing to Codex. (amended by the maintainer on 2026-12-28)  
*tested*: `test_power_action.py`, `test_power_action_watcher.py`, `test_power_action_control.py`, `test_cli.py`

## I. Release and supply chain

**I1** Actions builds from the tagged commit. On the public repository the comparison suite can run alongside the build and all required suites must pass before publication. Private builds may skip these tests. The tag equals the manifest's version. A pre-release tag (-alpha or -beta, then numbered: -alpha.2, -beta.2 and so on) publishes a GitHub pre-release that is never the latest release. (amended by the maintainer on 2026-12-28)  
*tested*: `test_workflow_privilege.py`, `test_plugin.py`, `test_version_rule.py`

**I2** The jobs are split by privilege. Every job that runs repo code has contents: read and does not persist its token. publish alone may write; it runs no repo code and runs only on a tag push. A dispatch is a dry run. No expression is spliced into a run script. (corrected to match the code on 2027-01-01)  
*tested*: `test_workflow_privilege.py`, `test_convergence.py`

**I3** Every Action is pinned to a full SHA, and Dependabot proposes but never auto-merges.  
*tested*: `test_workflow_pins.py`

**I4** A published version is never replaced. This is the workflow's rule, not GitHub immutability, which is disclosed.  
*tested*: `test_convergence.py`

**I5** After each stable release from v0.5.2 onward, the published archive’s digest is pinned in scripts/release.json on main for each edition released. (amended by the maintainer on 2026-12-28)  
*tested*: `test_convergence.py`

**I6** Bootstrap checks the SHA-256 against the pin, or against the sidecar where there is no pin, and says which. An unpinned -ArchivePath says "NOT checked". Before anything runs, it checks that the archive is this product at this version with no escaping entry. It never announces an unverified archive as verified.  
*tested*: `test_convergence.py`

**I7** Public releases from v0.5.4 on require each archive to have a build provenance attestation, and users are told how to verify it. The product itself never checks it. (amended by the maintainer on 2026-12-28)  
*code*

**I8** Executables are reproducible (linked with no build time and no builder's path in them, built twice with a refusal if they differ). The archive is deterministic (listed files, sorted, fixed timestamps; build/, tests/, config/, logs/ and state excluded). (amended by the maintainer on 2026-12-22)  
*tested*: `test_reproducible.py`, `test_surface_properties.py`

**I9** Archive entries are checked in build, and the checksum again in publish. The required entries include those that installed bootstraps need, the Rust programs and library, the compatibility files and the setup handover. The advanced edition has an additional executable check. (amended by the maintainer on 2026-12-28)  
*tested*: `test_convergence.py`, `test_installer.py`

**I10** The bundled Python is pinned by version and SHA-256 for v0.6.26 and earlier; from v0.6.27 no Python is bundled and the Rust toolchain is pinned in src/rust/rust-toolchain.toml (1.100.0). (amended by the maintainer on 2026-12-05)  
*tested for the versions; code for the SHA-256*: `test_python_support.py`, `test_release_rust_payload.py`, `src/rust/tools/check_groundwork.py`

**I11** The repository manifest declares only skills. The MCP server is added at build time beside its runtime.  
*tested*: `test_plugin.py`

**I12** Updates never go to an older version without -Force, go only to a version resolved under this exact repository, and install with --keep-state. A pre-release the update check offers is installed only when the person says yes to that offer, and the check never offers one older than what is installed. A version a person picks by name with *Install another version...* and confirms, a pre-release too, older or newer, follows the first sentence: older only with -Force, the confirmation being the yes. A pre-release is checked against its published .sha256 (amended by the maintainer on 2026-09-28 and 2026-10-03).  
*tested*: `test_update_check.py`, `test_prerelease_offer.py`

**I13** Nothing is Authenticode-signed, which is disclosed. Users are never asked to disable SmartScreen or Smart App Control.  
*docs*

**I14** A person runs the live acceptance before each release, and a release needs both halves.  
*docs; not met for every release*

**I15** Safety scans read the whole package through one scanner (srcscan.py over src/; for the Rust workspace, one scan of every crate's src/ and examples/ in car-platform's golden.rs), imports point down or sideways (cargo refuses a cycle, and src/rust/tools/check_groundwork.py refuses any dependency between crates that was not decided, in both workspaces), and module size ceilings only shrink (the Python modules'; the Rust crates have no module ceiling, and the archives have no size limit: each release run says what they weigh). (amended by the maintainer on 2026-12-26)  
*tested*: `srcscan.py`, `test_sizes.py`, `test_rust_structure.py`, `src/rust/tools/check_groundwork.py`, `src/rust/crates/car-platform/tests/golden.rs`

**I16** English text changes reach every catalog or are marked reviewed. The Korean docs claim nothing the English do not. Every release keeps its changelog section.  
*tested*: `test_korean.py`, `test_privacy_claims.py`

**I17** A user-visible fix ships with its regression test, and a safety change with a test that fails without it. The repository's history is not rewritten. It was rewritten once, on 2026-09-27, to remove personal data from every commit.  
*docs*

## J. Presentation rules that are promises

**J1** Evidence levels are claimed only as earned. They form a closed set, every cited test exists, no row reads REAL CODEX VISUALLY TESTED, and PUBLISHED appears only where the published bytes were driven again.  
*tested for form only; the truth and the PUBLISHED rule are docs*: `test_feature_matrix.py`

**J2** Screenshots come from a generator and synthetic data, are never edited by hand, are not evidence of a recovery, and are regenerated when their inputs change.  
*tested*: `test_screenshots.py`

**J3** No network claim stands without a qualifier. PRIVACY names GitHub and its third parties. The README privacy row admits the download.  
*tested*: `test_privacy_claims.py`

**J4** The roadmap is a direction, not a promise. Limitations are stated up front: the conversation has to be loaded, and what has been confirmed only in tests is named as such: today, recovery from temporary errors (amended by the maintainer on 2026-12-28).  
*docs*

**J5** In live acceptance an empty directory is not a pass, a usage limit is never faked and state is never edited, every click is a person's, and the validator checks shape, not truth.  
*tested for shape only*: `test_live_evidence.py`

**J6** Approval prompts are never claimed.  
*docs*

**J7** States are never overstated. A public status is a pure function of the record, never of a setting. failed is final, never "retrying". Overlays apply only to unsent records, except that cancel_pending also marks a submitted record while cancellation is pending. unknown never reads as running. outcome_unverified is not a success. "recovered" is used only when our own turn produced progress. (amended by the maintainer on 2026-12-28)  
*tested; the SKILL.md parts are model*: `test_outcomes.py`, `test_control.py`, `test_engine.py`

**J8** Statistics count one final outcome per record, include hidden rows, and show no success rate below five outcomes.  
*tested*: `test_store.py`

**J9** An uncertain submission is reported as uncertain, each notification is raised once, and a record born stopped is announced as stopped.  
*tested*: `test_engine.py`, `test_notice_card.py`

**J10** The countdown only means the watcher looks again. Retry now and budget restore replies keep the "every check still applies" caveat.  
*tested*: `test_tray_popup.py`, `test_control.py`, `test_mcp.py`

**J11** The model reports only what the command printed, never states a digest itself, and says "removed completely" only after all four steps.  
*model*

**J12** Each status colour has a word beside it. The version pill shows only the number and uses colour for the edition. Its accessible name and the Diagnostics page give the edition in words. Contrast is 7:1 for text, 4.5:1 for secondary text and accent, and 3:1 for the focus ring. (amended by the maintainer on 2026-12-28)  
*tested for contrast; docs for the rest*: `test_brand.py`, `test_focus_rings.py`

**J13** The compatibility words verified, checked and compatible send alike. Failed here and incompatible block. Unknown is never shown as compatible. Every surface says the gate's word.  
*tested*: `test_compat_surfaces.py`

**J14** The icon stays red until the failure is seen. It goes red only for a certain, unhidden, unseen failure after which nothing started: a failed recovery, one whose attempts ran out, or one handed over to the person. The seen time moves forward unless the saved time is more than five minutes ahead of the clock, in which case it is reset. A sending whose arrival or outcome cannot be confirmed asks for attention instead (amended by the maintainer on 2026-10-29). (amended by the maintainer on 2026-12-28)
*tested*: `test_failure_seen.py`

## K. The advanced edition's own rules

**K1** The standard edition's archive and setup program hold no advanced code. The archive is built from trees that do not name advanced/. scripts/build/rust_edition_audit.py proves it from the two archives' and the two setup programs' bytes in every release build, before anything is kept. The audit checks entries, text, binaries and nested archives for advanced paths, files, names and markers. It allows the package identifiers needed to distinguish editions in designated files. The standard archive built again from `git archive` with src/advanced/ deleted is the same file. Every standard entry is in the advanced archive unchanged, except for the settings window, core executable, inner installer, core DLL, manifest display name and edition in setup-handover.json. The publish job checks the listings again. (amended by the maintainer on 2026-12-28)  
*tested*: `scripts/build/edition_audit.py`, `test_edition_audit.py`, `test_edition_build.py`, `test_edition.py`

**K2** Updates stay within an edition. An update, and a pre-release the update check offers, fetch the installed edition's archive and check it against the digest the installed copy pins for that edition and version where it has one, and otherwise against the .sha256 published beside it. A bootstrap or installer that meets the other edition refuses before anything moves unless the change was asked for and confirmed, and says it first. A change of edition is a reinstall that keeps settings and pending recoveries and starts every advanced capability off. Installing the same edition again over the state an uninstall kept is not a change of edition: like an update, it keeps what is on, what is kept on and every choice. After an uninstall that kept the data, the same edition installed again keeps the advanced edition's choices. Two events turn every capability off: entering the advanced edition from the standard edition, and installing it over advanced state that no uninstall of the advanced edition left (amended by the maintainer on 2026-10-18). (amended by the maintainer on 2026-12-28)  
*tested*: `test_edition_bootstrap.py`, `test_edition_installer.py`, `test_prerelease_offer.py`
<!-- K2 amended at the maintainer's word, 2026-10-18: "같은 판 재설치는 그대로 유지" -->

**K3** Arming happens only in the Dashboard. Arming.arm accepts the Dashboard as its actor and refuses every other. It takes one capability at a time, or one together with the capabilities it requires that are not on, in the same confirmation, with every statement involved shown and each confirmed as a single capability is, and a policy on any of them refuses the whole. It needs the statement revision, the generation, the warnings and, for on, the Codex version the Dashboard showed, each still holding. Explicitly turning off a prerequisite first turns off its dependents. If a prerequisite becomes unavailable another way, a dependent set to stay on can remain enabled with the reason recorded. Every other surface (MCP, the icon, a card) may only turn capabilities off. No MCP tool arms, whatever a client sends, and the one-shot bridge can read status through the plug but cannot arm a capability. A capability that needs another turns it on in the same confirmation, and turning the needed one off turns off what needs it, named first (amended by the maintainer on 2026-10-15). (amended by the maintainer on 2026-12-28)  
*tested*: `test_advanced_arming.py`, `test_advanced_surfaces.py`
<!-- K3 amended at the maintainer's word, 2026-10-15: "다른 기능도 같이 켜져야 하거나 켜지게 하는 경우 있으면 둘 다 켜지게" -->

**K4** A capability is off by default, and it is advanced because it departs. Every capability starts off, entering the edition turns every one off, and a watched one never promotes itself. departs_from is never empty, and every id in it is a standard the standard edition keeps (0.1-0.7, A-J), so a capability that keeps every standard belongs in the standard edition.  
*tested*: `test_advanced_arming.py`, `test_advanced_registry.py`

**K5** Pause and consent precede every send. While paused no capability sends to Codex or starts Codex; answering what a person asks or directly tells it is not a send. Core puts a send to the plug only after the consent gate. A conversation switched off or a cancelled record is never put to it. A pause that commits after the pre-send look stops a route or channel at the launch guard. A pause stops start-with-Codex before any WMI create and a compatibility report before it asks GitHub anything. Every gate, the durable claim and the pre-send look stay core's (amended by the maintainer on 2026-11-10).  
*tested*: `test_plug_points.py`, `test_paused_residents.py`, `test_advanced_start_with_codex.py`, `test_advanced_marker_free.py`, `test_advanced_goal.py`, `test_advanced_report.py`

**K6** A failed measurement is a warning the person confirms. A measurement a route rests on that failed or has no pass for the Codex in force, a grade of FAILED_HERE, INCOMPATIBLE or UNKNOWN, or no Codex version known is shown in the statement and confirmed by arming. There are two exceptions. A capability cannot be turned on if one it requires failed here (FAILED_HERE), and a capability that failed here cannot be set to Keep on. Policy can also refuse through ForbidAdvanced, AllowedCapabilities and ForceShadow (for on) under Software\Policies\CodexAutoResume, HKLM and HKCU, read and never written. Together they read as the stricter, and as the strictest where unreadable (the maintainer, 2026-09-26, replacing decision C7). (amended by the maintainer on 2026-12-28)  
*tested*: `test_advanced_arming.py`, `test_advanced_goal.py`, `test_advanced_marker_free.py`

**K7** A new statement revision, an unconfirmed warning that a check or measurement the capability relies on failed or found it incompatible, a hook raising or a send it paid for becoming submission_unknown can turn a capability off. A new Codex version does not by itself turn a capability off. The product checks first and holds the capability back during the check. If the check finds that what it rests on went wrong, it turns the capability off. Otherwise it stays on with a notice. Re-arming is always possible except as K6 says. An unfinished check that times out without recording a version can also turn it off. A capability kept on (K8) stays on through these events. A resent continuation found twice turns off what sent it again: the once-more capability, or Keep on's Send again (amended by the maintainer on 2026-10-03). (amended by the maintainer on 2026-12-28)  
*tested*: `test_advanced_arming.py`, `test_advanced_goal.py`, `test_advanced_marker_free.py`, `test_advanced_keep_on.py`, `test_advanced_once_more.py`

**K8** Only the Dashboard offers Keep on, per capability, after its warning. Keep on can be set for a capability that is on, or in the same confirmation that turns on one that is off or watched. The Dashboard preselects Keep on when turning a capability on if the choice is available. Send again is set only with it, after its own warning. With Keep on, the events in K7 are reported without turning the capability off. A new revision, an unconfirmed warning and a new Codex version are noted; a hook that raises costs that one record; a paid send gone submission_unknown is held as core holds one, or with Send again is sent once more under the once-more rules. An unreadable version or grade holds the capability back unless the person has already confirmed that warning. If a previously known Codex version becomes unreadable, the capability waits (E1). Each is noted once, the most serious kept, until the person confirms again. The person's off, from any surface, always works and clears Keep on. The ceilings stay. ForbidAdvanced, AllowedCapabilities and ForceShadow read Keep on down first, and Send again applies only where AllowedCapabilities also admits the once-more capability (the maintainer, 2026-10-03). (amended by the maintainer on 2026-12-28)  
*tested*: `test_advanced_keep_on.py`
