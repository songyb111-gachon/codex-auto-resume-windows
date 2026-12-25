# R6, engine seams through step 5

Base `68095c705` on `car-v0629-r6`. The launcher will commit the numbered steps together.

## 1. Before changing the engine

Added `car-engine/tests/r6_world/mod.rs`, `r6_tick_order.rs`, `r6_seam_panics.rs` and
`tests/rustdiff/rediff_r6.py`. The recorder shares one log across the store, source,
backend, once-only words, callbacks and clock. It uses an in-memory launch receipt.
The additional usage request for a missing record exercises cleanup on normal return,
error and unwind. The tests below exclude the constructor's one clock read.

`records.first` selects WAITING and WATCHED, `records.watch` WATCHED,
`records.observe` OBSERVING and `records.due` WAITING. The first WAITING scan after
set_kinds is the initial session-kind check. A failed listing on this base returns
after logging and skips the later WAITING scan and attempts, contrary to section 2.6
of the plan. This is pinned to the observed base.

| Tick | Logged entries including clock and callbacks | Clock reads |
| --- | ---: | ---: |
| failed | 23 | 5 |
| retiring | 13 | 4 |
| paused | 15 | 4 |
| empty | 21 | 4 |
| waiting | 28 | 6 |
| sending | 81 | 16 |

```text
failed
clock usage_checks_asked records.first projection clock clock records.watch records.observe prune
settings set_kinds records.due taken taken clock settings corroborates latest_failures
log.detection_unavailable_no_submission clock usage_checks_asked get.other
usage_check_taken

retiring
clock usage_checks_asked records.first projection clock clock records.watch records.observe prune
clock usage_checks_asked get.other usage_check_taken

paused
clock usage_checks_asked records.first projection clock clock records.watch records.observe prune
settings log.recovery_off clock usage_checks_asked get.other usage_check_taken

empty
clock usage_checks_asked records.first clock records.watch records.observe prune settings set_kinds
records.due clock settings corroborates latest_failures passed_over log.failed_turns_seen
records.due clock usage_checks_asked get.other usage_check_taken

waiting
clock usage_checks_asked records.first projection clock clock records.watch records.observe prune
settings set_kinds records.due taken taken clock settings corroborates latest_failures passed_over
log.failed_turns_seen records.due clock settings thread_enabled clock usage_checks_asked get.other
usage_check_taken

sending
clock usage_checks_asked records.first projection clock clock records.watch records.observe prune
settings set_kinds records.due taken taken clock settings corroborates latest_failures passed_over
log.failed_turns_seen records.due clock settings thread_enabled engine_state home_lock
others_in_flight latest detect projection clock app_identity loaded session_holder log.loaded
foreign_queued recent_claims recent_claim_count clock usage thread_tier get settings thread_enabled
latest detect app_identity loaded clock words clock reserve_ledgered get clock settings
thread_enabled latest detect projection clock foreign_queued marker_presence home_lock unchanged
log.queue_submission_started send submission_guard clock launch get clock clock clock update
log.queued log.continuation_submitted notice.starting clock usage_checks_asked get.other
usage_check_taken
```

The first rediff used the release harness, v0.6.26 and bundled Python 3.14.10.
25 tests in 1139.901 s, 17 EQUAL, 8 INTENDED (23 cases), 0 DIFFER, 0 STALE.
Corpus 81/1023 scenarios/steps, walks 60/5153. With a plug, corpus 81/1023,
walks 40/3429, scripted paths 63/878. All 21 engine tests passed.
The four watcher join tests passed.

## 2. Catch one call at a time

`car-engine/src/caught.rs` uses `held` and `held_each!` for the repeated forwards.
The panic table exercises all 83 original methods. These 69 return Exception on
panic, including the hand-written send.

```text
car_scheduler::Store (7)
get update thread_enabled settings correlate release_withdrawn records_where

Store (29)
errand_guard record_gates record_would_send submission_guard recent_claims recent_claim_count
others_in_flight reserve_detailed reserve_ledgered reserve_record record_guard release_claim
claimed_on_thread chain_parent register thread_tier enrol_conversation hold_changed hold_waiting
cancel_waiting open_objection_window raise_notice watcher_status usage_checks_asked
usage_not_checked usage_check_taken usage_answered early_check_asked early_check_taken

car_scheduler::Source (5)
marker_rows queued_rows queue_row later_turns foreign_queued

Source (18)
latest progress latest_failures passed_over passed_over_remembered reset_hint failure_snapshot
turn_markers turn_progress turn_observation marker_presence projection project_key task_facts
stalled_turns activity newer_than_engine taken

Backend (5)
app_identity loaded usage send delete_queue

OnceWords (5)
words unchanged remove restore prune
```

