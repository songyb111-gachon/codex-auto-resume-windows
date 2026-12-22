# T0 corrected watch-tick baseline and observation contract

Product base of this measurement is the v0.6.28 candidate `9018a1481`, merged at worktree HEAD `9529dbe43`. T0 changes the dev-only benchmark and adds an observation corpus. Paths in this document use the pre-move layout.

## Fixture and timing contract

Both benchmarks now rebase the stored absolute rollout paths after their final private fixture copy. They require one waiting record and one eligible Codex conversation per named fixture ID, a confined readable rollout whose session meta identifies the conversation, and a matching waiting count following warm-up and timed work. Any backend question or send invalidates the stationary benchmark. The labelled `tick-stale-path-control` deliberately retains the absolute paths of the source copy and checks that each conversation is refused. Comparing corrected and stale rows as if they were the same workload would repeat the original error.

The uninstrumented timing uses a process CPU clock as well as wall time. The samples of CPU nanoseconds are preserved beside the wall rows and PC load before and after each run. The Rust allocator pass is separate from the timed ticks. The reference uses the bundled v0.6.26 Python and provides no allocation counter. `baseline_all.py --only tick` runs the two engines in alternating round order without launching any host or GUI. All paths and environment variables belong to scratch homes and the required real-world guards are set.

The instrumented run uses an independent `rust/target/tick-probe-count` build. Its ordinary configuration only adds spans and counters. The experimental resolver cache is selected separately and builds into `rust/target/tick-probe-cache`. Temporary source edits have unique anchors, restore after a build or a failure, and the timing of the instrumented binary happens after restoration. Counts from that run describe application-level SQL opens, discoveries and statements. A probe's extra work changes its timing, so the uninstrumented wall and CPU numbers are the baseline.

## Changing-world observation corpus

`t0-changing-world.json` records the current Rust product engine with its real Codex source and the v0.6.26 engine with its released source on equivalent two-record fixtures. An in-process wrapper observes the real scalar projection answers. A synchronous mutation occurs after the first source projection has returned its answer to the wrapper, before that answer is returned to the engine and before the second projection is read. The engine then proceeds through the normal watch, consent, failure collection and dispatch code of the same tick with the same source and store. For the `-after-failures` cases, both projections and the outer pause check run first. The mutation happens after the actual `latest_failures` answer has been read and before the engine processes those candidates or reads its due records. This also places the usage request after the engine's initial `usage_checks_asked` read and before its individual gate checks. No mock reader supplies the answer. The backend is the controlled stand-in and cannot send anything to Codex.

The Rust engine uses sorted distinct conversation IDs (`rust/crates/car-engine/src/freshness.rs:345–356`). The v0.6.26 `observe_projections` uses a Python set and can observe either conversation first. Each released-order outcome is explicitly recorded, and the test selects the appropriate exact outcome for the observed order. The mutation targets the second fixture conversation by ID in both cases. This preserves the actual effect of observing that target before versus after the change. The test enforces both released order entries and the Rust order, along with the full recorded effects. Neither the reference nor the product's iteration logic is modified.

The trace entries retain the actual projection table/freshness scalars and the failure-list thread, turn and ordinal values in the order in which the engine receives them. Ordered mutation replies and engine log event names are also retained. Final record entries hold thread ID, state, last error, cancel flag, next retry time, retry-now count, usage probe time and attempt count. Journal events are captured after the original fixture setup, in journal order, with their interruption ID, code, state transition, reason and actor. Final enabled state and counts of stand-in backend questions and sends remain part of the oracle.

The corpus is a scalar-behaviour oracle. When R5/R6 introduce an optimized batch path, run the corresponding change between actual batch observation boundaries too. In particular, a connection or an eligibility verdict retained from the first projection must not supply the independent second observation. Existing frozen pre-send guards continue to constrain changes at and after claim time.

### Recorded results

With the first conversation observed first, all 14 Rust results equal the released reference result, including the journal and final record fields. With the other reference order, the scalar answer for the modified conversation may precede the change. For example, the generation/replacement and growth cases then have two fresh initial projections, though the subsequent failure lookup observes the new database. This is an existing order difference.

