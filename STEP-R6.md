# R6, part 4. Borrowed records and the store boundary

This finishes steps 9 through 12 on cfc872ccc, including the R8 merge.
The launcher makes one commit. Earlier measurements refer to the separate
part 2 and part 3 reports. I ran focused checks at the boundaries and the
full release comparison on the combined result.

## 9. One record per look

I first added the usage-answer test to r6_tick_order.rs. It passed on the
owned implementation. Keeping the first record on purpose made the next
retry 1790000120 instead of 1790007260. The same test caught this mistake
again with borrowed records.

* car-engine/src/rec.rs owns a Value::Object. The policy borrows its map,
  the plug borrows the value. The due loop calls look and the scenario
  proxy still enters attempt(&Row) with one copy. The tick_time.py span
  follows look. The observer also consumes the store records by move.
* Asked distinguishes no replacement from a read yielding no record.
  After schedule_gate the remaining gates use the returned record when
  present. The key and thread taken at entry keep their original meaning.
  Later admission and pre-send checks still read independently.
* A pooled launch takes the current pre-claim record by move, the one
  formerly cloned into the slot. Settlement reads that context. Slot
  acquisition, worker catches, locks and cleanup are unchanged.

Engine tests (37) and Clippy passed. Focused debug comparisons of the pool,
inputs and scripted/NULL plug paths gave 9 EQUAL, 2 INTENDED, 0 DIFFER,
0 STALE plus the ordered first-look check. Pool scenarios included an
unknown result, worker store unavailable and acceptance. The bounded
repeat_engine run with CAR_REPEAT_ONLY=event-usage-limit passed in 41.32 s
including the planted backend.send fault. Long repeat runs remain with CI.
Step 9 WAL allocations at 10 / 100 / 1000 were 34,530 / 321,892 / 3,202,789,
a decrease of 23 per waiting record from part 3.

## 10. Known states at the store boundary

Register.state, UNSENT, records_of, the Host override and the engine's
decisions use RecordState. The watcher join and scenario proxy write the
same register word. A home is always supplied, including Some("") for
the first home. If the proxy changes the public key, the next listing
uses the changed value. The unknown-word test ran before and after the
change. It lists, looks at and writes back "Future_State-v42 " including
the trailing space.

There are zero comparisons of stored recovery states to string literals
in car-engine. Four checks of waiting_reset (announce, dispatch via RESET,
freshness and relaxed) concern gate reasons. The two failed arms in
outcome match a turn status. The in_flight comparison in plugrecords
uses the separate P2 record protocol. Transition and moved compare to a
dynamic target word, and a wait can write the original unknown word.
Raw words also remain in log and transition outputs, policy inputs and
the generated state groups. Host::records and Engine::records still
allow arbitrary word filters. Resend needs records_where's predicate
and home filter for its union of observing and outcome states.

Engine tests (38), Clippy, watcher join (7), bughunt_flow (28) and
several_homes (3) passed. The focused records and inputs comparison
gave 6 EQUAL, 1 INTENDED, 0 DIFFER and 0 STALE plus the first-look check.

## 11. Copies at the consumer

NULL needs no partition vector. A non-null plug still receives the
whole ordered vector for partition. Owned P2 records are updated in
place and passed on to the in-flight map. The marker, sender, resend
and gate questions borrow the current record. Existing fields keep
their position and new ones append. Notices read their original fields
and explicit details with the same debug-format dedupe key. No new
plug question or setting read was added.

The three twin modules and join passed. The focused debug comparison
gave 5 EQUAL, 1 INTENDED, 0 DIFFER, 0 STALE plus the first-look check.
Scripted paths covered 63 scenarios, 878 steps and 2,054 plug questions.
The record and ledger cases covered 16 scenarios, 112 steps and 211
questions. The NULL comparison saw zero moves with NULL and five with
the listening plug. All three pool paths still matched.

For a separate allocation check I used disposable debug builds of HEAD
and step 11 with the harness Scripted plug answering Null to every
question, over the same WAL fixtures. This exercises a non-null plug,
without the advanced runtime. At N = 10 / 100 / 1000 allocations went
from 34,948 / 326,000 / 3,243,797 to 34,637 / 322,899 / 3,212,796.

## 12. Removed helpers and retained callers

car-engine now forbids unsafe code. py.rs drops the unused number
re-export and Kept::is_empty, uses Default for the two memories, and
re-exports the machine's equality operation directly. Kept is private
to the crate. Its length is only used by soak-probe. Detection still
uses its bounded skip and passed-over memories. The with helper is
needed for augmented borrowed maps, including outcome, route, guard and
schedule arguments. A Host callback still has a borrowed map and may
have to copy it for a plug. The proxy's replacement hooks and cache
setters remain. No baseline changed. The dispatch.rs pin can fall from
764 to 761. detect.rs has 699 lines.

## Five independent negative checks

I restored the source after each failure.