* detect, admissible, needing, corroborates and obtaining worker_send still unwind.
  Invoking the returned worker_send catches at the worker and returns Exception.
* set_kinds absorbs the panic. usage_check_done returns false and retried_at true.
* app_look, app_unmatched_reason, protocol_results, session_holder and engine_version
  return Null. holder returns Some(Err("Exception")).

Engine 21 and join 4 passed. The debug harness compared panics and pool against the
bundled tag, 9 equal in 22.081 s. The structure and panic scan found only the base
CLI size issue described below.

## 3. Defaults and forwarding

`seam.rs` and `lib.rs` expose Session, RecordFacts and Projections. The defaults
read one settings row, look up one request in the usual map, decline a snapshot
without calling the store and project only on demand. In `caught.rs`, record and
records_with preserve Fault, and record_facts catches to Some(Err("Exception")).
The first next makes a batch only for a nonempty input. A short or panicking
iterator closes under a catch and resumes with the current scalar id, even if
closing panics. An ordinary item error is delivered once and iteration continues.

Engine 27 (including r6_defaults and additional panic cases) and join 4 passed.
Debug comparison of inputs, panics, records, continuation fallback and NULL plug
passed in 63.612 s, 14 equal and one intended.

## 4. Real adapters and comparison

* `car-watcher/src/join/store.rs` forwards typed reads, uses one read_facts snapshot
  per valid digest and canonical conversation pair, reads settings_facts, and
  returns Float or Null from the keyed request. Plain scalar reads share the
  existing class mapping. Scratch tests cover known, missing, disabled and malformed
  ids, settings changes, present and absent requests, a directory as an unreadable
  request, a link flagged through the store's Links seam, case mismatch and a rescan.
* `join/codex.rs` maps each LocalSource result. Its scratch test includes a live
  file change after the first reading. `car-harness/src/bench/tick/changing_world.rs`
  reports each item through the same mutation hook as the scalar path.
* The dev harness in `car-harness/src/engine.rs` accepts a read-only projections
  step so rediff_r6 exercises Caught and the watcher directly.
  Ordered readings match the tag's scalar results at 0, 1, 2, 65 and 130 ids,
  including archived, malformed and repeated ids across chunks. This is outside
  the product bridge and MCP protocols.

Engine 27 and join 7 passed. Debug comparison of channel, returned items, panics
and records took 29.651 s, 7 equal and 2 intended. The separate ordered reading
comparison passed in 12.415 s.

## 5. Lag history

`car-engine/src/lags.rs` owns the start, last observation and latest forgotten
observation. The latter starts at negative infinity. `freshness.rs` still asks for
one scalar reading before folding it. `resend.rs` was the other direct reader
of the clearing time on this base. The short circuit before
fresh_throughout and the two probe labels in `lib.rs` are unchanged.

Engine 31 and join 7 passed, including 4 lag tests. Recently active lags can
exceed 512. At exactly 7200 seconds the oldest unrefreshed active lag may be
forgotten. A recovered lag remains in the history until evicted.

## Mutation checks

Each change was made separately, failed the named assertion and was restored
byte for byte before the next. The engine and join tests passed again afterward.

| Deliberate change | Test that failed |
| --- | --- |
| retried_at panic answers false | one_panic_at_each_boundary |
| Fallback always asks for the first id | failed_batches_resume_at_the_current_id_and_never_replay |
| Reverse the default iterator | one_call_per_item_including_duplicates_and_empty_ids |
| Treat true as a missing table | only_false_means_no_table_and_only_true_means_fresh |
| Include 7200 seconds in protection | active_lags_can_exceed_512_until_the_two_hour_boundary |

## Final checks and limits

* `cargo test --locked` passed for car-engine (31), car-policy (53), car-watcher
  `--lib join::` (7) and car-harness `--lib` (19). Standard workspace fmt and
  clippy with all targets and warnings denied passed. The engine check with
  `soak-probe` and the advanced workspace's locked check passed.
* The standard and advanced graphs passed `src/rust/tools/check_groundwork.py`.
  The release harness's read-only ratchet passed. Comparing source with the base,
  lines containing `Py<` went from 302 to 244 in car-engine and 124 to 121 in
  car-watcher. Neither baseline nor either lock file changed.
