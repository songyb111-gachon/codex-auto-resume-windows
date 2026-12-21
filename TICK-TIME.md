# Where a Rust watch tick spends its time

## Scope and method

The December 13 baseline (`baseline/BASELINE.md`, `4febd8061`) measured `Engine.tick` with a fixed clock, already-registered usage-limit failures, and reset times an hour ahead. It reported Rust medians of 282.633 ms (10) and 2,863.796 ms (100), or 28.68 ms for each additional recovery between those sizes. The 10th–90th percentile ranges were 231.058–379.104 and 2,161.873–4,006.812 ms. These were ten interleaved rounds on a shared PC. The corresponding Python medians were 331.64 and 3,411.48 ms. The whole host's CPU and the tick latency are different measurements.

The measurement driver is `tests/rustdiff/tick_time.py`. It builds `car-harness` in the worktree's release target, locked and offline, with at most eight build jobs. It inserts temporary `Instant` spans, call and logical-byte counters, and Windows process CPU/thread cycle readings, then restores the original Rust bytes in `finally`. It uses the existing bench engine, a fixed clock, a null plug, no-op logging/notification, the loaded-app stand-in, and the real store and `LocalSource`. The bench rejects a send. The three environments are:

- **Corrected**: copy the 10/100 fixtures, retain the first conversation for 1 and remove all for 0, and rebase `threads.rollout_path` into the copy. Two warm-up ticks precede the samples.
- **Stale**: the same copies with the original absolute rollout paths retained, reproducing the old harness's path mismatch.
- **Cache**: corrected fixtures, with successful `LocalSource::resolve` answers reused within a measured tick. This deliberately changes the observation boundary for the stationary fixture. It is an experimental saving, with no product change or claim of parity.

There is an important fixture defect in the baseline. `bench/tick.rs:118–132,226–235` copies the tree without rebasing the absolute `state_5.sqlite.threads.rollout_path` values. Direct inspection of the 10-record baseline fixture confirmed that they point to the original fixture directory. `car-codex/src/rollout/mod.rs:402–425` rejects a path outside the configured home’s `sessions`. In that condition `eligibility` still opens and reads SQLite and resolves paths, but rejects the conversation before opening its rollout. Thus the baseline includes the checking cost for waiting records but cannot represent a normal eligible rollout read. It can also suppress failure collection and cause a false stale projection. Rebased paths are required for the workload's intended semantics.

The spans form a thread-local stack. Inclusive span times include nested work. Exclusive times subtract instrumented children. Calls count entries to functions and statement helpers, including failed attempts. `sql.connect` includes two setup PRAGMAs per connection. `store.commit` counts explicit COMMIT statements, including read transactions. Rollout bytes are logical bytes returned by the instrumented readers, which exclude read-ahead and kernel-level I/O. The process CPU clock and thread cycle counts measure different things. CPU time has coarse scheduling granularity, and cycle proportions can only estimate per-category CPU shares. Timing overhead, scheduler interference and CPU frequency make the wall times approximate. The database VFS was not instrumented. File-system path metadata checks and SQLite VFS opens/read-ahead are distinct from application-level file opens.

The headless host ABI measurement is separate from the engine bench. It uses a private scratch installation and private registry, with real engine, processes, launch, power, secrets, network and IPC guarded out. A copy of the zero-conversation fixture is installed at `home/config/state.sqlite` and its `poll_seconds` set to 5. The host therefore represents an empty idle world with the real engine unavailable, not an installation with an attached live Codex engine. The driver uses the in-process `run --supervised-child` ABI with a headless event pump. All measurements are on scratch fixtures with the required safety switches. Original fixtures are read only. No GUI/full test suite is part of the investigation.

## Call graph and candidate causes (from the source)

File names below refer to `rust/crates/` unless prefixed `tests/`.

