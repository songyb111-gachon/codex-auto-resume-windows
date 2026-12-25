# R8, steps 1 through 4

Base `68095c705`. Paths below are relative to `src/advanced/rust/crates/car-adv` unless qualified.

## 1. Characterisation

The tests in `tests/r8/` compile as a private child of `src/runtime/mod.rs` under `cfg(test)`. This gives the tests the real call, wait and bookkeeping paths without exporting them or adding a shipped module to the placement inventory. Run with `cargo test --locked -p car-adv --lib r8::` in `src/advanced/rust`. The Send probe in `src/capabilities/mod.rs` covers the 50 concrete Code implementations on this base. The make table shares concrete types across ids. All compiled with no new bounds.

- `r8_turn.rs` tests a hook asking its binding, panic recovery inside nested entries and waits, a last owner unwinding on a worker with immediate SQLite file removal, and 4 × 16 concurrent ticks replayed serially in admission order.
- `r8_codes.rs` checks recursion with and without a calling entry, channel-ordered contention with another capability making progress, and reuse after Guarded counts a hook panic once.
- `r8_claim.rs` checks the table below. Both unavailable cases start on the old default sqlite method. The real claim writes one journal and one spend row inside reserve_record with the authorizer active. A scratch state file is created by a write, since meta alone returns defaults without opening one.
- `tests/rustdiff/rediff_r8.py` at the repository root combines the R3, R4 and Adv72a family lists and accepts R3's focused options. Proxy rows are separate tests.

| Entry | Input | Answer | After |
| --- | --- | --- | --- |
| Missing or incompatible connection | own record, phase present and null | Hold | no payment |
| Same | text acted, concurrency carried | Hold | acted consumed |
| Same | text acted and carried | Hold | acted consumed, no texted or pooled |
| Same | text carried again | ProgrammingError | no payment |
| Real reserve_record | Defer | reserved | journal 1, spend 1, failures 0 |
| Real reserve_record | Hold | refused | journal 0, spend 0, failures 0 |
| Real reserve_record | raise | refused | journal 0, spend 0, failures 1 |
| Real reserve_record | panic | refused | journal 0, spend 0, failures 1 |

### Arming outcomes before changing the port

`tests/r8/arming_r8_tests.rs` runs every public operation over Faulted and records the methods reached. The first letter is the normal outcome. Each group then injects one method's State, Stale, Refused(InvalidRequest), TypeError and OperationalError in that order. V is a returned value, N a negative card, F a failed read, E another Err, S/G/R returned family members, T/O raised classes with the original message. Dashes mark family errors unavailable on the original aggregated signature. tag_is_valid is a pure boolean. without_hook uses a single-definition registry.

```text
new V
catalogs V
why V
policy V
view V
live_view V
measured V
checked V
verdict V
local_standing V
warnings V
check V
current V arming=VVVTO
read V arming=FFFTO
trip V arming=VVVTO note_kept=VVVTO
kept V arming=VVVTO
sweep V arming=VVVTO clear_reading=VVVTO continuations_pending=VVVTO end_continuations=VVVTO end_prompts=VVVTO end_requested_steers=VVVTO end_rule=VVVTO open_overrides=VVVTO reading_has_credits=VVVTO reset_rules=VVVTO send_again_off=VVVTO spends_since=VVVTO use_override=VVVTO
resender V arming=VVVTO payers=VVVTO resent=VVVTO
moved V arming=VVVTO note_kept=VVVTO spends_since=VVVTO
arm V arming=VVVTO ever_moved=VVVTO move_set=NNNTO
disarm V arming=VVVTO ever_moved=VVVTO move_to=NNNTO
all_off V all_off=NNNTO arming=VVVTO ever_moved=VVVTO
edition_entered V all_off=SGRTO arming=VVVTO ever_moved=VVVTO
set_keep_on V arming=NNNTO set_keep_on=NNNTO
set_global_hourly V set_global_hourly=NNNTO
set_option V options=VVVTO set_option=NNNTO
wordings_view V meta=VVVTO wordings=NNNTO
set_wording V set_wording=NNNTO
add_rule V add_rule=NNNTO
remove_rule V remove_rule=NNNTO
rules_view V failure_samples=NNNTO meta=NNNTO rule_hits=NNNTO rules=NNNTO
samples_view V aggregated=---TO failure_samples=NNNTO
statement V
goal_tries_view V
compat_data_view V
tries_goal V
tried V
listing V arming=VVVTO meta=VVVTO options=VVVTO
without_hook V all_off=SGRTO ever_moved=VVVTO
```