| Deliberate change | Test that failed |
| --- | --- |
| Keep the old reset after a usage answer | r6_tick_order::the_wait_after_a_usage_answer_uses_the_replacement_reset |
| Substitute waiting_retry for an unknown word | r6_tick_order::an_unknown_stored_state_survives_listing_a_look_and_the_write_back |
| Remove and reinsert an existing field | rec::tests::set_replaces_in_place_and_appends_only_new_keys |
| Drop WaitingRetry from UNSENT | r6_tick_order::sending |
| Pass None instead of the current home | r6_tick_order::waiting |

## Tick measurements

I used the part 3 method with scratch fixtures and a debug harness.
Each size got one warmup, one timed sample and a separate allocation
tick. Every fixture retained N waiting records with zero backend calls.
The WAL writers stayed open. tick_time.py supplied the spans. An extra
span in the disposable copy only counted all four statement.query sites
in car-store/src/value.rs, including execute for BEGIN and COMMIT.
Those two operations are already in the statement total.

The first six count columns are the same before and after in both modes.
The comparison is to part 3 for Codex counts and allocations and the
part 2 product-store counts (3N+6 reads and 12N+18 statements). Each
allocation cell shows part 3 / final. The last column is the saving in
each mode.

| N | Opens | Discoveries | Schema | Data | Reads | Statements | WAL allocations | Rollback allocations | Saved |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 2 | 2 | 4 | 2 | 6 | 18 | 895 / 894 | 871 / 870 | 1 |
| 1 | 6 | 7 | 9 | 7 | 9 | 30 | 4,898 / 4,854 | 4,784 / 4,740 | 44 |
| 10 | 14 | 36 | 8 | 6 | 36 | 138 | 34,760 / 34,338 | 33,737 / 33,315 | 422 |
| 100 | 106 | 310 | 12 | 10 | 306 | 1,218 | 324,192 / 319,990 | 314,970 / 310,768 | 4,202 |
| 1000 | 1,034 | 3,066 | 68 | 66 | 3,006 | 12,018 | 3,225,789 / 3,183,787 | 3,134,181 / 3,092,179 | 42,002 |

Historical context for the three larger fixtures follows. The raw
t0-counts.json (9529dbe43, release) and the step 9 allocation targets
in R6-PLAN.md have different allocation figures. Both are shown here
to keep the comparisons distinct. The raw counts file has no N = 0 or
1 rows. The immediate gate is the part 3 table above.

| N | T0 opens / discoveries / schema / data / reads | T0 raw allocations | Plan target | Step 9 WAL | Final WAL |
| ---: | --- | ---: | ---: | ---: | ---: |
| 10 | 104 / 52 / 64 / 62 / 46 | 58,050 | 55,540 | 34,530 | 34,338 |
| 100 | 1,004 / 502 / 604 / 602 / 406 | 565,953 | 553,619 | 321,892 | 319,990 |
| 1000 | 10,004 / 5,002 / 6,004 / 6,002 / 4,006 | 5,644,834 | 5,521,800 | 3,202,789 | 3,183,787 |

At 1000 the single timed samples were 26.41 s WAL and 20.08 s rollback.
The allocation passes counted 289,115,551 and 279,952,319 bytes
respectively. This measures churn. There is no inference about retained
memory, peak working set or elapsed-time improvement.

## Final checks

* Release rediff_r6 against v0.6.26 passed all 25 tests in 1223.942 s,
  0 DIFFER, including EngineTraceDiff, EnginePlugDiff, the panic,
  input, return, channel, plug, record and pool comparisons. The
  separate ordered first-look comparison passed in 25.603 s.
* Locked car-engine (39), car-policy, car-watcher --lib join:: (7)
  and car-harness --lib (19) passed.
* Both Rust workspaces passed fmt --check and locked all-target Clippy
  with warnings denied. The advanced workspace passed locked all-target
  check. The engine also compiled with soak-probe.
* The initial Python run found one outdated signature in the A1
  mutation in tests/test_rust_structure.py. This file was absent from
  v0.6.26. I changed the injection point and the thread lookup to use
  &Rec, leaving the forbidden send and expected finding intact. The
  isolated test then passed. All 130 tests in test_rust_structure,
  test_rust_panic_boundaries, test_repeat_coverage and
  test_rust_baseline_tools passed in 170.400 s with no skips. This
  includes all 14 changing worlds with live WAL writers and all 14
  with rollback journals against the frozen ordered observations.
* check_groundwork and the read-only ratchet passed. The engine counted
  19 TypeError, 0 Raised, 249 Py< and 0 unsafe. The structure test
  also reported two inherited pin reductions available to integration,
  car-adv/src/runtime/mod.rs (863 to 793) and car-policy/src/plug/mod.rs
  (827 to 810). No I15 pin or ratchet file was edited.
* I removed the temporary instrumented tree and fixtures. The 15 neutral
  modules and the long repeats were left for the main session and CI
  as requested. No advanced source files changed.
* The separate test_tag_amendments run first failed when Git could
  not create temporary objects for log --diff-merges=remerge. With
  a disposable object directory in the worktree and the existing
  objects as a read-only alternate, all 26 tests passed. The
  temporary directory was removed. The changed-file privacy scan,
  UTF-8 check and git diff --check passed.