1. **Repeated database discovery and schema validation (R5, with R6 batching).** `car-codex/src/source/mod.rs:280–301` (`resolve`) rediscovers the highest-generation database, performs a safe-path resolution, opens a read-only connection, and checks the required columns. The `with_db` caller at :320–338 then performs another safe-path check and opens the same file again before executing the actual query. `car-codex/src/paths.rs:149` lists the home and checks the candidate's type on every discovery. `car-codex/src/sql.rs:206–220` performs two setup PRAGMAs on each connection, and :224–249 prepares and materializes each query. `schema_ok` (:258–274) does `PRAGMA table_info` per required table. A fixed-generation fixture needs resolution and schema inspection once per kind, rather than per conversation per query. The product must still discover a generation change in an already-running source and refuse an incompatible newest generation even when an old compatible file survives (`tests/test_source.py:783–820`). Validate freshness and confinement before a decision involving a send. A cache surviving a tick or a migration is unsafe. The cache ablation cannot establish what happens if the generation changes mid-tick.

2. **Repeated per-thread projection and eligibility reads (R6 and R5).** `car-engine/src/freshness.rs:345–356` enumerates distinct waiting and watched conversations and calls `projection_now` per thread, even when a reset is far away. `car-codex/src/source/turns.rs:383–437` performs three `with_db` calls (through `ids`/`chain`/`eligibility`, then history, then `rollout_path`) when the projection table exists. The history table's existence is checked once per thread. Eligibility checks the state row and session-meta file, whereas `rollout_path` performs another state lookup and confinement check. `LocalSource::latest_failures` (`source/failed.rs:14–55`) independently calls `owner` per candidate. `owner` (`source/chain.rs:161–234`) reads the state database again and calls `chain`/`eligibility` for the same thread. Repeated owner/eligibility and projection computations can share a carefully bounded read snapshot of the state, history and rollout identity facts. However, every projection must still be observed before it falls due, because stale-since history determines whether the send is allowed (`tests/test_outcomes.py:1321–1350` and `tests/test_correlation.py:528–561`). A later owned or user turn, split identity and provenance must continue to be handled. Simply skipping the projection for waiting records would break frozen behaviour.

3. **Additional store queries and per-row data conversion (R3, R4, R6).** `car-engine/src/lib.rs:359–365` already reads pending usage requests at entry. Yet `dispatch.rs:114–151` reads settings and thread consent for each row, and `freshness.rs:88–137` reads the entire pending usage-request map for each waiting-reset row. `detect.rs:320–354,441–453` checks consent and reads the existing record for each eligible detected failure each poll. `car-store/src/session.rs:468–497` uses short transactions. `value.rs:217–249` prepares each statement and converts cells into Python-shaped `Value` objects. `dispatch.rs:104–111` and `freshness.rs:100` clone full records. There are 54 interruption columns in the fixture. R3 typed records and a read view, R4 typed settings and gates, and R6 batch-level evaluation can remove repeated conversions and work. Still observe changes to consent, Retry now requests, Pause and cancellation at the required points, and preserve the existing atomic claim/submission guard. A read snapshot for waiting decisions must not substitute for the pre-send safety checks. Store synchronous mode is FULL and journal mode is DELETE (`session.rs:1–6`). Replacing durable commits with volatile state is outside a shape-only restructure. The baseline allocation figures were 44,803 allocations / 3,604,189 bytes at 10 and 435,253 / 35,052,804 bytes at 100 (about 4,338 allocations and 349,429 bytes for each additional recovery). Allocation costs cannot be attributed to clones alone.

## Measurement: corrected fixture, HEAD `4f1602487`

Release build completed offline in 12m 56s. Five measured ticks after two warm-up ticks at each size, median [minimum–maximum], milliseconds. The spread is particularly wide at 100 on this shared PC. These times include instrumentation overhead and sandbox-induced file/SQLite costs. Use the stable counts and the within-run ablation for conclusions about scaling, rather than comparing these absolute times with December 13's times.