| Change | Observed result in Rust order |
|---|---|
| New generation or same-name replacement | Second projection stale, subsequent failure list contains only the first conversation. |
| Removed error column | Second projection unknown, failure lookup raises; detection unavailable, no submission. |
| Removed projection table | Table absent, freshness unknown; both failures remain discoverable. |
| Split | Both projections fresh, both failures found, identity_drift journal event. |
| Changed owner | Second projection freshness unknown, only first failure found; not_taken_up logged. |
| Growing rollout | Second projection stale, both failures still found. |
| Pause before second observation | recovery_off logged, no failure scan. |
| Pause after failure read | Existing scan result consumed, enabled false; no submission. |
| Retry request | Retry-now journal followed by waiting-reset transition, no backend question. |
| Cancel at either boundary | User cancellation journal, target remains cancelled despite subsequent detection. |
| Retry plus usage request at either boundary | Retry-now, usage_checked, claim and submission_unknown journal in that order. Two later projection reads, five stand-in backend questions and one stand-in send; no retry of the unknown result. |

The quiet benchmark rejects all backend work. The changing-world retry-plus-usage cases deliberately cross into the controlled dispatch path to preserve that real behaviour; their stand-in send returns an unknown result, and no process or real Codex backend is launched.

## Uninstrumented measurement, 2026-12-22 (local time)

Five fresh copies in five rounds for each world and engine; every tick passed the quiet-fixture guards. The runs started 2026-12-21 22:44:50 UTC (corrected) and 23:33:12 UTC (stale control). The release build uses the workspace release profile, offline and locked, with three jobs. The released reference used bundled Python 3.14.10. This is a 22-logical-CPU shared Windows machine. The corrected run came first and included much heavier load in its first two rounds. The control was run separately, so wall latency differences contain load effects.

Each statistic below is the median of the five per-round values, with the minimum-maximum of those values. Wall p50/p99 follow the existing nearest-rank rule. CPU is the process kernel+user time (median of sample CPU times in each round). The final column records the overall machine CPU use sampled immediately before and after each invocation; 10 and 100 were run together. Values are milliseconds except counts and machine load. One timed sample per round at 1,000 means its per-round p99 equals its p50, and five samples cannot determine a population p99. Python's process CPU clock is coarse on this Windows machine. All individual round rows, raw CPU sample arrays, machine load/memory snapshots, dates and labels are in `t0-timing.json`.

| World | Engine | N | Samples per round | Wall p50 ms (range) | Wall p99 ms (range) | Process CPU ms (range) | Machine CPU % (range) |
|---|---|---:|---|---:|---:|---:|---:|
| corrected | rust | 10 | 29, 30, 30, 30, 30 | 436.2 (321.8-1,013.1) | 792.3 (356.9-1,441.9) | 390.6 (312.5-812.5) | 42.1 (17.3-72.2) |
| corrected | rust | 100 | 3, 4, 6, 10, 8 | 6,143.6 (2,964.8-10,522.0) | 6,548.9 (3,614.7-14,076.0) | 5,703.1 (2,937.5-8,484.4) | 42.1 (17.3-72.2) |
| corrected | rust | 1,000 | 1, 1, 1, 1, 1 | 87,118.9 (61,568.9-144,354.7) | 87,118.9 (61,568.9-144,354.7) | 81,828.1 (60,000.0-118,296.9) | 43.7 (19.0-69.1) |
| corrected | python | 10 | 12, 28, 30, 30, 30 | 694.2 (395.0-2,400.4) | 1,263.7 (500.3-4,093.4) | 671.9 (390.6-1,070.3) | 36.8 (17.0-53.8) |
| corrected | python | 100 | 4, 4, 7, 8, 8 | 4,429.9 (3,644.8-9,113.1) | 5,737.9 (4,268.3-11,247.0) | 4,421.9 (3,656.2-8,367.2) | 36.8 (17.0-53.8) |
| corrected | python | 1,000 | 1, 1, 1, 1, 1 | 65,621.6 (59,528.4-172,330.2) | 65,621.6 (59,528.4-172,330.2) | 64,546.9 (58,687.5-134,000.0) | 36.0 (16.4-59.3) |
| stale | rust | 10 | 30, 30, 30, 30, 30 | 380.5 (275.4-393.5) | 517.6 (339.2-573.7) | 375.0 (265.6-390.6) | 21.5 (13.3-40.9) |
| stale | rust | 100 | 8, 7, 9, 11, 6 | 3,560.2 (2,929.5-6,562.8) | 5,143.5 (3,181.8-7,845.2) | 3,492.2 (2,859.4-6,179.7) | 21.5 (13.3-40.9) |
| stale | rust | 1,000 | 1, 1, 1, 1, 1 | 84,146.3 (70,307.0-93,329.0) | 84,146.3 (70,307.0-93,329.0) | 78,687.5 (66,718.8-87,531.2) | 25.6 (11.2-41.6) |
| stale | python | 10 | 30, 30, 30, 30, 30 | 467.7 (372.6-539.0) | 597.9 (430.7-797.4) | 445.3 (359.4-476.6) | 29.4 (20.2-48.1) |
| stale | python | 100 | 6, 8, 6, 9, 9 | 3,592.5 (3,490.6-5,286.7) | 4,654.3 (3,966.9-7,267.0) | 3,570.3 (3,453.1-5,875.0) | 29.4 (20.2-48.1) |
| stale | python | 1,000 | 1, 1, 1, 1, 1 | 75,640.0 (47,289.6-93,780.6) | 75,640.0 (47,289.6-93,780.6) | 74,078.1 (46,562.5-87,656.2) | 32.5 (21.5-47.9) |