* Final `python -X utf8 tests/rustdiff/rediff_r6.py` rebuilt the release harness.
  25 tests in 875.275 s, 17 EQUAL, 8 INTENDED, 0 DIFFER, 23 intended cases and
  0 STALE. The separate adapter comparison passed in 12.869 s. Counts match
  step 1. These times measure the test suites. Under the 110-minute
  limit, steps 2?4 had the focused debug comparisons listed above, with the full
  release comparison at steps 1 and 5 only. No walk counts or expectations changed.
* `test_rust_baseline_tools.TickChangingWorldTests` passed all 14 worlds with the
  current scalar tick. `test_retry_now_usage`, `test_retry_now_usage_review` and
  `test_rescan_usage` passed 25 tests on each of Python and the Rust lane.
* All 15 modules of `tests/neutral.py` ran through the two scenario workers.
  The comparison found 456 IDs per side, 0 different. Each passed 455 and failed
  `test_engine.SingleInstanceTests.test_16_duplicate_watcher_process_is_refused`.
  The scratch mutex raised `named_object_squatted` where the test expects
  `mutex_busy`. The failure is before an engine tick. Sandbox identity or
  integrity is a possible cause, unconfirmed. The frozen test was left alone.
* `test_rust_panic_boundaries` and `test_repeat_coverage` passed. The combined
  run with `test_rust_structure` had 81 passes and the four failures below.
  Both the step 2 and step 5 runs found only the same I15 violation.
  `git show` confirms that at `68095c705` the unedited
  `src/rust/crates/car-bin/src/cli.rs` has 2191 lines and its pin is 2190.
  Integration needs to trim that file. All R6 Rust files are below 700 lines.
  * SafetyScansAndSizesTests.test_the_long_files_list_may_only_shrink
  * SafetyScansAndSizesTests.test_the_rule_holds_on_the_rust_tree
  * ShownToFail.test_i15_a_listed_file_that_shrank_passes_and_is_told_to_lower_its_pin
  * ShownToFail.test_i15_a_new_file_over_700_lines
* `test_advanced_rust_placement` passed 5. `test_tag_amendments` initially
  failed when git log --diff-merges=remerge could not create temporary objects.
  All 26 passed with a disposable Git object directory and read-only access to
  the repository objects. `test_no_console_windows` initially reported None
  versus an empty machine name. With the missing PROCESSOR_ARCHITECTURE set to
  AMD64 for the test process (Python reports win-amd64), the rerun with
  `test_core_ledger` passed 42. There were no skipped tests in these results.

* The project privacy scan found no personal names or user paths in the 16 changed
  and added files. UTF-8 without a BOM, LF line endings and git diff --check passed.

## Handoff for step 6

`observe_projections` still calls `projection_now`. The four new methods have
no tick consumer yet. Keep `for_open_kept`, the byte-sorted distinct ids including
the empty id, and the call to `Lags::fold` after each answer. Scope the iterator
to the first look, ending before watch. All later checks must still make scalar
reads. Add a second recording source overriding projections and check the exact
split between first look and later reads. Rerun the panic tests and the 14 worlds
with that consumer in place. The changing-world adapter already calls the
mutation hook between items. The accepted 3N+6 store transactions are a target
for a later step. No per-tick transaction, allocation, latency or memory improvement
is claimed here. The bench at 0, 1, 10, 100 and 1000 belongs with the consumer.
The workspace-wide, release, long-run and CI checks remain with integration.

## Part two starting at c79e57459

The launcher groups steps 7 and 8. Step 6 was tried and withdrawn under the
explicit fallback in this brief. The following results distinguish that candidate
from the code left in the tree.

### 6. First look candidate withdrawn

Kept the scalar path for zero or one conversation. For longer inputs the first
look zipped the sorted unique IDs with the held iterator, folding each answer
before asking for the next. The code that checks a send stayed scalar.
Two new tests failed on the base, then passed on the candidate. In the sending
trace above, a second source and extra first-look rows (null ID, z twice)
replaced only the first `projection clock` by

```text
make item. clock item.fixture-thread clock item.z clock drop
```

The next clock and records.watch followed the drop. The two later
`projection clock` pairs remained after latest/detect, one before reservation
and one before send. There were 18 clock reads instead of 16 for two more IDs.
For IDs a, b, panic, z the consumer tests recorded the following after records.first.

```text
panic on item 2 and drop, or short
make next0 clock next1 drop b clock panic clock z clock
ordinary error on item 2, or panic on drop only
make next0 clock next1 clock next2 clock next3 clock drop
panic making the batch
make a clock b clock panic clock z clock
```