| Waiting recoveries | 0 | 1 | 10 | 100 |
|---|---:|---:|---:|---:|
| Wall ms | 29.3 [25.1–36.6] | 92.8 [82.9–109.8] | 594.1 [585.5–675.6] | 10,826.3 [8,572.6–22,509.3] |
| Process CPU ms | 31.3 [15.6–46.9] | 93.8 [78.1–109.4] | 593.8 [578.1–656.3] | 7,625.0 [7,578.1–8,406.3] |
| Codex SQLite opens | 4 | 14 | 104 | 1,004 |
| Codex SQLite statements (incl. setup PRAGMAs) | 14 | 46 | 334 | 3,214 |
| State SQLite opens within tick | 0 | 0 | 0 | 0 |
| State SQLite read transactions / explicit commits | 6 | 10 | 46 | 406 |
| State SQLite write transactions | 0 | 0 | 0 | 0 |
| State SQLite statements | 18 | 30 | 138 | 1,218 |
| Codex generation discoveries | 2 | 7 | 52 | 502 |
| Safe path resolutions | 4 | 20 | 164 | 1,604 |
| Rollout file opens / distinct files | 0/0 | 2/1 | 20/10 | 200/100 |
| Logical rollout bytes | 0 | 320 | 3,200 | 32,000 |
| JSON serialization calls | 0 | 3 | 30 | 300 |

Every count above was identical across the five measured ticks at that size. Each rollout is opened twice. Codex SQLite is read-only, the store's six fixed read transactions plus four per record are read-only too. No durable write commit was observed inside these ticks. A physical sync count would require instrumenting SQLite's VFS. The byte counts returned by the rollout reader are exact, but read-ahead is likely up to 585 bytes per open on these tiny files. Actual physical reads from the disk and bytes fetched by SQLite remain unknown.

The Codex state database accounts for 8/80/800 opens and history 6/24/204 opens at 1/10/100. The queue database was not opened. At 100 in the cache ablation, this became 401 state and 103 history opens. These count SQLite connection opens. Underlying database, journal and locking file handles were not counted.

### Exclusive wall attribution

Milliseconds median [minimum–maximum]. `path` includes directory discovery, safe-path resolution and confinement. `Codex SQL` includes open/options plus schema and data statements. The `state SQL/store` category also includes store transaction wrapper and row conversion. `rollout` includes session-meta parsing, file open and logical readline. The `JSON writer` is separate. Residual includes all non-instrumented operations and times between spans. The categories are disjoint per sample, so independently computed medians need not add to the median total.

| Category | 1 | 10 | 100 |
|---|---:|---:|---:|
| Codex SQL | 41.8 [37.0–48.0] | 273.1 [265.3–311.5] | 5,063.2 [3,815.3–10,517.9] |
| Path metadata/discovery | 33.5 [30.0–40.7] | 238.9 [229.5–271.7] | 4,470.6 [3,381.8–9,482.7] |
| State SQL/store | 11.0 [9.5–12.4] | 42.4 [33.2–46.7] | 713.9 [443.4–926.1] |
| Rollout/file, including parsing | 1.09 [0.78–1.75] | 11.25 [10.41–13.21] | 195.18 [158.41–475.90] |
| JSON writer | 0.018 [0.015–0.020] | 0.147 [0.138–0.156] | 2.646 [1.841–4.304] |
| Residual | 5.78 [4.95–6.99] | 35.61 [32.45–39.40] | 573.59 [499.91–1,104.16] |

The process CPU time and thread-cycle distribution agree that SQLite and path work dominate. Median shares of measured exclusive thread cycles at 1/10/100 are respectively SQL 44.69/46.11/46.51%, paths 36.38/40.16/41.03%, store 11.72/6.33/5.59%, rollout 1.18/1.87/1.92%, writer 0.02% each and rest 6.09/5.59/5.00%. Cycle proportions estimate CPU time because clock rates may vary. At 100, 7.625 s median process CPU is about 70% of 10.826 s wall, with 3.2 s of scheduling/I/O gap on the shared PC. Individual quantized CPU readings may exceed wall time at small sizes. The waiting fixture never reaches the send path or its waits. No real process or window enumeration is used by the bench backend. The tick has no deliberate sleeps in this path. Non-CPU wall residual cannot be assigned to disk waiting versus descheduling from these spans.

Estimated CPU milliseconds per category, multiplying each tick's process CPU by its exclusive cycle proportions, then taking medians and ranges:

