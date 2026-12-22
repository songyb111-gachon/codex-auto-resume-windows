# Promises review at b8603e708

## Path order by exposure and consequence

1. Each interruption. Classify the latest failure, admit a task, wait, recheck, reserve and send. Getting this wrong sends unwanted work or strands a task.
2. Each look at Pending, the panel, the popup or a notice. Identity, stale clicks, deadlines and cancellation affect the person's next decision.
3. Persistent choices. Messages, timing, power, managed settings and privacy affect many future turns.
4. Opt-in advanced routes. Account, external delivery and scheduling mistakes can outlive the original task.
5. Less frequent installation, update, removal and compatibility checks. Prior INSTALL work covers much of this path.

## Findings

All commands run from the worktree in PowerShell with `$env:CARGO_NET_OFFLINE='true'`. The test names below select ignored regressions only.

### PROM-1 · a person sees it · A connection failure carrying 401 or 403 is retryable

G868–872 and S89 (A14) explicitly exclude both HTTP statuses. `policy/classify/failures:125–151,213–226,276` extracts the status but returns the known variant first. For both statuses inside httpConnectionFailed the observed answer was network_transient, eligible for automatic recovery. Other gates still apply. A person refused access could get repeated attempts instead of a request to intervene. I would keep the explicit refusal over the generic connection category. v0.6.26 `src/codex_auto_resume/failures.py:58,100,146–152` has the same precedence. The input is synthetic, with no claim about how often Codex emits it.

`cargo test --manifest-path rust/Cargo.toml -j 2 -p car-policy --test bughunt_prom -- --ignored an_http_auth` failed in `an_http_auth_refusal_is_never_a_retryable_connection_failure`.

### PROM-2 · a person sees it · A delayed courier can offer more than 30 notifications at once

E690–691,716. `adv/courier/outbox:92–114` counts creation times. `outbox:133–148` returned 31 distinct ntfy rows in a single pass after an hour without dispatch. `adv/courier/channels:413–462` tries every due row on an enabled channel. A backlog can therefore burst past the stated hourly sending limit. I would distinguish the existing intake limit from a recipient's delivery limit. v0.6.26 advanced `courier/outbox.py:58–67` and `courier/channels.py:226` also limit creation. No real delivery attempted.

`cargo test --manifest-path advanced/rust/Cargo.toml -j 2 -p car-adv --test bughunt_prom -- --ignored a_delayed_courier` failed in `a_delayed_courier_cannot_dispatch_over_thirty_notices_in_one_hour`.

### PROM-3 · latent · Both journal retention bounds can be exceeded after a write

S249 (D4) promises 5,000 events and 90 days. With 5,000 old entries, no active recovery and a write after 92 days, SQLite retained 5,001 events including all 5,000 old ones. `store/journal:16–18,100–132` prunes every 256th event and separately exempts active rows. Limiting the visible history at line 222 does not limit stored data. A low-volume installation can keep old entries for months. I would describe the retention as periodic with the active-record exception unless the bounds must be strict. v0.6.26 `store/journal.py:15–19,47–60` does the same.

`cargo test --manifest-path rust/Cargo.toml -j 2 -p car-store --test bughunt_prom -- --ignored journal_retention` failed in `journal_retention_applies_even_when_no_recovery_is_running` using the in-memory product schema.

### PROM-4 · cosmetic · Custom accepts a typed wait

S114 (A22) says closed list and never typed. G1273–1283 explicitly allows a range. `policy/classify/ladder:27–41,114–132,154–166` used 17 seconds, absent from the list. I would keep the bounded choice and amend A22 with the maintainer's agreement. v0.6.26 `ladder.py:8–9,104–106,130–133` explicitly permits it.

`cargo test --manifest-path rust/Cargo.toml -j 2 -p car-policy --test bughunt_prom -- --ignored custom_first_wait` failed in `custom_first_wait_comes_from_the_closed_list_in_a22`.

### PROM-5 · latent · A structured wait over a day disappears

G1379–1381 promises a first wait at least as long as Retry-After. `policy/classify/failures:92,249–272` returned None for 86,401 seconds in rateLimitExceeded. `engine/guard:55–59` then has no floor from the error. A future writer of this field could see a retry after the usual minute. G1381 says no Codex build was seen writing it. I would qualify the promise with the accepted range. v0.6.26 `failures.py:169–187` and `engine/guard.py:46–47` have the same limit.

`cargo test --manifest-path rust/Cargo.toml -j 2 -p car-policy --test bughunt_prom -- --ignored a_structured_retry` failed in `a_structured_retry_after_longer_than_a_day_still_sets_a_floor`.