The scalar read of panic itself panicked. All four IDs were still folded.
Engine 33, policy 53 and watcher join 7 passed. The debug harness passed
TickChangingWorldTests for all 14 worlds. ChangingSource called the change hook
when taking item one, before taking item two. The focused rediff_r6 run of
inputs and panics gave 11 EQUAL, 1 INTENDED, 0 DIFFER and 0 STALE in 28.055 s.
The independent ordered readings comparison passed in 13.421 s.

| N | SQLite opens scalar / candidate | Generation discoveries scalar / candidate | Schema queries scalar / candidate |
| ---: | ---: | ---: | ---: |
| 0 | 2 / 2 | 2 / 2 | 4 / 4 |
| 1 | 6 / 6 | 8 / 8 | 9 / 9 |
| 10 | 42 / 14 | 44 / 48 | 45 / 8 |
| 100 | 402 / 106 | 406 / 414 | 406 / 12 |
| 1000 | 4002 / 1034 | 4034 / 4098 | 4020 / 68 |

These are the debug tick counters for the same scratch fixtures. The release
baseline gave the same counts. Discoveries rose by four per chunk of up to
64 IDs. In car-codex/src/source/batch.rs, Rows::get takes stamps on either
side of fetching each of state and history, and Rows::current checks detached
rows. Stamp::read calls newest_generation. Those checks protect against
changes between observations. I left them intact. Comparing only with the
older T0 would conceal a regression against this merged base. I removed
the candidate and its two dependent tests together. The original scalar
tests, panic table, adapter tests and forwarding hook remain. No speedup
from batching is claimed in the final tree.

### 7. Admission and one request at a time

`storeview::admission` takes one store snapshot per valid admission.
A declined snapshot or an error goes through thread_enabled and then get only
with consent. The standalone not_taken_up still asks for consent alone.
The category decision is shared. Registration still reads the record again.
In freshness.rs, asked_usage reads one request by key at the point of use.
A read error still means no request. The initial listing and the conditional
end-of-tick cleanup for outstanding requests have not moved.

Two new tests failed first, then passed. The admission test sees LookupError
from get after a snapshot error, the disabled branch stops at thread_enabled,
and the known branch calls record_facts alone. The second test writes its
own request file between attempts, with the full-map method unavailable.
The second attempt sees 14.5. The real adapter's join test also replaces a
request with a rescan and checks absent, unreadable, linked and case variants.

* Engine 33, policy 53, watcher join 7, all 14 changing worlds, and
  test_retry_now_usage, test_retry_now_usage_review and test_rescan_usage
  (25 on each engine) passed.
* The focused debug rediff_r6 covered both corpora, inputs, records and panics.
  Each corpus matched all 81 scenarios and 1023 steps, including 63 sends.
  The plug corpus had 2430 questions. In 240.220 s the comparison found
  12 EQUAL, 3 INTENDED (13 cases), 0 DIFFER, 0 STALE. The direct ordered
  readings comparison passed in 15.725 s.
* At N = 0, 1, 10, 100, 1000 the intermediate debug tick had 6, 9, 36, 306,
  3006 reads and 18, 30, 138, 1218, 12018 store statement executions.
  Whole-request-map calls were 1 at each size, single-key calls N. Allocations
  before step 8 were 883, 4844, 35096, 338053 and 3369768. The snapshot and
  keyed read together cost 23 more allocations per record than the scalar
  debug base, before the policy and session savings.

These counts concern the stationary waiting fixtures. A real failure may
require scalar retries. A nonempty entry map still needs the final comparison
for cleanup. car-store's existing keyed reader may open a directory to verify
readability or the exact spelling of a present filename. The count of one
is the whole-map call count, not a guarantee of one OS directory open under
all inputs.

### 8. Session and policy

The paused branch, collect, attempt_once, not_served, allowed and for_open_rests
ask session at the original settings boundary. The scheduler's row-based
observing and the session-based observing_of share the policy switch.
The default store still asks settings at those exact positions. All six
scalar call lists and their clock counts from part one stand unchanged.

The R4 Settings type is exported as car_policy::settings::Settings. apply_policy
reads it once and consumes its map before the administrator's clamp, retaining
the raw values for the policy functions. The proxy and harness also directly
assign Engine.policy_values, including in several_homes.rs. To keep that API,
tick moves the map into one Value for tick_once. The policy and map borrowers
read that object. The map goes back before usage cleanup on success, error or
unwind. Outside that scope policy() returns an owned Cow when a Value is needed,
so direct edits cannot leave an old policy in use. The extra quiet-hour sources
are borrowed. The launch guard still checks the time and reads no store settings.

Tests cover map restoration on each exit, an adopted observe-only policy,
a direct change before the next tick, and standalone attempts. An initial
test run exposed recursion in the standalone map accessor. It now returns the
public map directly and the rerun passed.