| Category | 1 | 10 | 100 |
|---|---:|---:|---:|
| Codex SQL | 43.4 [34.9–48.0] | 274.8 [261.3–305.8] | 3,573.1 [3,472.1–3,909.6] |
| Paths | 34.1 [28.4–40.5] | 242.5 [225.7–263.8] | 3,128.4 [3,051.6–3,449.0] |
| State SQL/store | 11.3 [9.2–12.3] | 40.9 [33.6–45.6] | 445.0 [361.8–512.7] |
| Rollout/file | 1.07 [0.80–1.73] | 11.00 [10.45–12.74] | 148.45 [141.41–156.36] |
| JSON writer | 0.015 [0.014–0.017] | 0.127 [0.125–0.137] | 1.579 [1.540–1.738] |
| Rest | 5.71 [4.58–6.81] | 34.40 [31.65–37.56] | 388.61 [380.54–419.73] |

The exclusive remainder of `session_meta` after its file-open and readline spans is 0.193 [0.134–0.302], 2.028 [1.841–2.272], and 36.879 [27.536–65.085] ms. That bounds the session-meta JSON parse plus UTF-8 conversion, payload lookup and clone together. Error JSON parsing elsewhere is additional and is not isolated by this bound.

### Inclusive function costs (overlap with the exclusive table)

| function | 1 | 10 | 100 |
|---|---:|---:|---:|
| `LocalSource::resolve` (7/52/502 calls) | 40.6 [36.8–48.2] | 263.5 [256.3–301.1] | 4,870.0 [3,649.9–10,019.7] |
| `Engine::observe_projections` | 33.7 [29.5–43.0] | 342.0 [324.1–383.7] | 6,371.8 [4,280.1–11,865.1] |
| `Engine::collect` | 50.4 [46.5–57.5] | 239.2 [220.0–278.2] | 3,812.5 [3,574.5–10,150.1] |
| `Engine::attempt` (1/10/100 calls) | 1.77 [1.40–3.18] | 23.1 [17.0–27.3] | 411.5 [306.7–479.5] |
| `sql::connect` | 13.9 [11.2–16.0] | 91.2 [89.7–104.6] | 1,739.3 [1,284.2–3,495.3] |
| schema statements | 15.2 [12.9–16.9] | 94.5 [87.5–103.9] | 1,641.8 [1,226.3–3,365.4] |

The projection and collection spans contain resolution and SQL work, so their medians must not be subtracted together with those of `resolve` as separate savings.

### Existing baseline path condition (stale absolute paths)

| Waiting recoveries | 1 | 10 | 100 |
|---|---:|---:|---:|
| Wall ms | 111.3 [109.1–125.0] | 853.6 [784.9–919.7] | 7,106.4 [6,713.7–15,415.9] |
| CPU ms | 109.4 [109.4–125.0] | 671.9 [578.1–828.1] | 6,843.8 [6,375.0–7,625.0] |
| Codex SQLite opens | 14 | 104 | 1,004 |
| State read transactions / explicit commits | 8 | 26 | 206 |
| Rollout opens and bytes | 0 | 0 | 0 |
| Codex SQL ms (exclusive) | 53.7 [51.8–62.0] | 424.7 [382.8–450.4] | 3,457.8 [3,341.5–7,803.9] |
| Path/discovery ms (exclusive) | 41.8 [40.3–48.4] | 361.2 [337.6–398.9] | 3,065.7 [2,903.0–6,764.8] |
| `resolve` ms (inclusive) | 53.9 [49.5–61.7] | 403.9 [366.3–437.3] | 3,303.5 [3,160.3–7,281.4] |

There were five samples at each size. Exactly the same number of Codex opens, schema queries, data queries and path resolutions occurred in both variants. The stale paths removed all rollout opens and two state reads per record. The latter are the collection consent and existing-record checks that are never reached for the refused conversation. Thus the absolute-path defect is confirmed by the runtime counters. It does not account for the repeated DB open and path overhead. CPU and wall times cannot fairly be compared between these two sequential scenarios because other work was running on the PC. For the stale 100-record case SQL and path/discovery accounted for 92.88% of thread cycles, with 2.75% in our own store and 4.19% in residual work. At the December 13 baseline's 29 ms/recovery slope, applying that cycle share would put roughly 27 ms/recovery in Codex SQL/path work. This is an extrapolation from the new profile, with no measured historical phase timings.