### PROM-6 · a person sees it · QWORD policy values also pause recovery and reduce attempts

G1600–1610 lists DWORD and says a wrong type is ignored. `platform/registry_reads:68–72` supplies both widths. `policy/settings/managed:94–106,200–210,225–229` accepted QWORD 1 for DisableAutoResume and MaxRecoveryAttempts. The effective pair was true and 1. An administrator expecting no effect can stop all recovery. v0.6.26 `managed.py:106–114` deliberately takes both. I would document both accepted types.

`cargo test --manifest-path rust/Cargo.toml -j 2 -p car-policy --test bughunt_prom -- --ignored wrong_registry_type` failed in `wrong_registry_type_is_ignored_for_dword_policies`. Inputs were synthetic registry entries.

### PROM-7 · a person sees it · Detection asks for live usage while offline with no recovery due

G539–541,1446–1452, S223 (C9), L878,936. With Wait for an internet connection on, simulated Windows offline, an unknown failure tag and a 95% primary window, the standard engine populated its initially empty usage cache in collect. There were zero recovery records. `engine/detect:306–310,403–413` does not consult `engine/freshness:360–385` before asking. This can start Codex's usage helper during detection even when the person expects it to wait. I would respect the offline choice and document the new detection read. v0.6.26 `engine/detect.py:201–209` had no corroboration read. The ordinary offline check existed in `engine/freshness.py:254–259`. This predates R5.

`cargo test --manifest-path advanced/rust/Cargo.toml -j 2 -p car-adv --test bughunt_prom -- --ignored detection_with_no` failed in `detection_with_no_recovery_due_does_not_read_usage_offline`. Uses the common repeat fixture and null plug, with a simulated backend.

### PROM-8 · latent · A clock correction schedules another weekly update check

E1645–1659. The stored last check blocked another check one minute later. Correcting the clock backwards by two minutes returned a new check errand immediately. `adv/engine/updatecheck:605–615,626–640` treats a negative age as outside both intervals. This permits another automatic GitHub request within the promised week. I would preserve the weekly spacing across small corrections. v0.6.26 advanced `engine/updatecheck.py:249–263` uses the same lower bound. No check was executed.

`cargo test --manifest-path advanced/rust/Cargo.toml -j 2 -p car-adv --test bughunt_prom -- --ignored correcting_a_fast_clock` failed in `correcting_a_fast_clock_does_not_schedule_a_second_weekly_update_check`.

### PROM-9 · a person sees it · Quiet hours precede compatibility in the actual gate order

S71 (A8) puts compatibility second and schedule seventh. With a due failure, quiet hours and an incompatible engine, the recorded decision was consent PASS, schedule WAIT quiet_hours, engine_compatible UNKNOWN not_checked. Pending cannot explain the incompatibility from that look. `engine/dispatch:120–149,166–170,190–203` returns before consulting the engine. I would describe the actual short circuit separately from the order in which the 13 results are displayed. v0.6.26 `engine/dispatch.py:57–71,82–92` also checked schedule first.

`cargo test --manifest-path advanced/rust/Cargo.toml -j 2 -p car-adv --test bughunt_prom -- --ignored an_incompatible_engine` failed in `an_incompatible_engine_is_checked_before_quiet_hours_as_a8_says` using the standard engine and null plug.

### PROM-10 · a person sees it · Pending reports a send after a proven launch failure

L776, S74 (A9), S528 (J7). After the only queue launch failed to start, the record had queue_process_not_started and null submitted_at. Three minutes later the actual reason resolved to “A continuation went to this conversation less than 15 minutes ago.” `engine/delivery:375–417` clears submitted_at, `store/claims/mod:272–277` retains the claim for pacing and `engine/dispatch:335–356` chooses thread_submission_cooldown. Keep the cap and describe a recent attempt. v0.6.26 `engine/delivery.py:210–226`, `engine/dispatch.py:160–171` and `locales/en.json:745` share this behaviour.

`cargo test --manifest-path advanced/rust/Cargo.toml -j 2 -p car-adv --test bughunt_prom -- --ignored a_failed_launch` failed in `a_failed_launch_must_not_tell_the_person_a_continuation_went_to_codex` using the standard engine, simulated launch and English catalog.

## Suspected