### Latency baseline

`cargo test --locked -p car-adv --lib r8_latency -- --ignored --nocapture` in the advanced workspace. Debug profile, warm runtime, no armed capabilities, 100 warmups and 10,000 calls per thread. Wall time divided by total calls, ns per call. One run under shared load. The claim is the own-record Hold path with no connection. Compare the same inputs in step 10.

| Method | 1 thread | 4 threads |
| --- | ---: | ---: |
| wants | 20238 | 32875 |
| gate | 17510 | 38554 |
| claim_ledger | 2597 | 7121 |

## 2. Scoped connection loan

`src/rust/crates/car-policy/src/plug/ledger.rs` holds Ledger, re-exported from plug. The default lend returns false and never invokes the callback. `src/rust/crates/car-store/src/ledger.rs` lends the live connection once. The test checks object identity, an active transaction and a denied RELEASE, then the inactive case. The guard lifetime ends the actual loan. The raw method remained available in this step.

## 3. The claim on the borrowed connection

`src/runtime/claim.rs` downcasts inside the loan and runs the existing claim path on the first callback only. Zero callbacks and wrong types take the unavailable path. `src/state/sql.rs` keys the proxy by the address of the borrowed object until the scope ends. `examples/advserve/{claim,ops_proxy5j}.rs` and `examples/advportfix/gil.rs` lend the same objects they use. The raw method and from_handle wrapper are gone. The savepoint, authorizer, claim ordering and Plug API version are unchanged.

The original claim table still holds. New cases in `r8_claim.rs` check zero or repeated callbacks with a misleading boolean, texted and pooled entries consumed at submitting, and proxy isolation from another connection and from calls after the scope.

| Step | car-adv Rust unsafe sites | car-adv ratchet lines | car-store ratchet lines | car-policy |
| --- | ---: | ---: | ---: | ---: |
| Base | 11 | 12 | 12 | 0 |
| 1 | 11 | 12 | 12 | 0 |
| 2 | 11 | 12 | 12 | 0 |
| 3 | 9 | 10 | 11 | 0 |
| 4 | 9 | 10 | 11 | 0 |

One car-adv line is a CSP string. In car-store the counts include the unsafe callback declaration. No baseline is edited.

## 4. Errors at the state port

`src/seam.rs` adds Other with the original class and message. `src/state/port.rs` returns it for non-family errors, including raw SQLite errors. Aggregation is fallible. All 33 result-bearing forwards in `src/runtime/faults.rs` re-raise Other before a consumer can default it. A replaced move uses the same rule. A planted failure still wins before forwarding. Aggregation and tag validation still bypass the planted-failure check. `src/arming.rs` handles the aggregation result and names Other in the two exhaustive matches. The probe and proxy conversions are in `examples/advprobe/ops_arming.rs` and `examples/advserve/main.rs`.

The table above stayed byte-for-byte the same when the stand-in switched from panic payloads to Other. Direct tests also cover a real bad sample, the raw SQLite conversion, and a fault planted before a read. No new product panic catcher, dependency, lockfile change or alternative send path. The four car-adv ratchet counts (TypeError, Raised, Py<, unsafe) moved from 81/879/64/12 to 81/878/64/10. The pinned files are now 810 lines for plug/mod.rs, 862 for runtime/mod.rs and 2,903 for arming.rs. The structure test plants one extra line on arming.rs, so its chain keeps the original multiline format.