The corrected fixture's separate allocator-counting pass recorded 7,410 / 59,314 / 578,287 allocations at 1/10/100 and zero backend calls, with no sends (the harness would fail on a send). Allocations include rows, SQL parameters, UTF conversion and JSON, among other operations. They are an upper bound on clone allocations rather than a count or isolated time for cloning. `car-policy/src/classify/pyjson.rs:12` is a distinct reader from the instrumented car-machine reader and is used via `car-codex/src/values.rs:121` for rollout and failure classification. The first run timed this reader within enclosing spans but did not isolate its elapsed time. `--parse-spans` in the driver enables this additional span for a future run. Serialization is isolated above.

### Ablation: retain the successful DB generation/schema resolution for one tick

| Waiting recoveries | 1 | 10 | 100 |
|---|---:|---:|---:|
| Wall ms | 88.1 [80.8–90.0] | 361.7 [337.7–451.8] | 4,114.2 [2,786.7–6,284.2] |
| CPU ms | 93.8 [78.1–93.8] | 359.4 [328.1–437.5] | 3,593.8 [2,687.5–4,390.6] |
| Codex opens | 9 | 54 | 504 |
| Codex schema checks (table-info queries) | 3 | 3 | 3 |
| Codex data queries | 8 | 62 | 602 |
| Codex setup PRAGMAs | 18 | 108 | 1,008 |
| Safe path resolutions | 15 | 114 | 1,104 |
| Generation discoveries | 2 | 2 | 2 |
| `resolve` ms (inclusive) | 15.0 [13.9–19.0] | 12.1 [10.4–13.5] | 14.4 [6.7–59.5] |
| `observe_projections` ms (inclusive) | 43.0 [42.0–50.6] | 196.9 [178.7–246.0] | 2,344.6 [1,371.5–2,949.0] |
| `latest_failures` ms (inclusive) | 19.7 [18.5–23.9] | 112.1 [107.1–144.4] | 1,152.5 [1,041.0–2,477.7] |
| State store ms (exclusive) | 14.5 [12.9–16.3] | 41.7 [39.0–50.0] | 383.5 [228.1–1,136.9] |

Five samples per size. The extra 500 opens, 601 schema queries, 1,000 setup PRAGMAs and 500 path resolutions disappear at 100. Data queries, logical rollout bytes, file opens, store transactions and backend behaviour were identical. This is a real reduction in work. The observed 100-record wall decrease was 6,712 ms (62%) and CPU decrease was 4,031 ms (53%). At 10 it was 232 ms wall and 234 ms CPU. Because scenarios ran sequentially, the timing difference contains load changes. The 4,870 ms inclusive `resolve` median before and 14 ms after, plus the exact counts, are the stronger evidence. The one-record CPU difference is below the clock's granularity. Warm-up and allocator-count passes were intentionally uncached. The ablation's counters/timings are only the five measured ticks with a fresh per-tick cache.

## Ranked savings for the restructure (100 waiting)

The first cause is measured by the ablation. The next two estimates use the cache variant so they do not count `resolve` work twice. They are optimistic because the resulting batched SQL still needs to return and process 100 rows.

| Rank | Cause and planned step | Saving |
|---|---|---|
| 1 | Re-discover and validate the same DB for every `with_db` (`car-codex/src/source/mod.rs:280,320`, R5) | **Measured** 500 opens and 601 schema queries removed, CPU 7.625 → 3.594 s and wall 10.826 → 4.114 s. Inside the inclusive resolution spans, estimated CPU 3.427 → 0.013 s, wall 4.870 → 0.014 s. |
| 2 | Projection loop's per-thread state/history/state lookups (`car-engine/src/freshness.rs:345`, `car-codex/src/source/turns.rs:383–437`, R6/R5) | **Estimate** 1.64 s wall, 1.52 s CPU after rank 1, assuming a set of batched queries with common per-tick cost and retaining the file checks. The unbatched residual inclusive phase is 2.345 s wall / 2.143 s estimated CPU. |
| 3 | The failure-list owner loop's repeated state lookup and chain eligibility (`car-codex/src/source/failed.rs:37–51`, `source/chain.rs:161–205`, R5/R6) | **Estimate** 0.76 s wall, 0.70 s CPU after rank 1, retaining file checks. The unbatched residual `latest_failures` phase is 1.152 s wall / 1.043 s estimated CPU. |