Rust allocation counts and bytes per tick, each identical across the five rounds:

| N | Historical stale allocs / bytes | Current stale allocs / bytes | Corrected allocs / bytes |
|---:|---:|---:|---:|
| 10 | 44,803 / 3,604,189 | 49,623 / 4,671,887 | 56,786 / 5,369,098 |
| 100 | 435,253 / 35,052,804 | 482,013 / 45,492,624 | 553,619 / 52,386,175 |
| 1,000 | 4,339,631 / 351,000,325 | 4,805,791 / 454,376,029 | 5,521,800 / 525,227,197 |

The old v0.6.27-beta.7 report (`v0627-rust/baseline/BASELINE.md`, ten rounds) gave the following medians, in ms:

| N | Old Rust p50 / p99 | Old v0.6.26 p50 / p99 |
|---:|---:|---:|
| 10 | 282.633 / 536.082 | 331.64 / 515.61 |
| 100 | 2,863.796 / 3,605.702 | 3,411.48 / 4,497.50 |
| 1,000 | 48,929.176 / 48,929.176 | 59,703.51 / 59,703.51 |

The current stale control reproduces the ineligible workload explicitly. The Rust allocation increase from current stale to corrected is deterministic (roughly 14.4-14.9% more allocations and 14.9-15.6% more allocated bytes). The corrected medians imply more process CPU than the stale control for the 100/1,000 Rust rows, but the ranges overlap and the machines' load distributions differ. The historical 1.2x headline was a different workload; neither the historic wall latency nor the current corrected wall ratio is a controlled CPU speedup estimate. The allocation and operation counts are useful across load changes.

### Repeat

From the repository root, use the existing fixture folder from the earlier baseline as `FIXTURES`. It must already contain `records-10`, `records-100`, and `records-1000`. The tools copy it privately; use new output folders each time. Select the bundled interpreter with `CODEX_AR_REFERENCE_PYTHON=bundled` and set `PYTHONPATH=src;tests` (PowerShell environment variables). Run the following commands sequentially, with no other tests in this worktree:

```text
cargo build --release --locked --offline -j 3 --manifest-path rust/Cargo.toml -p car-harness --bin car-harness
python -X utf8 tests/rustdiff/baseline_all.py --only tick --out CORRECTED_OUT --fixtures FIXTURES --rounds 5 --tick-samples 30 --tick-warmup 3 --tick-budget 30 --big-records 1000 --big-samples 1 --big-warmup 0
python -X utf8 tests/rustdiff/baseline_all.py --only tick --out STALE_OUT --fixtures FIXTURES --rounds 5 --tick-samples 30 --tick-warmup 3 --tick-budget 30 --big-records 1000 --big-samples 1 --big-warmup 0 --stale-path-control
python -X utf8 tests/rustdiff/tick_time.py FIXTURES --sizes 10,100,1000 --samples 5 --warmup 2 --budget 3600 --parse-spans --log PROBE_LOG
```