- E1751,1773. `adv/engine/autoswitch:357?416,431?448,641` drops switch stamps later than the current clock. A backward correction might remove recent switches from the ten-per-day count. v0.6.26 advanced `engine/autoswitch.py:248` has the same check. I did not simulate a complete account switch or establish that the other guards would allow an extra one.
- L1178?1179. `watcher/checkup:192?199,775?777,847,1044` summarizes only the latest turns it saw. An earlier failure followed by a successful turn or a conversation beyond the scan bound might be described as no failure in 72 hours. I did not run the full diagnostic with omitted conversations. The intended meaning may be no current recoverable failure.
- G1740?1748. `engine/delivery:215?223,258?270,293?310` can fall back to the ordinary message if the one-time file cannot be read or spent. I did not inject a sharing violation across the read, recheck and spend, or verify whether the user sees a warning.

## Coverage and limits

The three integration files are `rust/crates/car-policy/tests/bughunt_prom.rs`, `rust/crates/car-store/tests/bughunt_prom.rs` and `advanced/rust/crates/car-adv/tests/bughunt_prom.rs`. The last also runs the standard engine in the existing cross-edition repeat fixture. All ten tests failed at their intended assertions when selected with `--ignored`. The ordinary targets reported 4, 1 and 5 ignored respectively. No behaviour change. Python comparisons are by tag source. I compared the relevant paths with 8afc5b77d, including the typed classifier, managed values and store changes. I found no evidence tying these ten differences to the current restructuring.

The table is a grouped source review. It does not certify every sentence independently. I prioritised the numbers, absolutes, actions and consequences over installation history, illustrations, explanations of other products, every error string, translated wording and release procedure. Some K entries check a constant or a branch only, as indicated. I did not run a desktop, live Codex, any real installation, power action, remote service, registry change, clock change, long-running stress test, full CI or bundled Python. I did not exhaust every advanced combination or check the replacement window's drawing.

Maintainer decision requested for A8, A14, A22 and D4. In particular, confirm whether an HTTP authentication refusal should take precedence over a named transient transport error. The tests assert the written promises so a decision to amend the words can be considered separately.

Read CORE, CONTROL, INSTALL and FLOW findings and exclusions first. No repeat findings here. G, E, S and R denote docs/GUIDE.md, docs/EDITIONS.md, docs/STANDARDS.md and README.md. L denotes src/codex_auto_resume/locales/en.json. Crate locations use `name/file:line` for `rust/crates/car-name/src/file.rs:line`, with advanced/ prefixed for adv. A shorter path in the same cell uses its preceding crate or directory. Python paths are relative to src/codex_auto_resume/ or advanced/src/codex_auto_resume_advanced/. K means kept at the indicated decision, N means not kept, D needs a real desktop or external service. Rows group related sentences. A source check does not demonstrate live delivery.