For ranks 2 and 3, use the cached one-record phase times as the common SQL cost. Add back the extra rollout checks for 99 conversations: 0.871 s inclusive confinement at 100 versus 0.010 s at 1, and 0.176 s session-meta at 100 versus 0.002 s at 1. Charge two of the three confinements and one of the two session-meta checks per record to the projection, and the rest to failure collection. This retains file verification and avoids counting the same nested work twice. The estimate after all three changes is **about 1.72 s wall and 1.37 s CPU** on this run's scale, from 10.83 s / 7.63 s. A theoretical bound that also dropped those mandatory file checks would be about 0.68 s wall. It is not a behaviour-preserving target. The actual batch query and row processing cost, or the equivalent figure on the December 13 machine load, is unmeasured.

The remaining store work is the next opportunity (R3/R6). After the cache ablation, 406 read transactions and 1,218 statements still consume 0.383 s exclusive store time at 100. Only six transactions are fixed per empty tick. A batch read can reduce transaction and prepare counts, but the consent/retry facts and necessary validation still have to be observed. Typed settings, rows and classifier operations (R3/R4) reduce the remaining clone and conversion cost. These are smaller opportunities for this workload than the Codex reader work. R7 addresses idle host costs described below, rather than the repeated `Engine.tick` source reads.

## Expected call counts for the stationary waiting fixture

The ordinary unsplit path through `projection` and `latest_failures` accounts for 5 `with_db` calls per conversation, plus two history-list queries per tick (latest failures and passed-over). After the passed-over cache has warmed, this implies the following counts, calculated from the call graph, before any further source reads or errors. The two state lookups in projection and the two state lookups in owner/eligibility make four state resolutions per conversation. Each history resolution checks two tables and each state resolution checks one. `sql.connect` runs two setup statements per open. In the corrected fixture, each rollout is checked for session-meta in projection's chain and again in failure collection's owner check. Direct inspection of fixtures shows each rollout is 585 bytes, with a 160-byte first line. The stale-path fixture is refused before these file opens.

| call-graph count (estimate, before measurement) | 1 | 10 | 100 |
|---|---:|---:|---:|
| Codex `with_db` / `resolve` calls | 7 | 52 | 502 |
| Codex SQL connections (2 per call) | 14 | 104 | 1,004 |
| Table-info queries | 10 | 64 | 604 |
| Setup PRAGMAs | 28 | 208 | 2,008 |
| Data queries | 8 | 62 | 602 |
| Total Codex statements through these paths | 46 | 334 | 3,214 |
| Session-meta opens, corrected paths | 2 | 20 | 200 |
| Logical first-line bytes, corrected paths | 320 | 3,200 | 32,000 |

The query at `source/chain.rs:173` also does an `OR instr(rollout_path,?)>0` scan for each owner. Its scaling need not remain linear for much larger thread tables. Batch lookup must preserve the split-owner cases, including ambiguous or conflicting ownership. Relevant frozen constraints are `tests/test_source.py:291–296` (exact session-meta identity and outside paths), :743 (outside-sessions file excluded from activity), and `tests/test_engine.py:1002` (consent changes between claim and send release the claim), :1276 (cancel racing send is withdrawn), :1376 (watch and cancel while paused). The above counts are not a prediction of wall time or physical disk reads.

## Idle watcher path (source)