### Paired tick measurements

The first measurement used the merged release build in a private copy with
the tick_time.py probe. The comparison below used two matching debug builds
of that copy, one saved with the original scalar engine and one after step 8.
They ran consecutively on this PC with the same v0.6.26 bench_reference
fixtures, rebased copies, one warm-up, one measured tick and one separate
allocation tick per size. Every fixture kept N waiting records and issued
zero backend questions and sends. The instrumented copy added spans around
settings and usage methods and at the four statement.query sites of
car-store/src/value.rs. This includes cached record reads and per-ID record
selection that counting just rows and tuples misses. No production counter
or baseline was added.

Each pair is before / after. Opens are Codex SQLite connections. Discoveries
are newest_generation calls. Schema and data are the sql.query probe counts.
Reads are store BEGINs. Statements are store executions including BEGIN and
COMMIT. Settings counts settings or settings_facts. Listings count the
whole-map API. The last column is allocated bytes, not retained memory.

| N | Opens | Discoveries | Schema | Data | Reads | Statements | Settings | Listings | Allocations | Bytes |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 2 / 2 | 2 / 2 | 4 / 4 | 2 / 2 | 6 / 6 | 18 / 18 | 2 / 2 | 1 / 1 | 883 / 871 | 99,639 / 71,647 |
| 1 | 6 / 6 | 8 / 8 | 9 / 9 | 7 / 7 | 10 / 9 | 32 / 30 | 3 / 3 | 2 / 1 | 4,821 / 4,826 | 468,038 / 427,836 |
| 10 | 42 / 42 | 44 / 44 | 45 / 45 | 43 / 43 | 46 / 36 | 158 / 138 | 12 / 12 | 11 / 1 | 34,866 / 35,024 | 3,420,143 / 3,270,101 |
| 100 | 402 / 402 | 406 / 406 | 406 / 406 | 404 / 404 | 406 / 306 | 1,418 / 1,218 | 102 / 102 | 101 / 1 | 335,753 / 337,441 | 33,094,573 / 31,846,581 |
| 1000 | 4,002 / 4,002 | 4,034 / 4,034 | 4,020 / 4,020 | 4,018 / 4,018 | 4,006 / 3,006 | 14,018 / 12,018 | 1,002 / 1,002 | 1,001 / 1 | 3,346,768 / 3,363,756 | 330,383,110 / 318,160,118 |

* The current base already includes R5. For comparison the earlier
  t0-counts.json has opens 104 / 1004 / 10004, discoveries 52 / 502 / 5002,
  schema 64 / 604 / 6004 and reads 46 / 406 / 4006 at 10 / 100 / 1000.
  Its allocation counts are 58,050 / 565,953 / 5,644,834.
* Reads fell from 4N+6 to 3N+6, store executions from 14N+18 to 12N+18.
  Settings stayed N+2. Step 8 saved 6N+12 allocations against step 7.
  Overall allocations **rose by 17N minus 12** against this merged base.
  This misses the no-increase goal at nonzero N. Allocated bytes fell at
  every size, by 12,222,992 at 1000. Recheck after record borrowing in step 9.
* As a timing remark only, the two 1000-record ticks took 19.02 and 16.86 s.
  These are single instrumented samples on a shared build machine.

### Advanced handoff to R8 and R9

I measured a first advanced look in a disposable tick harness with the real
AdvancedPlug. The scratch wiring followed car-adv/tests/armed/plugged.rs and
explicitly told the plug the fixture's Codex home. Only usage_meter and its
dependent usage_analytics were armed. An attempt to arm analytics alone was
refused because it requires the meter. The clock and waiting-reset fixtures
were the bench's, one conversation and one session file per kept record.
No repeat suite ran. No advanced source in the checkout changed.

The existing tick probe counted pyfile opens by basename. In the copy only,
I used its span counter at the analytics link check, metadata read, session
header read and direct payload open, and at the core projection stat.

| Kept | Distinct session files opened | Analytics link stats + metadata stats | Projection stats | Analytics header / payload opens | All pyfile opens | Session opens including direct payload |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 1 | 1 + 1 | 1 | 1 / 1 | 14 | 6 |
| 20 | 20 | 20 + 20 | 20 | 20 / 20 | 109 | 120 |
| 200 | 200 | 200 + 200 | 200 | 115 / 115 | 924 | 1030 |

