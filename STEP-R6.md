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