`car-watcher/src/watchloop.rs:696–755` performs schema-version validation, engine-move discovery, settings refresh, compatibility tick, enablement and wake checks, the engine tick, and other-home synchronization. At :840–917 the same loop then runs power/after-work checks, memory guard, heartbeat, self-check, status, failure baseline, surface update, and determines the next poll interval. `heartbeat` (:411–447) writes the heartbeat even when no interruption changed. This real write is outside the baseline's `Engine.tick`. `between_ticks` (:640–692) first asks whether the queue needs a watch, then uses a timed wait (one second while actively watching). The normal polling deadline is separate. `DEFAULT_POLL` (:43) is 30 s, and `MIN_POLL` (:41) is 5 s. At five seconds the upper bound is 17,280 cycles/day before accounting for work time. Settings reload, health/surface assembly and fixed heartbeat work belong to R7, database work to R3/R5, policy conversion to R4 and engine batching to R6. Every active queue still needs its one-second observation and the heartbeat must remain usable by diagnostics and other clients. The short-run idle measurements cannot reproduce the baseline's 24-hour workload with 574 answered events, whose CPU totals were 3,073 s Rust and 2,716 s Python. The separate first-hour idle figures were 7.3 s and 3.4 s.

More specifically, `app.rs:643–652` reads administrator policy and the settings file stamp on every poll, returning before settings JSON parsing when both match. `join/maker.rs:460–492` checks the bound engine file stamp and app/server pairing when an engine is held. `car-store/src/watcher.rs:133–185` performs a heartbeat `BEGIN IMMEDIATE`, upsert and COMMIT at every poll, with an additional update when there is a usage reading. The heartbeat's timestamp changes even on an otherwise idle poll. `app.rs:722–726` calls the failure baseline each time, but `car-control/src/seen.rs:239–255` returns early for a valid existing baseline, after checking the file. The self-check polls layout (`watchloop/selfcheck.rs:49,101–130`), with its expensive recovery-facts check gated at 60 s (`car-engine/src/impossible.rs:25`). `app.rs:833–869` assembles the tray snapshot, adds failure/power state and the popup view every tick. `car-surface/src/tray/model.rs:31–74` asks for pending records, settings and failure marks even when their answers are unchanged. These are candidates for sharing a state snapshot and publishing on changed data, subject to preserving external edits, heartbeat, health verdicts and the host's event timing.

### Measured empty host at 5 s

The first two `host-once` attempts returned exit 2 (`no snapshot within a minute`). The scratch launcher log said it had started, with no watcher log. This was caused by the probe's initial `run --poll 5` argument: the host's `SystemLauncher::run_watcher` (`car-watcher/src/api/system.rs:133–137`) only accepts `run`. The probe now uses `run --supervised-child`, which `launcher.rs:545–553` reduces to `run`, and sets the poll in the scratch state. The existing instrumented `car_core.dll` was loaded directly through its documented six exports, with no GUI. This produced snapshots and steady watcher ticks. The first direct run completed all samples but its process still held a log handle during temporary-directory cleanup (WinError 32). The directory was removed after exit. The driver now puts the cleanup in the parent process.

Five steady watcher body samples after discarding the first two startup/warm-up bodies, median [minimum–maximum], ms:

| Body measurement | Time |
|---|---:|
| Total wall | 109.172 [90.214–156.018] |
| Total process CPU | 46.875 [31.250–78.125] |
| State SQL/store exclusive | 57.584 [45.956–102.488] |
| Of that: connect inclusive | 15.305 [7.383–61.080] |
| Of that: explicit commit statements | 11.312 [10.449–11.453] |
| Heartbeat inclusive | 14.568 [12.998–22.956] |
| `tick_body` inclusive | 5.257 [3.372–16.177] |
| Self-check inclusive | 0.600 [0.513–0.622] |
| File opens | 1.222 [1.004–1.244] |
| Guarded process-list question | 0.013 [0.012–0.014] |
| Remaining work outside the store/path/file/process spans | 43.585 [30.546–48.686] |