## Local evidence

PowerShell ran the test programs directly, offline with two Cargo jobs, the missing-engine path and all six real-world guards. Rust tests used the locked workspaces. Differential builds used local release overrides (LTO off, 16 codegen units) and the workspace MSVC flags. The comparison reference was v0.6.26 on bundled Python 3.14.10.

- Step 1 passed the new cases and Send probe, advgil_waits, advgil_codex_reads, audit_fixb, d15_engine and repeat_threads. Latency ran separately. The two child tests below failed before any product change.
- Step 2 passed the default and live loan tests. Focused rediff_r3.py with diffs_store_ledger matched 9 scenarios, 208 equal comparisons, 0 DIFFER, 0 STALE.
- Step 3 passed the claim cases, b2int_one_store, fix72_carry, goaltry_claim, review7_attach and advserve. rediff_r3.py with diffs_advstore.LedgerDiff, diffs_advhook_claim and diffs_advtime_anchor_claim ran five tests. Four equal, one intended (fix72-anchor-after-claim), 0 DIFFER, 0 STALE. All 12 race rounds granted exactly one claim.
- advproxy/ledger.py ran test_advanced_ledger, test_advanced_subagent_told_at_send, test_advanced_once_more, test_advanced_state and test_advanced_hook_claim. All five GREEN, with p5j calls in each. Three purge tests in test_advanced_state first lacked the advanced car-core-stub. Built that example and reran all 63 in the module successfully.
- Step 4 passed the 15 R8 tests and three state port tests. Focused rediff_r8.py with diffs_advpolicy_arming and diffs_advplug ran four tests, 852 equal and 108 intended cases (F7, acctmask), 0 DIFFER, 0 STALE. The real-state scenarios alone covered 3,531 steps in 240 scenarios.
- Final rediff_r3.py with diffs_advstore.ChoicesDiff and diffs_advstore.LedgerDiff after rebuilding advstore passed 4 tests, 354 EQUAL, 0 DIFFER, 0 STALE. gen_advstore.py and gen_advpolicy.py --check --ref v0.6.26 passed. The read-only car-harness ratchet check passed with the existing baseline.
- Repository hygiene checks for Windows and POSIX home names and synthetic UUIDs passed on all 24 edited or new files, including Rust. The files are UTF-8 without BOM and use LF. The report matches the 39 literal outcome rows.
- Five deliberate breaks were caught, and the original bytes restored each time. An empty loan reporting true failed the_default_lends_nothing. Two calls from the store failed a_claim_lends_only_its_live_connection. Processing both callbacks failed a_claim_uses_the_first_callback_even_if_the_ledger_reports_otherwise. Deferring without a connection failed wrong_connection. A shared key for all connections failed the_proxy_uses_the_lent_object_until_its_scope_ends.

- Both workspaces passed cargo fmt --check and the three affected crates passed clippy --locked --all-targets with warnings denied. check_groundwork.py, test_rust_panic_boundaries and advanced test_advanced_rust_placement passed. The final R8 run passed after restoring the multiline chain in samples_view. A transient fifth I15 failure disappeared when the planted line once again exceeded the pin.
- car-adv ran in two groups (integration targets a–g and h–z, excluding repeat_days and repeat_engine) plus the library, advserve and doc tests. Only the two library tests below and repeat_host failed on the first run. repeat_host reached its final assertion at car-harness/tests/repeat/host.rs:578 and passed on a standalone rerun with the same guards. The initial cause remains unknown.

### Other results and open checks

