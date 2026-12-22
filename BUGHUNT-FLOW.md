# FLOW recovery review

Base `b8603e708`. Review order by frequency and consequence

1. Every recovery goes through car-codex rollout and source, car-policy classification, car-store and car-scheduler. Missing a stop leaves the task idle. A mistaken stop can send into active work.
2. Each due recovery goes through car-engine checks, reservation, send and settlement. An interrupted write here can lose a recovery or duplicate a message.
3. Concurrent waits, quiet hours, wall-clock changes, restarts and multiple homes affect eligibility and timing. Check contention, write boundaries, DST and Windows paths first.
4. Watcher notices, tray and pending state tell the person whether to intervene.

## Findings

All tests below failed at their named checks on this checkout. Run from the repository root in PowerShell. Append a test name and `--exact` to isolate one. Paths under crates are relative to `rust/crates/`. All test names refer to `car-harness/tests/bughunt_flow.rs`. Python comparisons are from tag source under `src/codex_auto_resume/`.

```powershell
$env:CARGO_NET_OFFLINE = 'true'
$env:CAR_NO_POWER_ACTION = '1'
cargo test --manifest-path rust/Cargo.toml --locked --offline -j 2 -p car-harness --test bughunt_flow -- --test-threads=1 --ignored
```

### FLOW-1 · a person sees it · Retry now in an extra home can be consumed by the default engine

`car-watcher/src/watchloop.rs:750-761`, `car-engine/src/lib.rs:359-365,510-511`, `car-engine/src/freshness.rs:179-201`.
The default engine looks first. It attempts only its own records but sweeps every outstanding request from the shared store. It calls the refusal path without a consent vector, so even an eligible extra home gets "held". The second engine never asks for the new reading. GUIDE 463-475 and 1634-1640 promise a check in the right home.

`retry_in_extra_home_reaches_its_engine` saw zero sends and waiting_reset despite available usage. Running the extra engine first in a separate control produced one send. v0.6.26 has the same unfiltered sweep in `engine/__init__.py:64-73` and `engine/freshness.py:113-128`.

### FLOW-2 · a person sees it · A busy store loses the result of Retry now

`car-store/src/schedule.rs:362-369,395-414,482`, `car-engine/src/freshness.rs:126-137,183-203`, `car-store/src/journal.rs:240-245`.
The request file is removed before the transaction recording the answer or refusal. A writer holding BEGIN IMMEDIATE can outlast the busy timeout. The next tick has neither a request nor an explanation to show in Pending, contrary to GUIDE 467-475.

`busy_writer_does_not_erase_retry_feedback` held a second SQLite writer for one tick, released it and ran another. The request was gone and usage_checks_shown lacked the id. The assertion covers the missing explanation, independent of which branch consumed the file. v0.6.26 also takes the file first in `store/schedule.py:205-217` and `engine/freshness.py` before `store/schedule.py:270-288`.

### FLOW-3 · a person sees it · Quiet hours exhaust the day allowed after a reset

`car-engine/src/outcome.rs:252-260,294-305`, `car-engine/src/announce.rs:274-289`, `car-engine/src/options.rs:91`.
Parking clears a probe timestamp but the known-reset cutoff still uses absolute time since reset. GUIDE 1318-1321 excludes quiet hours from giving up on a limit.

`quiet_night_does_not_spend_the_after_reset_day` set an 18:00 reset and 18:00 to 08:00 quiet hours. Codex still reported unavailable without another reset. On the second morning, after ten non-quiet hours, the record became terminal_failure. v0.6.26 makes the same comparison in `engine/outcome.py:134,149-150`.

### FLOW-4 · latent · A launch can cross into quiet hours

`car-engine/src/delivery.rs:121`, `car-engine/src/dispatch.rs:647-689`, `car-store/src/claims/mod.rs:307-334`.
The last time check precedes logging and the launch transaction. A delay or clock jump into quiet hours leaves the launch authorized. The guard reads consent but never the clock.

`clock_crossing_into_quiet_before_launch_stops_the_send` advanced the fixture clock from 17:09:59 to 17:10:01 in the submission log callback. The backend launched once inside quiet hours. The test models a delay at that boundary. v0.6.26 has the same order in `engine/delivery.py:84`, `engine/dispatch.py:324-336` and `store/claims.py:64-79`.

### FLOW-5 · a person sees it · One occurrence of a repeated quiet hour is missed

`car-policy/src/classify/quiet.rs:84-100`, `car-engine/src/options.rs:356-367`.
For a quiet interval entirely inside the repeated hour, converting both endpoints to single timestamps protects only one occurrence. GUIDE 1318-1321 says the local clock governs across summer-time changes.

`both_occurrences_of_one_thirty_are_quiet` checked 01:15 to 01:45 under a simulated fall-back. Both instants read 01:30. The answers were true/false with earlier conversion and false/true with later conversion. The test exercises policy, without changing Windows time. v0.6.26 uses the same single pair of endpoints in `quiet.py:81-89`.


### FLOW-6 · a person sees it · A newer reset delays the check but is forgotten at the deadline