The path histogram had nine plugin.json reads in each look. At 200, pyfile
opened 115 session files five times and 85 four times. Direct payload opens
are additional. Analytics examined metadata for the entire directory even
though it read content for just 115 files. That number is specific to this
run. Analytics checks its byte budget and a two-second deadline. These counters
cover the named operations, not every OS call or every capability configuration.

### Part two proofs and limits

I introduced these five breaks separately and restored the exact source
bytes after each failure. The final tests used the restored files.

| Deliberate change | Test that failed |
| --- | --- |
| Expose a failed snapshot directly | admission_retries_a_failed_snapshot_in_scalar_order_and_keeps_the_scalar_error |
| Read a disabled conversation's record | admission_retries_a_failed_snapshot_in_scalar_order_and_keeps_the_scalar_error |
| Consult the entire request map on each attempt | a_request_written_between_looks_is_seen_on_the_second |
| Discard the policy on exit | usage_cleanup_also_runs_on_error_and_before_resuming_a_panic |
| Ignore the policy's observe-only switch | adopted_policy_and_direct_edits_are_both_seen_at_the_next_tick |

* Final locked tests passed for car-engine (34), car-policy (53), watcher
  join (7), car-harness lib (19) and several_homes (3). Standard workspace
  fmt, clippy for all targets with warnings denied, the soak-probe engine
  check and the advanced workspace's locked check passed.
* The full release rediff_r6 passed 25 in 999.849 s. There were 17 EQUAL,
  8 INTENDED (23 cases), 0 DIFFER and 0 STALE. The separate ordered
  comparison passed in 13.415 s. Corpus 81/1023, walks 60/5153, plug
  corpus 81/1023, plug walks 40/3429 and scripted plug paths 63/878
  matched the reference. Under the time limit I used the focused debug
  comparisons documented above at 6 and 7, then the full run at 8.
* test_rust_structure, test_rust_panic_boundaries, test_repeat_coverage
  and test_rust_baseline_tools.TickChangingWorldTests passed 86 tests,
  including the 14 worlds on the final release build. The earlier CLI size
  issue is gone on the merged base. detect.rs is 697 lines. dispatch.rs
  is 759 lines at both ends, below its existing pin of 764. The standard
  and advanced dependency check and read-only ratchet passed. The engine
  has 246 lines containing Py<. No baseline, lock file or I15 pin changed.
* test_retry_now_usage, test_retry_now_usage_review and test_rescan_usage
  passed again on both engines after step 8, 25 each.

* The two scenario workers ran all 15 modules in tests/neutral.py. Python
  took 493.509 s and Rust 599.340 s. Both reported 456 IDs, 455 passes,
  one failure and no skips. scripts/test_parts.py --compare found 0 different.
  Both failed test_engine.SingleInstanceTests.test_16_duplicate_watcher_process_is_refused.
  The first assertion at tests/test_engine.py:1581 expected mutex_busy and
  received named_object_squatted before App.run. This also happened in
  part one. The cause is unconfirmed. The frozen scenario was not changed.
* The disposable instrumented workspace, fixtures and comparison files
  were removed. The original part of this report remains byte-for-byte
  intact. The changed files passed the privacy and encoding checks and
  git diff --check.

### Next part

Start from the scalar first look. R5 needs a way to reduce generation
discoveries without losing the safeguards on detached rows before adopting
the step 6 change. The scheduled admission checks and final send checks
continue to read independently. The map move is scoped to tick_once, so
standalone calls, including the proxy, still see their current public map.
Leave the second read after a usage answer in place when borrowing records.
Do not attribute the overall allocation count to policy alone. Keep the
per-stage figures above for the next comparison. Steps 9 through 12 were
outside this assignment.

## Part three. WAL and the first look (A through D)

The base was 8927bc7dd with steps 7 and 8 and a scalar first look. The
launcher makes one commit. No change to the sender, the store or the
advanced tree. Steps 9 through 12 remain separate.

### A. A live WAL alongside the existing rollback fixtures

The tick harness, bench_reference.py, tick_world.py and tick_time.py accept
`--wal`. Only the final scratch copy after rebasing enters WAL mode. Both
drivers hold writers on state_5, thread_history_1 and queue_1, check the
returned mode and both sidecars, and commit the same user_version to start
the log. Fixture setup is outside the counted tick. In-tick changes use
the held connection. Generation and replacement checkpoint before copying.
Replacement drops both writers for the rename and reopens the replacement.
The harness uses its existing locked rusqlite dependency in the bench.

Before changing the reader, TickChangingWorldTests matched all 14 frozen
worlds in each mode, including the released reference's possible orders.
The left sides of the WAL rows below are the new baseline.

### B. What proves a detached row is still current