- car-policy passed. car-store passed except r3_review::a_junction_named_in_capitals_is_no_request_though_it_leads_to_the_lower_case_name. Windows denied mklink /J, including alone with TEMP and TMP in this worktree. The unrelated PROM-3 journal test is ignored upstream.
- car-adv --lib failed product::measuring::tests::a_child_past_the_limit_answers_none_and_one_in_time_its_output (the PING child returned an answer) and report::github::tests::what_gh_started_does_not_outlast_its_time_limit (OSError instead of Timeout). Both reproduced alone with guards on. The cause of the PING result is unconfirmed. No SMTP failure.
- test_rust_structure reports car-bin/src/cli.rs at 2,191 lines against a 2,190 pin. Confirmed 2,191 in HEAD. The affected tests are SafetyScansAndSizesTests.test_the_long_files_list_may_only_shrink and .test_the_rule_holds_on_the_rust_tree, plus ShownToFail.test_i15_a_listed_file_that_shrank_passes_and_is_told_to_lower_its_pin and .test_i15_a_new_file_over_700_lines. Integration owns the file and pin.
- The advledger_s72a, s72b, s72d, s72e1, s73b and s74 inventories ran successfully. advledger_s72e2.py --check reports 24 missing files because git ls-tree on advanced/tests returns only the directory. Direct comparison with advanced/tests/ in the same v0.6.26 tag found all 24. No inventory was changed.

## Next part

Continue at step 6. Step 5 is omitted for this version. Keep the raises in Faulted, the reentrant turn and the existing Plug arguments. R9 owns typed records. The tests in tests/r8 use private turn and code APIs. The later ownership changes will also need to preserve the forwarding test over a scripted StatePort when replacing the borrowed Faulted. Re-run the latency test under comparable load in step 10.

The time budget did not allow the full rediff_advstore.py rebuild and all families. The focused runs are listed above. Integration still owns the instrumented tick comparison in a disposable measurement tree. tick_time.py edits files outside this seat and requests three build jobs. Full lanes, all proxy rows, rebuilds and baseline updates remain with integration.

## Second part on `0387d73f4`

The merge includes steps 1–4 as `2ede6b80c`. Step 5 remains out of scope. No changes to the Plug arguments, first read without slots or SDK-wide miss. All paths below are relative to car-adv unless qualified. The same offline guards and two build jobs apply. This part edits the advanced workspace only.

### 6. A turn owns its suspended entries

`src/runtime/turn.rs` now holds the reentrant Gil, re-exported by `src/runtime/mod.rs`. The thread's list owns each active lock through an Arc. A nested entry increments the count without adding a second list item. A wait moves the list out, so an inner wait sees an empty list. Again restores each count in acquisition order on both return and unwind. Leave removes the entry by Arc identity on the last exit. The two pointer dereferences are gone. Shipped Rust unsafe sites fell from 9 to 7.

- All 15 active R8 tests passed, including the nested binding, unwind and serial replay tests. The latency test ran separately before this change.
- `advgil_waits` (3), `advgil_codex_reads` (1) and `PortFixAGilDiff` (1, debug advportfix against the bundled v0.6.26 reference) passed.
- Advanced fmt and all-target car-adv clippy with warnings denied passed. `test_rust_structure` and `test_rust_panic_boundaries` (81 combined), and advanced `test_advanced_rust_placement` (5) passed. The earlier cli.rs failure is gone.

### 7. The runtime owns its sources and lends Arming

- `Runtime` owns the sources and the persistent `Memo`. Each `arming()` call lends the state, edges, registry, catalogs and functions to a short-lived view. The probe lends its own closures. The courier shares the state by Arc and can still read it outside the turn. The two lifetime casts and three courier unsafe sites are gone, leaving 2 unsafe impls for Shared.
- `Faulted<P>` owns an Arc to the real state in the runtime. A Deref bound lets the scripted test lend its StatePort to the same forwarder. All 33 fallible forwards keep their raises. No change to the literal outcome table. `Kept` is placed with the leaf modules and backs both memo collections. The soak probe reads the same owed count from the memo.
- R8 (15), including the last-owner worker unwind, and `d15_courier` (4) passed. `rediff_r8.py --no-build -k diffs_advpolicy_arming` used a fresh debug advprobe. All 3 tests passed with 852 EQUAL, 108 INTENDED (F7 and acctmask), 0 DIFFER and 0 STALE. The real-state group ran 3,531 steps in 240 scenarios.
- Default all-target check, fmt, all-target clippy and the same 81 + 5 Python guards passed. A combined all-target check with soak-probe exposed two global allocators in repeat_host and car_watcher. Checked that feature separately on the library, successfully. No allocator changes.