`car-engine/src/outcome.rs:252-260,294-325`, `car-codex/src/usage.rs:123-129`.
When the first limit ends and another window is exhausted, a new live reset changes next_retry_at but is absent from the saved reset_at. If the next reading still says blocked and lacks a timestamp, the 24-hour cutoff uses the original reset. This can end recovery at the first check after the new reset. STANDARDS A12 defines the real reset as the newest reported one.

`a_later_live_reset_starts_its_own_after_reset_day` supplied the later reading through the engine cache. It verified scheduling at the new reset plus 60 seconds. At plus 61 seconds the state became terminal_failure, two days after the first reset. v0.6.26 `engine/outcome.py:132-158` also uses the probe for delay but omits its reset from the update.


### FLOW-7 · a person sees it · The Rust reader fails to open an existing long-path Codex database

`car-codex/src/sql.rs:206-219`. On this Windows build the product's read-only connection failed for both copies at 280 UTF-16 code units. This prevents reading the threads needed to detect the interruption. No non-ASCII-only failure was observed.

`existing_codex_databases_in_long_homes_are_readable` copied the same state_5.sqlite and verified the bytes with Rust file I/O. The product query returned four threads for both 245-unit paths and failed for both 280-unit paths, with ASCII and Korean padding respectively. v0.6.26 `codex/schema.py` uses `sqlite3.connect(path.as_uri() + "?mode=ro", uri=True, timeout=3)`. That operation succeeded on scratch databases of both lengths and both spellings with local Python and SQLite 3.50.4. I did not run the release interpreter. The 8afc5b77d diff leaves this connection code unchanged. This is an observed build/environment difference. The test does not isolate the VFS or executable manifest.


### FLOW-8 · a person sees it · An interruption due after wake can require approval

`car-watcher/src/waking.rs:135-166`, `car-engine/src/freshness.rs:400-412`, `car-policy/src/classify/power.rs:100-106`.
GUIDE 1422-1429 explicitly excludes tasks whose time had not come at wake. The hold uses the time the engine checks, so an interruption due while Windows is already awake can be included and stay blocked until someone releases it.

`due_after_wake_before_next_tick_is_not_a_sleep_hold` simulated one hour asleep with the first check 30 seconds later. It verified the saved due time was ten seconds after wake. One row was held and nothing sent. v0.6.26 also uses the check time in `engine/freshness.py:282-285`.

### FLOW-9 · a person sees it · Correcting a slow wall clock triggers a sleep hold

`car-policy/src/classify/power.rs:80-97`, `car-watcher/src/waking.rs:135-166`, `car-engine/src/freshness.rs:394-419`.
A wall-clock correction can turn an awake minute into a reported sleep of an hour. With Ask after sleep set to 30 minutes, the watcher blocks the due recovery and says the PC slept. This is a change to epoch time, independent of the DST case. GUIDE 1422-1429 describes the two readings but omits this limitation.

`forward_clock_correction_does_not_require_sleep_approval` advanced the awake counter 60 seconds and wall time 3,660 seconds. It observed one hold and zero sends. v0.6.26 `power.py:91-99` and `runtime/waking.py:53-61` make the same inference. The two samples alone cannot distinguish this from actual sleep.


## Suspected

- `car-engine/src/announce.rs:66-81`, `car-engine/src/detect.rs:597-600,648`. State is committed before the notification callback. A process exit between these operations could leave a correct history entry but no card. I did not kill a watcher or establish whether another notice route covers that gap. No finding claimed.
- `car-engine/src/announce.rs:275-288`, `car-policy/src/classify/gates.rs:108-120`. A quiet-hours wait persists as next_retry_at. Shortening quiet hours might leave a previously parked row waiting for the old end. I did not verify all settings-change and rescheduling paths.

## Coverage and limits

- Checked the earlier CORE, CONTROL and INSTALL lists and exclusions first. Compared the cited Python sources and selected 8afc5b77d diffs. I found no change specific to R3–R5 that explains these results. The SQLite path result compares the connection call on this machine, not a full tagged run.
- Used the repeat fixture's scratch rollouts, history, queue, state, app identity, calls and clock. The busy case uses real SQLite contention. The timing cases use injected time. The extra-home case runs two engines in watcher order with one shared state store.
- Temporary controls, removed from the submitted tests, exercised two conversations due together, manual continuation in one, closing and reopening the app, recovery and a second limit in the other. One send settled as recovered, the manually continued task became superseded_by_user, Pending emptied and the second limit produced one further recovery. The first probe expected the less specific superseded label. Rechecking the actual user-specific state passed.
- Another control interrupted the engine immediately after reservation via the pre-send error seam, then used a newly opened store connection and a fresh engine over the scratch source and backend. Submitting became submission_unknown with zero sends. This simulated a boundary, not a process kill.
- Read the scheduling, claim and launch guards, queue and marker reconciliation, outcome transitions, Pending journal lookup, notice routing and tray counts. Did not run a GUI, notification delivery, a real watcher, a real Codex process, network calls, Windows sleep or OS clock changes.
- Did not exhaust every pair of writes, lock and corruption mode, partial rollout, settings race, cache lifetime, retry spread or ordering combination. No multi-day run, full CI, advanced plug suite or bundled Python comparison. No product changes.

