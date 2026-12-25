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