### 8. The compiler checks the shared runtime

- `Code: Send` and `Arc<Slot>` let the last owner drop a code on any thread. Slot uses a nonblocking mutex acquisition. The two surfaces, probe and proxy borrow through that API. A busy slot with no other caller still reports recursion. This step kept the 1 ms poll.
- `Kept` replaces the runtime's Cell and RefCell fields. It permits nested readers, panics on a conflicting borrow and recovers the value after a panic. Thread-local test seams stay thread-local. A compile-time Send + Sync check for Shared replaces the final two manual impls. Shipped Rust unsafe sites fell from 2 to 0.
- All 18 active R8 tests passed. Three new cases cover nested reads and recovery after a panicking writer, a conflicting writer and a conflicting reader. `repeat_threads`, `narrowtry_parallel`, `race_stophook`, `race_wake`, `d15_engine`, `audit_fixb` (21 combined) and the 22 advserve tests passed. The debug advtrace run of `diffs_advplug` matched the reference.
- Library check with soak-probe, fmt, all-target clippy and the same 81 + 5 guards passed.

### 9. Wait for a release

`Runtime::borrowed` now reads a release generation while it still holds the turn. It waits on a condition variable outside all turns and retries the slot only after reentry. The loop handles an unrelated wakeup and a release between the snapshot and the wait. `Calling::drop` removes its entry, advances the generation and wakes all waiters even on unwind. No 1 ms poll remains. The count of shipped unsafe sites stays at 0.

All 19 active R8 tests passed, including a new test with two waiting callers and a panicking owner. The isolated T-LAT run, `advgil_waits`, `advgil_codex_reads`, `race_stophook`, `race_wake`, fmt, all-target clippy and both sets of Python guards passed.

### 10. Enforce the result

`src/lib.rs` now forbids unsafe Rust in car-adv, including its library tests. Unsafe Rust sites by step are 9 before 6, then 7, 2, 0, 0 and 0. Corresponding ratchet lines are 10, 8, 3, 1, 1 and 1. The last line is the existing CSP string in `src/courier/page.rs`. The final counts for TypeError, Raised, Py< and unsafe are 81, 878, 64 and 1. No I15 or ratchet baseline changed. Final source lengths include 793 lines for runtime/mod.rs, 792 for runtime/ask.rs, 2,903 for arming.rs, 123 for runtime/turn.rs and 40 for kept.rs.

#### T-LAT in ns per call

Three consecutive isolated runs per revision on this PC, before step 6 and after step 10. Same debug command, bundled inputs, warmups, 10,000 calls per thread and missing-connection Hold path as in step 1. Best is the minimum for each row across the three runs. The first column of timings is the earlier single measurement for context.

| Method | Threads | Step 1 | Before 6, three runs | Best | After 10, three runs | Best |
| --- | ---: | ---: | --- | ---: | --- | ---: |
| wants | 1 | 20238 | 22875, 19389, 19644 | 19389 | 9481, 8360, 9981 | 8360 |
| wants | 4 | 32875 | 48663, 42056, 40721 | 40721 | 16371, 17584, 17038 | 16371 |
| gate | 1 | 17510 | 16815, 23699, 22518 | 16815 | 12190, 11381, 14295 | 11381 |
| gate | 4 | 38554 | 42118, 52132, 43711 | 42118 | 18933, 21060, 19803 | 18933 |
| claim_ledger | 1 | 2597 | 3678, 2738, 2391 | 2391 | 1467, 1700, 1840 | 1467 |
| claim_ledger | 4 | 7121 | 10984, 9045, 9194 | 9045 | 3288, 4187, 4311 | 3288 |