Every one of those five bodies opened the product state database **twice**, made 18 read transactions and one write transaction (19 explicit commits), called 11 row and 33 tuple queries and seven other store statements. This counts 89 statements through the helpers plus four connection-cache setup PRAGMAs. There were three application file opens (two `failure-seen.json`, one `codex-layout.json`), two safe-path resolutions, one stand-in `processes_named` call, no Codex SQLite opens and no rollout contents read. The store accounted for 83% [80–87%] of the measured *covered* thread cycles. Some whole-body work was uninstrumented. The heartbeat remains a real write every poll. Its sync count is unknown, and the commit span includes SQLite work beyond fsync. The repeated state opens, reads and full surface assembly are the R3/R7 opportunities. Keep the heartbeat's durable liveness semantics and the visibility of new settings, failures and pending recoveries. `CAR_NO_REAL_PROCESSES` replaces real process enumeration, so this cannot measure the cost of real Windows process or window inventory.

Seven five-second process intervals after the first snapshot totaled 35.866 s wall and 0.3125 s CPU. Interval medians [min–max] were 5,108.7 [5,011.7–5,250.8] ms wall and 46.875 [0–125] ms CPU. The zero CPU intervals reflect the coarse process CPU clock and tick boundaries. The rate is 0.87% of one logical CPU, roughly 753 CPU s/day if sustained, including the Python event pump and the probe. This extrapolates a short guarded run. A 24-hour total remains unmeasured. No `engine.tick` span appeared in this host because no real engine was available. The separately measured empty enabled engine tick consumed 29.265 ms wall / 31.250 ms process CPU median (five ticks), doing four opens of the history database and 18 state SQL statements, even with zero recoveries. The actual live-engine idle day and the difference versus v0.6.26 under the same machine load remain unmeasured. The 24-hour traffic soak and its earlier idle-hour comparison cannot be explained quantitatively by this guarded short run alone.

The repeat with parent-owned cleanup exited 0 and returned `HOST_STOP 0` after an ended event. The same counts held. Combining the five steady body samples above with six steady bodies from the repeat gives wall 109.500 [76.736–208.252] ms, CPU 46.875 [31.250–78.125] ms, store 57.584 [41.855–102.488] ms, heartbeat 15.171 [12.998–23.245] ms and two state connections 9.767 [6.165–61.080] ms. The two runs' 14 five-second intervals total 71.819 s wall and 0.78125 s process CPU, medians 5,113.6 [5,011.7–5,250.8] ms and 46.875 [0–125] ms. Their combined rate extrapolates to 940 CPU s/day (1.09% of one logical CPU). This spread across two short runs illustrates why counts and an actual long idle measurement are preferable to quoting the extrapolation as a daily consumption figure.

## Verification and limits

- Release profile built with `cargo build --release --locked --offline -j 8 ... -p car-harness --bin car-harness`. Five timed samples each at 0, 1, 10, 100, in three modes. Every bench table showed zero backend questions and all completed without a send. The 0/1/10 fixture subsetting was independently checked by SQLite row count and rollout file count. A separate one-tick verification in all three modes parsed the bench JSON and confirmed each 0/1/10/100 record count still matched its waiting count, with zero backend calls (exit 0). The repeated headless host run exited 0. The full frozen-behaviour suite was outside this task.
- SQL statement/connection/transaction counts are application-level. Neither SQLite physical bytes, fsync count, exact sync latency, kernel File I/O nor physical disk cache misses were instrumented. Real process/window enumeration was guarded out. Thread-cycle ratios estimate CPU shares. Process CPU time includes other threads and instrumentation. No per-operation wall-to-CPU gap is classified as a specific kind of wait.
- JSON writer spans are measured. The rollout session-meta remainder bounds its parse/convert/clone work. The classifier reader and exact clone count/time were not isolated, and allocator totals do not distinguish cloning from other allocations. The driver offers an additional parser span for a future build. There is no measured behavioural proof that the ablation is safe in a changing Codex home. Leave the newest-generation, rollout identity, projection staleness and pre-send guards in any redesign.
- Product source bytes were restored after the measurement build. The reproducible development driver and this report are the deliverables. The final idle helper starts a child for ABI execution and removes its scratch directory from the parent after exit. Both the raw log and the earlier leftover scratch directory were removed.