`tick_mutations.py` independently breaks and restores five benchmark checks in memory. `test_rust_baseline_tools.TickChangingWorldTests` checks the corpus against the two real engines, and `test_rust_baseline_run` checks the round data and world labels.


## Ordinary counting probe

The separate release build at `rust/target/tick-probe-count` was measured at 00:15:58 UTC on 2026-12-22 under 46.9% machine CPU utilization at the start and 26.7% at the end (memory 54% and 51%). There were five measured ticks per size after two warm-up ticks, all verified corrected worlds. All counts in the table were identical across the five samples.

| N | Codex SQL opens (state / history) | Newest-generation discoveries | Schema queries | Data queries | CAR read transactions / commits | CAR write transactions / opens | Rollout opens / observed bytes |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 | 104 (80 / 24) | 52 | 64 | 62 | 46 / 46 | 0 / 0 | 20 / 3,200 |
| 100 | 1,004 (800 / 204) | 502 | 604 | 602 | 406 / 406 | 0 / 0 | 200 / 32,000 |
| 1,000 | 10,004 (8,000 / 2,004) | 5,002 | 6,004 | 6,002 | 4,006 / 4,006 | 0 / 0 | 2,000 / 320,000 |

Every rollout was opened twice, both for session meta; the observed byte count covers returned lines and scan buffers, not physical disk I/O. The CAR store was connected before the tick. Its `BEGIN`/`COMMIT` are read transactions in this fixture. Native SQLite internal operations and fsync are outside the probe's counters. The Codex connection/open and schema/data query spans are application-level calls. The `resolve` count equalled the discovery count, i.e. 5N+2. The Codex opens are 10N+4, half of them due to repeated resolution/validation before doing the actual read; the details are exposed through `codex.resolve`, `codex.with_db`, `path.newest_generation` and `sql.connect` spans. See `rust/crates/car-codex/src/source/mod.rs` and `rust/crates/car-codex/src/sql.rs`. Read transactions are 4N+6 (R3), Codex discovery/open/schema are the R5 targets, and ordering around scalar projections and usage/consent is the R6 oracle above.

The instrumented wall/CPU medians (ms) were 1,047/891, 5,129/4,844 and 38,478/37,672. Exclusive wall medians at 1,000 were 6,030 for Codex opens, 5,677 for schema queries, 6,794 for data queries, 4,210 for generation discovery, and 42 for CAR read commits. These are instrumented spans on a shared machine, without causal subtraction. The uninstrumented results above remain the timing baseline. The probe did not benchmark the experimental cache for this step. The exact five raw sample span counts and timings, database-open breakdown, rollout open-count histograms, and load snapshots are in `t0-counts.json`. The span array fields are calls, inclusive wall ns, exclusive wall ns, inclusive thread cycles, exclusive thread cycles.

## Verification

- Standard workspace: car-harness release build, `cargo fmt -p car-harness --check` and offline locked clippy all-targets with warnings denied passed. Advanced workspace fmt passed, and cargo metadata lists car-adv, car-adv-host and car-adv-bin only (no harness member).
- `test_rust_structure`, `test_rust_baseline_tools`, `test_rust_baseline_run` ran together: 141 tests passed, no skips, in 248.295 s. Four unrelated shrinking Rust-file pins remain with integration.
- Five independent deliberate breaks each failed its named test and passed after restoration: skip final copy rebase, allow wrong size, allow wrong thread set, accept escaping rollout, and accept mismatched session meta. See `tick_mutations.py`. The probe anchor test also deliberately moves an anchor and verifies exact byte restoration.
- The full owning crate `cargo test --offline --locked -j 2 -p car-harness --no-fail-fast -- --test-threads=1` was started in a scratch environment. 41 tests in the first five nonempty targets were observed passing; it entered `repeat_engine` and did not return a final result after over 75 minutes total. The run was interrupted before timing to preserve exclusive measurements. The repeat-engine/host gate is incomplete and must be checked by integration. Neither the product nor the frozen test assertions were modified to bypass it.
- No GUI, full workspace/differential suites, or real Codex were run. Full gate completion remains integration work.