| Lines | Promise | Decision or effect | Verdict |
|---|---|---|---|
| G5–35 | Exact interrupted thread, known temporary failures, usage before sending | policy/classify/failures:207, engine/detect:373, engine/dispatch:290,365,480,648 | K for ordinary failures. See PROM-1 and PROM-7 |
| G36–43 | Controls, local watcher, current app ownership | control/actions:139, engine/dispatch:297, surface/tray/model:31 | K for gates, D for Windows display |
| G50–145 | Setup, repair, shortcut ownership and Apps entry | bin/setup:290, platform/shortcut:591, platform/addremove:130 | D for installer, shell and restart |
| G146–313 | Plugin, archive, one installation and update | bin/cli:1586, platform/startup:336 | D for downloads, marketplace, 60 s handover and packaged app |
| G314–374 | Pick another version and preserve less permissive state | store/downgrade:1 | D for picker, checksum, 400 s and completion |
| G375–449 | Panel, card and Dashboard appearance | control/mcp/panel:1, surface/notice_card:37 | D for visual behaviour |
| G450–482 | Exact switches, Retry now, usage cache and cancellation | control/actions:188,312,413, engine/freshness:71,107 | K at request and cache, see FLOW for consumption |
| G483–524 | Rescan proof, postponement, hold and one-time words | watcher/rescan:93,157, control/actions:493,532,575,602,852 | K at control boundary |
| G527–550 | Subtract whole used percent from 100 | words/words:211 | K |
| G551–624 | Tray state, cycle timing, popup controls and language | brand/tray_motion:1, surface/popup/model:21,667, watcher/surface:110 | K for 3 tasks, D for Windows timing and placement |
| G625–668 | App must hold exact conversation, ambiguous delivery waits | engine/dispatch:290–320, engine/options:84, engine/routes:89 | K for standard, D for real app ownership |
| G669–744 | Shared controls, edition boundary, no second submission | control/actions:139, store/claims/mod:88, engine/dispatch:638–652 | K for normal dispatch, packaging outside Rust |
| G745–770 | Reason and marker, exact argv, read ownership | policy/classify/continuation:526, codex/transport/mod:622, engine/dispatch:652 | K for message, D for inventory |
| G771–799 | Queue flags required and engine rechecked | codex/transport/mod:243,361–384, transport/route:10, codex/compat/evaluator:147 | K for default route, D for update timing |
| G800–854 | Compatibility evidence and reporting separate | codex/compat/standing:328–341, compat/report:259, control/ownreport/document:1 | K at verdict, D for GitHub |
| G855–876 | 408/425, 429 and 5xx, terminal errors never retried | policy/classify/failures:22–40,154–161,213–226, ladder:164 | N PROM-1 |
| G878–912 | Changed Codex, repeated checks, structured errors before phrases | watcher/watchloop:899, watcher/watchloop/selfcheck:7, policy/classify/failures:218–243 | K for precedence, D for repeated live samples |
| G913–923 | Chain budgets, 5 per day, 15 minutes apart | engine/options:80–91, engine/dispatch:268, store/claims/mod:272 | K for limits |
| G924–984 | Preview, panel changes, destructive actions | control/preview:38, control/mcp/tools:248,281–327 | K for descriptors, D for prompts and 15 s refresh |
| G985–1096 | Source, commands, conversion and 6 h default | bin/cli:1586, store/downgrade:1, policy/settings/fields:79–80 | K for default, D for installed commands |
| G1098–1140 | Fallback, UUID, labels and actions | codex/labels:12, surface/notify:157,310,394, notice_card:109 | K for payload, D for Windows fallback |
| G1141–1202 | Cancel, hold, fixed URIs and state notices | surface/notice_uris:20,41, control/actions:188, engine/announce:41 | K for model, D for OS delivery |
| G1203–1229 | Optional once-only notices, stalled turns, one week | policy/settings/fields:113–123, policy/classify/needsyou:15–19, engine/notices:29–77 | K at registration |
| G1231–1270 | Category, appearance and notification defaults | policy/settings/fields:69–136 | K |
| G1271–1311 | Own values, days, units, bounded waits | policy/settings/ownvalues:148–200,226–282, policy/classify/ladder:69–70 | K for duration and days |
| G1312–1336 | Quiet window, objection 1–60 min default 5 | policy/classify/quiet:18, policy/settings/fields:154–172, engine/announce:275 | K for settings, see FLOW for schedule exceptions |
| G1337–1367 | Observe, new conversation and project holds | policy/settings/fields:173–185, policy/classify/projects:16,34, store/policy:217,288 | K at selection |
| G1368–1393 | Five waits, first minute on 429, jitter, ceiling | policy/classify/ladder:114–166,204,239, engine/guard:36–64 | N PROM-5 for long Retry-After |
| G1394–1415 | Task and context guards | engine/guard:68, policy/classify/guards:18–40 | K for opt-in capture |
| G1416–1452 | Sleep, awake cap, network before usage | watcher/waking:117,188, engine/freshness:360–385 | N PROM-7 at detection, see FLOW on wake |
| G1454–1511 | Batch warning and last power decision | control/power:23–29, watcher/afterwork:254,551,635, platform/powerdown:37 | D for Windows privilege, input and shutdown |
| G1512–1545 | Memory guard, stop, status opt-in | policy/settings/memguard:15–17, fields:253, watcher/health:94,106,140 | K for defaults, D for live counters |
| G1546–1590 | Logs, demo, check latest 72 h | control/tools:16–18, watcher/demo:32, watcher/checkup:15–20,777–847 | K for check bounds, D for UI timer |
| G1591–1631 | Managed switches, lower ceiling, unreadable policy | platform/registry_reads:72, policy/settings/managed:94–112,188–230,269 | N PROM-6 for type, K for merge and unreadable |
| G1632–1661 | Three extras, alias and folder checks, removal | policy/settings/homes:17–19,101,177,209, watcher/homes:163, platform/homelock:47 | K for validation, D for locking across processes |
| G1662–1699 | Explicit locale before first Windows language, accessibility | words/l10n:156,178–201 | K for resolution, D for scaling and reading |
| G1700–1757 | 2,000 input characters, placeholders, 50 overrides, once-only words | policy/classify/continuation:29–31,116,315,462–514,683, engine/delivery:258–351, dispatch:638–645 | K for normal path. No simulated file failure |
| G1758–1837 | Sign-in ownership and uninstall | control/lifecycle:270, platform/startup:300,336,349, bin/cli:1731, platform/shortcut:591 | D for real registrations and purge |
| G1838–1913 | Read-only, last checks, UUID, separate argv, uncertain delivery, counters | store/validate:20, engine/dispatch:365,480,648, codex/transport/mod:622, watcher/numbers:54 | N for repeated exclusion in G1884 (PROM-1), K for listed dispatch checks |
| G1914–1986 | Official traffic, downloads, rollout limits and message storage | codex/transport/mod:638, codex/rollout/scan:164, control/oncewords:21, policy/settings/mod:540 | D for network, K for storage locations |
| G1987–2100 | Limitations, tests, security and links | engine/dispatch:297,365, platform/spawn:24 | K for waiting. Build, historical and external claims outside runtime |
| E9–76 | Standard boundaries, opt-in, trip and re-arm | adv/arming:41,51,1217, adv/state/scoped:194 | K at capability boundary, D for Dashboard |
| E77–162 | Count one shared send per hour slot and separate daily limits, warnings | adv/state/spend:28–29,65–105, adv/engine/localproof:56–62 | K for grouped counts, not every threshold exercised |
| E163–225 | Installed start with Codex | control/codexstart:1, adv/control/codexstart:1 | D for WMI and app exit |
| E226–250 | 5 s restart, three per hour, planned exits excluded | adv/engine/supervise:32–36,320–341 | K |
| E251–278 | Wake lead 1, 2 or 5 minutes | adv/engine/wake:29–33, adv/win/waketimer:1 | K for lead, D for waking |
| E279–359 | Marker-free identity and conditional Stop hook | adv/engine/markerfree:60, adv/hook/handler:41–47, adv/engine/hookclaims:54–58 | D for Codex support and hook delivery |
| E360–407 | Goal holds ordinary continuation up to 10 min | adv/engine/goal:48,165, engine/dispatch:388 | K for interval, D for goal activation |
| E408–436 | Capacity waits 1/2/4/5 min, 96 daily, two hours default | policy/classify/ladder:58–61, adv/engine/capacity:15–18 | K for constants |
| E437–483 | Compaction deadline, fallback after attempts | adv/engine/compact:24, adv/engine/fallback:26–32 | K for defaults, D for model transition |
| E484–572 | Error rules, 10/15/30 min waits, give up twice, sign-in proof | policy/classify/failures:421–450, ladder:54–55, adv/engine/admitted:28–32 | K for admission classes and waits |
| E573–624 | Early readings 5 min apart, second chance between 15 min and 6 h | adv/engine/earlyreset:18–25, oncemore:37, engine/options:101–102 | K for spacing |
| E625–680 | Send now expires in 15 min, notice link opens Codex | adv/control/sendnow:19–24, opencodex:37,51 | K for expiry, D for handler |
| E681–718 | Courier every minute, 30 messages per hour, three tries, seven days | adv/courier/launch:22, outbox:18–23,92–114,133–148, channels:413–462 | N PROM-2 for dispatch, K for enqueue and age |
| E719–774 | Status every 10/30/60 min, fleet every 5 min, 16 files of 16 KiB, 5 s bound | adv/engine/feed:16, fleet:29–32,42,428 | K for limits, D for share response |
| E775–851 | Local status and opt-in controls, 1 KiB request limit, three restarts | adv/courier/api:43–58,315–381, adv/engine/remote:28–32 | K for route limits, D for live server |
| E852–901 | Telegram pairing, five wrong codes, freshness and actions | adv/courier/keep:30–31, telegram:38–55,118,295 | K for parameters, D for service |
| E902–957 | Four credit rules, 2/day and 7/week, poll every 15 min | adv/state/resets:25, adv/engine/credits:38–41, resetwatch:29–30 | K for limits, D for actual credit use |
| E958–1019 | Reset words, 30 min hold, long text and Windows argv | adv/engine/resetmessage:29–34, policy/classify/continuation:50–65,208–213 | K for limits |
| E1020–1045 | 45 s, 2–8 workers, default 2, MQ decision | codex/transport/mod:53, adv/engine/parallel:13–16,73–96,106–113 | K on product binding |
| E1046–1104 | Deferred queue 3 days default, absolute 30 days plus 1 h, idle target | adv/engine/foropen:32–33, engine/foropen:18, adv/engine/opentarget:33–34 | K for times, D for opening |
| E1105–1169 | Run locally 1–6,8,12 h, default 1, CLI/IDE | adv/engine/headless:27–31, sessions:12, codex/eligibility:25–26 | K for choices, D for handover |
| E1170–1233 | No reply, five subagent lines, three unmeasured continuations | adv/engine/emptyreply:41–44, subagent:44, keepgoing:42, adv/control/keepgoing:17 | K for bounds |
| E1234–1299 | Later messages, recurrence and ten 20 MiB images | adv/state/prompts:24–26, adv/engine/promptqueue:33–59, adv/images:14–16 | K for image limits, D for delivery |
| E1300–1384 | Steer 120 s, 60/120 caps, 30 d history, chat 2,000 | adv/engine/steer:29–32, adv/control/steer:29, adv/engine/chat:20–22 | K for limits |
| E1385–1440 | Conversation selection, meter 5–60 min, warn at 85% | adv/engine/everyconversation:26, usage:411–416 | K for meter, D for origin |
| E1441–1510 | Wrap at 90%, ask stop 95%, pause 97% | adv/engine/usage:417–419, wrapwords:20, usagestop:33–38 | K for defaults, D for actual stop |
| E1511–1577 | Analytics every 10 min, 7/30/90 d, selected tasks before power | adv/engine/analytics:36–39, powertasks:28–32 | K for analytics period, D for power |
| E1578–1642 | Early five-hour window and wordless turn | adv/engine/anchor:25–28, silent:34, engine/routes:305–339 | D for live window and accepted turn |
| E1643–1669 | Weekly idle check, 120 s and policy | adv/engine/updatecheck:33–35,449,492,622–640,830 | N PROM-8 on rollback |
| E1670–1777 | 30 min identity check, saved accounts every 10 min, 5 min wait, 2 min idle, 10/day | adv/engine/account:36, autoswitch:35–40,416,641, adv/control/autoswitch:504–514 | K for forward clock, D for actual restart |
| E1778–1943 | Historical Python, compatibility report, switch and update | adv/compatdata:1, adv/report/flow:1, bin/setup:290 | D for edition artifacts, service and install. Roadmap excluded |
| S25–47 | Standard limits and opt-in exceptions | policy/plug/edition:1, adv/arming:51, engine/dispatch:297 | N for sign-in status (PROM-1), D for packaging |
| S50–56 A1–3 | Single watcher dispatch to exact UUID, queue flags | engine/dispatch:427,648, store/validate:20, codex/transport/mod:622,778 | K for default route |
| S59–68 A4–7 | Marker, durable claim, uncertain outcome and withdrawal | policy/classify/continuation:52, store/session:184, claims/mod:354, engine/delivery:375–424, codex/transport/mod:787 | K for claim and uncertain state |
| S71 A8 | 13 checks run in stated order | engine/dispatch:120–203, policy/classify/gates:366,395 | N PROM-9 |
| S74–83 A9–12 | Give back unsent claim, app, loaded and usage rechecks | store/claims/release:34–80, engine/delivery:103, dispatch:297,480, freshness:71 | K for checks. Reset deadline exception in FLOW |
| S86–89 A13–14 | Structured first, 401 and 403 excluded | policy/classify/failures:207–245 | N PROM-1 |
| S92–102 A15–18 | Desktop, latest failure, newer work, projection | codex/eligibility:157,204, source/failed:14, engine/dispatch:240–246,325 | K for selection and lag checks |
| S105–111 A19–21 | One per conversation, launch and chain limits | store/claims/mod:88,272–294, engine/options:80–91, delivery:393–404, policy/settings/fields:69–71 | K for constants, conservative daily count |
| S114 A22 | Only listed waits, jitter and rate-limit minimum | policy/classify/ladder:114–166,204, engine/guard:55–64 | N PROM-4, see PROM-5 |
| S117–123 A23–25 | One interruption, at most three budget restores, recheck only | store/records:112, actions:18,222–311, control/actions:312 | K for control limits |
| S126–138 A26–29 | Message decided before reservation, template limits, buttons and switches | engine/dispatch:500–518,602, policy/classify/continuation:116, control/actions:413, surface/notice_uris:41 | K at validation |
| S141 A30 | Required queue flags | codex/transport/mod:43,244,361, transport/route:10 | K with second route off |
| S146–158 B1–5 | Read-only SQL, trusted schema off, helper methods, generation | codex/sql:205–219, appserver/mod:36–44,347–365, source/mod:282 | K at entry points, D for Codex side effects |
| S161 B6 | 256 KiB metadata, 8 MiB reset, 32 MiB rescan | codex/values:14–16, rollout/scan:152–164, rollout/mod:57, source/failed:586–599 | K for bounds, N for usage-limit-only scope (PROM-7) |
| S164–176 B7–11 | Bounded text, labels, no credentials, numeric usage | codex/source/failed:277–328, labels:41, usage:41, policy/classify/failures:321 | K for labels and parsing. No exhaustive negative proof |
| S179–194 B12–17 | Passive inventory, no GUI driving, probe isolation and seams | engine/freshness:216, engine/seam:193, platform/presence:40 | D for OS inventory, architectural assertions outside live check |
| S199–220 C1–8 | Standard traffic confined to explicit setup and update routes | codex/transport/mod:622, adv/courier/launch:22 | D for host list, redirects, build imports and remote service |
| S223 C9 | Usage read only due or on request, reused 30 s | engine/freshness:71, detect:403–413 | N PROM-7 |
| S226–235 C10–13 | Telemetry options, marketplace and panel | codex/transport/telemetry:1, control/mcp/panel:1 | D for external traffic |
| S240–246 D1–3 | Bounded state and fixed logs | store/session:259–270, store/validate:20, config/logbook:1 | K for validation, D for external disclosure |
| S249 D4 | 5,000 events and 90 days | store/journal:100–132 | N PROM-3 |
| S252–258 D5–7 | Export refuses overwrite, labels 72, XML escaping | control/diagnostics:698–733, codex/labels:12, surface/notify:157–176 | K at these boundaries, prior redaction work excluded |
| S261–276 D8–13 | Static scripts, codes, opt-in purge, first Windows language | surface/notify:218–236, bin/cli:1731, words/l10n:178–201 | K for locale, D for uninstall and script execution |
| S281–293 E1–5 | Unavailable gates wait, damaged state, 4 MiB settings limit | engine/dispatch:215–246,365, store/session:172–270, store/open:76, policy/settings/mod:53,421,547 | K for checked refusals and size |
| S296 E6 | Cut-off outcome by progress | engine/outcome:21–131, codex/source/failed:440 | K for outcome paths |
| S299–320 E7–14 | Stop, uninstall, failed downloads, notification and transient failure | control/lifecycle:226,403, watcher/toasts:16–66, watcher/watchloop:49,854 | D for installer errors, IPC, OS fallback and logon |
| S325–337 F1–5 | Per-user paths, ownership and links | platform/startup:20–24, shortcut:591, links:37–48, homelock:47 | D for actual ACLs and ownership |
| S340–364 F6–14 | Process placement, locks, sign-in, upgrade and no Python | platform/spawn:24, homelock:126, control/lifecycle:270, bin/setup:290 | D for packaged installation and jobs |
| S367 F15 | Privilege and power calls, no force | platform/powerdown:105,181,237–267 | K for call flags, D for live sessions |
| S372–381 G1–4 | Local fail wins, evidence promotes a local pass only | codex/compat/standing:215–237,321 | K for decision, historical evidence excluded |
| S384–393 G5–8 | Cache and report validation, stamps, display codes | codex/compat/cache:79–119, standing:183–187, report:136–161,259,446 | K for parsing and freshness |
| S396–408 G9–13 | Bundled data, reports separate from local grade | codex/compat/standing:321, compat/reported:15–18,122 | K for separation, D for release data |
| S413–419 H1–3 | Fresh state disabled, default switches, message controls | store/schema:149, policy/settings/fields:69–145, control/mcp/tools:281 | K |
| S422–431 H4–7 | Pause, cancel chain, hold and observe | control/actions:139–251, store/actions:72–176, policy/classify/gates:75, engine/announce:293 | K for control decisions, D for live withdrawal |
| S434–452 H8–14 | Tool hints, hiding, switches, locale, power | control/mcp/tools:248, store/actions:369, engine/detect:464, words/l10n:187, control/power:25 | K for hint and hide mechanisms, D for client conduct |
| S457–505 I1–17 | Actions, publish, attestation, signing, acceptance | Outside the Rust runtime | Release process unverified |
| S510–525 J1–6 | Evidence, screenshots, stated limitations and acceptance | Outside the Rust runtime | No capture or live acceptance |
| S528–537 J7–10 | Honest state, statistics from five outcomes, notices, countdown | store/watcher:348–469, engine/announce:41, control/actions:312 | N PROM-10, K for rate denominator |
| S540–549 J11–14 | Compatibility grades, attention and seen state | codex/compat/standing:215, control/seen:113–163 | K for state distinction, D for icon and contrast |
| S554–565 K1–4 | Edition isolation, explicit arming | adv/arming:41, adv/state/scoped:194, bin/setup:290 | D for archives, update selection and Dashboard confirmation |
| S568–578 K5–8 | Consent, narrowing, trip and keep-on | engine/dispatch:120,174, adv/engine/parallel:91–113, adv/arming:51,1217 | K for sampled guards, D for all live capability transitions |
| R1–43 | Same UUID through queue, known failures, do not resend | codex/transport/mod:622–638, engine/delivery:419, engine/detect:373 | K for exact queue path, corroboration caveat in PROM-7 |
| R44–61 | Scope, exclusions, privacy, must be open | policy/classify/failures:213–226, engine/dispatch:297 | N PROM-1, D for telemetry |
| R62–126 | Standard default, no admin, one installation | bin/setup:290, platform/startup:20–24 | D for setup and download |
| R127–137 | Enabled settings, Cancel, Dashboard and pause | policy/settings/fields:82–112, surface/notice_uris:41,87, control/actions:139,188 | K for action mapping, D for displayed window |
| R138–176 | Popup, panel, notices and Dashboard | surface/popup/model:629–667, control/mcp/panel:1, surface/notify:394 | D for visuals |
| R177–199 | No speculative send, read-only and advanced exceptions | engine/dispatch:297, engine/routes:155, codex/sql:205–219 | K at standard gates |
| R200–242 | Windows requirement, removal defaults and links | bin/cli:1731, platform/shortcut:591 | D for installer and OS, links excluded |
| L106–125,511–513 | Compatibility grade, others' reports and route | codex/compat/standing:215–237, compat/reported:122, transport/route:10 | K for grade, D for refresh UI |
| L149–186,368–371,556–559 | Cancellation, custom fallback, refusal and preview | control/actions:807, control/preview:38, policy/classify/continuation:116,479–514 | K at validation and rendering |
| L194–240,413–427,467–488 | Update, start, conflict and restart messages | control/lifecycle:270,317, watcher/watchloop/selfcheck:149 | D for install and window |
| L300–303,360–367,372–374 | Gate explanations, locale, card, theme and motion | policy/classify/gates:395, words/l10n:187, surface/notice_presence:115 | K for gate decoding and locale, D for appearance |
| L436–457 | Cancelled, failed, uncertain and reset notices | surface/notify:394,487,538,570, engine/announce:41 | K for payload, D for OS |
| L517–554 | Panel restrictions, watcher start, countdown | control/mcp/tools:281, control/lifecycle:317, surface/popup/model:629 | K for custom-text restriction, D for client |
| L562–596 | Category labels, recheck receipt, restore | policy/classify/failures:22–40, engine/freshness:107–175, control/layer:310–341 | K for classification and restore of preferences. Homes explicitly separate under G1645 |
| L628–674 | Statistics windows and times | control/records:432–452, store/watcher:348–469 | K for period |
| L689–751 | Quiet hours, observe, holds, project limit 50, postpone max week | policy/classify/quiet:22, projects:16, engine/announce:275,293, control/actions:575 | K for controls, see FLOW for edge cases |
| L752–774,777–789 | Receipts, disabled, pending, usage and thread state | control/records:44, engine/dispatch:120–334,365–387 | K for ordinary standard reasons |
| L775–776 | Daily count and last send | store/claims/mod:272–294, engine/dispatch:335–356 | N PROM-10 for cooldown. Daily wording also counts claims |
| L790–838 | Custom waits, jitter, guards and retry preview | policy/classify/ladder:154–204, engine/guard:55–80 | N PROM-5 for L822 |
| L843–866 | Managed ceiling, needs-you notices and age | policy/settings/managed:269, engine/notices:29–77 | K for ceiling and age |
| L877–879,936–938 | Sleep, offline and awake hold | watcher/waking:117–188, engine/freshness:360–385, engine/detect:403 | N PROM-7 at detection |
| L895–935,967–980 | Power countdown and shutdown | watcher/afterwork:254,551, platform/powerdown:181,237–267 | D for power |
| L957–958 | Per-check memory and status | watcher/watchloop:886,901, watcher/health:94–147, policy/settings/statusfile:50,245–300 | K for scheduling and ownership checks |
| L1004–1014,1242–1245 | Conversation overrides, remove postponement, one-time words | policy/classify/continuation:29,462,683, control/actions:532, engine/delivery:293–351 | K for ordinary path |
| L1028–1120 | Logs, permissions, units, version conversion and warning | control/tools:16–18, policy/settings/ownvalues:148, store/downgrade:1 | D for installer and ACLs |
| L1129–1150 | Three homes, consent, removal | policy/settings/homes:17,209, watcher/homes:163 | K for maximum, D for app reach |
| L1156–1236 | Local evidence, recent turns, skipped conversations | control/ownreport/document:1, watcher/checkup:15–20,192,777,1044 | K for latest-turn scope, see suspected summary ambiguity |
| L1262–1362 | Install options, unfinished operation and plugin | bin/setup:290, control/lifecycle:226 | D for setup and plugin |
| L1371–1387 | Rescan, account change | control/actions:852, watcher/rescan:157, adv/engine/account:36 | K for decision boundaries, D for account change |
| L1388?1390 | Python fallback wording | E1778?1785, S361 | Historical strings, outside the current Rust runtime |