In the bundled libsqlite3-sys 0.40.0 sqlite3/sqlite3.c, see the following.

* 67150 and 67193-67205 define the index version and WalIndexHdr.
  The layout at 67322 starts nBackfill at byte 96. walChecksumBytes at
  67760 and walIndexWriteHdr at 67846-67858 compute the native checksum
  and publish copy 1, barrier, copy 0.
* walIndexTryHdr at 69544-69595 reads copy 0, barrier, copy 1, rejects a
  mismatch, uninitialized header or bad checksum, and compares the whole
  header with the saved one. walTryBeginRead at 69974 and 70036 goes
  through walIndexReadHdr. See the checks after locking at 70099 and 70216.
  walRestartHdr at 69106 changes salts. The commit path at 71209-71218
  advances iChange and publishes the header.

car-platform/src/files/mapped.rs reads both copies from a temporary
read-only mapping with read, write and delete sharing. The handle used to
inspect the file also identifies what was mapped. No references into
shared memory, handles, views or SQLite locks survive a yield. In
car-codex/src/source/batch.rs the WAL stamp compares the path, three
file identities and all 48 bytes of the validated header. It ignores
checkpoint bookkeeping, main-file mtime and frames beyond mxFrame.
A short log, ambiguous version, missing, linked or unreadable component,
journal, bad header or failed confinement check cannot authorize reuse.
The existing rollback stamp still checks the main header, metadata,
identity and absence of a rollback journal and WAL.

The five initial WAL tests failed on the old reader at the stamp or
prefetch assertions. The new tests prove prefetch actually happened and
compare the next item with a fresh scalar reader. Insert, update, delete,
spilled uncommitted frames, PASSIVE, TRUNCATE, restart with new salts,
VACUUM, replacement, DELETE mode, back to WAL, exclusive mode and last
close passed. Only spill and PASSIVE preserved the previous stamp in
that table. Torn, missing, short, uninitialized and corrupt headers,
unknown version pairs, a journal and hard links are also covered.
The sandbox denied link creation in the extra hard-link test and in
r5_review's existing junction setup. The six WAL tests and the junction
test passed with link creation permitted in a worktree scratch folder.
Mapping, replacement and last close worked under the sandbox itself.

### C. Discovery

A miss opens the already selected generation and still checks the schema
and rediscovers the file after SQL. Two detached hits share one listing only at
the adjacent history and final state checks after eligibility. Each file
gets its own stamp. A miss goes through the ordinary path. The pair uses
the same generation parser and first-on-tie comparison as the individual
listings. The new test compares both choices with separate discoveries
including ties, a non-ASCII digit and a generation beyond machine integers.
tick_time.py counts the paired listing once under path.newest_generation.
Before changing the engine, discoveries at N = 0, 1, 2, 10 were 2, 7, 11,
43 in both modes. The batch, fixr5_reading and r5_commits tests passed
again after combining the listings.

### D. Step 6

Both new consumer tests failed with the scalar loop, then all 17 tests in
r6_tick_order and r6_seam_panics passed. Zero and one ID retain the scalar
path. The first look alone folds multiple sorted distinct IDs one at a
time, dropping the iterator before watch. The second recording source
reproduced the trace in part two with 18 clock reads. Both later scalar
projection calls remain, one before reservation and one before send.
The item-two panic and short batch resume at b, even when dropping the
iterator panics. An ordinary error still takes one clock reading. A
construction panic starts at a. The scalar panic at the ID panic does
not stop z. The full traces above from the withdrawn trial apply again.
All 14 worlds matched the frozen corpus in each journal mode with the
batch consumer active. Eleven change the world between two items taken
from the batch. The three -after-failures controls keep the later hook
after the failure listing, as specified by their recorded traces.

### One tick with waiting records

Each cell gives before / after. Same scratch fixtures and debug tick
instrumentation on this machine, one warmup, one timed tick and a separate
allocation tick. Counts exclude setup. No backend calls or sends.
Opens count Codex SQLite connections. Discoveries count listings including
the paired listing. Schema and data use the existing tick_time query split.