All six minima decreased relative to both baselines. Other builds shared the machine, so the measurements cannot isolate how much of the difference came from the code.

#### Final checks on this branch

- Advanced workspace, `cargo test --locked -p car-adv` split into groups. All 50 permitted integration targets passed (26 a–g, 24 h–z), including repeat_host on the first run. The excluded repeat_days and repeat_engine were never run. Advserve passed 22 tests, doc tests had 0. The library passed 226, with 1 ignored latency test run separately and the same 2 child-process failures as part one. The PING check in `product::measuring::tests::a_child_past_the_limit_answers_none_and_one_in_time_its_output` got an answer. `report::github::tests::what_gh_started_does_not_outlast_its_time_limit` returned OSError instead of Timeout under the guards. The brief identifies these as sandbox limitations. No SMTP failure.
- Standard workspace, car-policy passed. The only failure in car-store was `r3_review::a_junction_named_in_capitals_is_no_request_though_it_leads_to_the_lower_case_name` (access denied for mklink /J). The existing bughunt_prom test is ignored. No change to either crate in this part.
- Both workspaces passed fmt. Clippy passed with all targets and warnings denied for car-adv, car-policy and car-store. The library with soak-probe, the three Python guards (81 + 5), `check_groundwork.py` and the read-only car-harness ratchet all passed. Hygiene checks for personal paths and UUIDs passed on the 22 changed or new files. The first part of this file remains intact and its 39 outcome rows still match the test.
- Additional check on this merge only. `tests/rustdiff/advledger_s72e2.py --check` still passes `advanced/tests` to ls-tree without a trailing slash here. It reports 24 missing files. A direct check against `v0.6.26` using `advanced/tests/` found all 24. The integration line owns that path correction.

#### Final differential coverage and handoff

Built the release harness and legacy programs in the standard workspace, the platform probe in debug and the required advanced examples in release. Release overrides were LTO off and 16 codegen units, with two build jobs. Ran `python -X utf8 tests/rustdiff/rediff_r8.py --no-build` with the default full R8 family list, v0.6.26 and bundled Python 3.14.10. It started with about 48 minutes left. Stopped after about 44 minutes for the 110-minute seat limit. No final aggregate verdict or case totals are available.

The run printed 50 success markers and one failure. Mapping the markers to the sorted runner and unittest order gives the following coverage.

- Reached `diffs_advhook_claim`, `diffs_advplug`, `diffs_advpolicy_arming`, `diffs_advpolicy_pure`, `diffs_advpolicy_words`, `diffs_advreport_records`, all 16 `diffs_advstore` tests, `diffs_advtime_anchor_claim`, `diffs_classify*` and `diffs_config_text`. The first two EngineTraceDiff tests also printed success markers.
- The failure at position 17 was confirmed by a separate run of `diffs_advreport_records.ReadDiff.test_the_six_scenarios_and_every_refusal`. The v0.6.26 reference aborted at `_winapi.CreateJunction` with WinError 5 before comparing Rust output. The refusal cases in that test still need a host that permits junctions.
- No completed result for `diffs_engine.EngineTraceDiff.test_generated` or the remaining `diffs_engine_*` modules (including EnginePlugDiff and EngineRecordsDiff), `diffs_leaves*`, `diffs_legacy`, `diffs_policy_hive`, `diffs_settings*`, `diffs_store*`, `diffs_unicode16` or `diffs_watcher*`. The combined driver includes R3 and the advanced store checks. No separate full rediff_r3 or rediff_advstore run in this part. The advledger scripts are standalone inventories outside run.py discovery.

All requested code steps through 10 are complete. Keep the turn, the existing Plug arguments and the raises in Faulted. No new compatibility shim. R9 owns typed records. The two first-read and SDK findings remain for the separate seat. Integration owns any lower pins and the remaining differential checks.