| Mode | N | Opens | Discoveries | Schema | Data | Allocations |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| WAL | 0 | 2 / 2 | 2 / 2 | 4 / 4 | 2 / 2 | 895 / 895 |
| WAL | 1 | 6 / 6 | 7 / 7 | 9 / 9 | 7 / 7 | 4,627 / 4,898 |
| WAL | 10 | 42 / 14 | 52 / 36 | 54 / 8 | 52 / 6 | 38,103 / 34,760 |
| WAL | 100 | 402 / 106 | 502 / 310 | 504 / 12 | 502 / 10 | 372,762 / 324,192 |
| WAL | 1,000 | 4,002 / 1,034 | 5,002 / 3,066 | 5,004 / 68 | 5,002 / 66 | 3,719,149 / 3,225,789 |
| Rollback | 0 | 2 / 2 | 2 / 2 | 4 / 4 | 2 / 2 | 871 / 871 |
| Rollback | 1 | 6 / 6 | 8 / 7 | 9 / 9 | 7 / 7 | 4,826 / 4,784 |
| Rollback | 10 | 42 / 14 | 44 / 36 | 45 / 8 | 43 / 6 | 35,024 / 33,737 |
| Rollback | 100 | 402 / 106 | 406 / 310 | 406 / 12 | 404 / 10 | 337,441 / 314,970 |
| Rollback | 1,000 | 4,002 / 1,034 | 4,034 / 3,066 | 4,020 / 68 | 4,018 / 66 | 3,363,756 / 3,134,181 |

The three gated counts never rose. WAL at one record used 271 more
allocations, already present at C before adopting the engine batch. Store
reads remained 3N+6. At N = 2 the new tick had six opens, 12 discoveries,
eight schema and six data queries in each mode. As an indication only,
the 1,000-record ticks took about 47.3 / 29.7 s for WAL and 34.8 / 19.6 s
for rollback. Other builds were active. No timing threshold was used.

### Checks on this part

* The locked car-codex test targets ran in stages. After the junction
  setup refusal, the remaining targets ran separately. batch (6),
  fixr5_reading (6), fixr5_helper, r5_commits (5) and the r5_review
  tests passed including the isolated junction rerun. The concurrent
  tests covered all six journal modes.
* Locked tests passed for car-engine (36), car-policy (53), car-watcher
  join (7), car-harness lib (19) and several_homes (3). Standard fmt,
  clippy for all targets with warnings denied, the engine soak-probe
  build check and the locked advanced workspace check passed.
* Release rediff_r6 against v0.6.26 passed 25 in 1349.436 s. The result
  was 17 EQUAL, 8 INTENDED (23 cases), 0 DIFFER, 0 STALE. Its ordered
  comparison passed in 18.635 s. This includes the panic comparisons.
* test_rust_structure, test_rust_panic_boundaries, test_repeat_coverage
  and test_rust_baseline_tools.{TickChangingWorldTests,TickProbeAnchorTests}
  passed 88 tests in 183.589 s including both release world variants.
  Groundwork and read-only ratchet passed. batch.rs is 590 lines,
  car-platform has 526 unsafe lines and the engine has 246 Py< lines.
  No I15 or ratchet baseline moved. The pre-existing suggestion to
  lower the unrelated dispatch.rs pin from 764 to 759 remains.
* The standalone Python WAL tick at N = 1 also completed with no backend
  calls. On the final source the seven wal_tests including generation
  pairing and all four r5_review tests passed with link creation permitted.
  An ordinary sandbox rerun of r5_review again failed only at mklink /J.
* The Rust worker ran all 15 tests/neutral.py modules in 726.702 s.
  Of 456 tests, 455 passed and none skipped. The one failure was
  test_engine.SingleInstanceTests.test_16_duplicate_watcher_process_is_refused.
  At test_engine.py:1581 the sandbox returned named_object_squatted in
  place of mutex_busy before App.run. Isolated Python and Rust runs both
  reproduced it. With the same scratch paths outside the low-integrity
  sandbox both passed. The exact mechanism was not investigated. Time
  allowed only the isolated Python repeat, not a second full Python worker.
* I made five separate changes to freshness.rs and restored the exact
  bytes after each. only_the_first_look_uses_the_batch_and_it_ends_before_watch
  caught reversing the IDs, omitting the empty ID, collecting the answers
  eagerly, and using a batch in projection_now for later decisions.
  the_first_look_folds_every_item_even_when_the_batch_breaks caught
  ignoring an error instead of folding it. All 36 engine tests and fmt
  passed again after restoration.
* car-platform files_replace passed. The long-name test in bughunt_plat
  passed file identity, then failed the sandbox ACL assertion read && set.
  The isolated rerun with scratch ACL access passed the identity, settings
  replacement and combined long-name tests (three tests).
* The changed-file privacy scan, UTF-8 check and git diff --check passed.
  The disposable instrumented workspace, fixtures and worker report
  were removed. The earlier parts of STEP-R6.md remain intact.

For the next part use the WAL column as the live-writer baseline. Retain
the separate scalar reads at admission and immediately before submission.
Do not extend the lifetime of a database handle or view across an item.
