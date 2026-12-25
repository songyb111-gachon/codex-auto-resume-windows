# R9, first part

Base `52fd16135` on `car-v0629-r9`. The launcher owns the commit. Direct PowerShell on Windows, Cargo offline with two jobs, the absent Codex executable, scratch homes and all the real-world guards. Tests ran serially. No edits to the standard lock, Python stack, emulation baseline, budgets or intended differences.

## 01. Inventory and checks

The original placement code found 272 modules, 644 distinct cross-item module pairs and 53 directed item pairs. The 45 advanced I15 pins and the library counts of 81 / 879 / 64 / 1 (TypeError, Raised, Py<, unsafe) match the plan. Expanding grouped imports found ten additional pairs and lost none. They are capabilities to control, supervise to state sql, hookclaims to state sql/py/spend, control courier to courier outbox/keep/feed and mswap to codex swap/authfile. The same 53 item pairs now have 654 module pairs.

- `src/advanced/tests/test_advanced_rust_placement.py` and `rust_placement.txt` track every module, historical responsibility and sorted cross-item destinations. The source roots are checked against manifests, and duplicate module names fail before insertion. Product adapters and tooling stay with composition. This is a source census, not a type resolver. The compiler and exact Cargo graphs check crate boundaries separately.
- `src/rust/tools/check_groundwork.py` and `tests/test_rust_structure.py` hold exact edges and ranks including composition at 8 and programs at 9. Lower crates get no extra dev, optional or target dependencies. A1 writing permissions now name the package, file and function, including the specific measurement helpers. No new sender. Every library root must forbid unsafe code.
- `src/advanced/rust/tests/roots.rs` enumerates the libraries for the D3 check under win and the MQR check in `car-adv/tests/nu11p_mqr.rs`. D3 includes the original examples and those of any extracted library. `src/rust/crates/car-harness/tests/ratchet.rs` holds the pre-split sum independently of the unchanged per-crate ratchet.

All six independent in-memory mutations raised the expected assertion. Each patch was removed before the next. A clean run followed.

| Mutation | Detector and reason |
| --- | --- |
| New unplaced_module | test_every_module_is_on_one_item listed the missing placement |
| jsonx/mod.rs alongside jsonx.rs | test_each_module_has_its_reviewed_owner reported duplicate owner of jsonx |
| jsonx importing registry as values and credentials in one group | test_every_rust_edge_is_the_python_graphs_or_a_listed_port_edge reported both machine to policy and machine to platform |
| Drop the Registry path from credentials | test_each_port_edge_is_still_one_and_not_the_python_graphs reported a stale platform to policy edge |
| Composition at 10 above the programs | LayerTests.test_the_rule_holds_on_the_rust_tree reported both upward edges |
| Claim an absent machine source root | test_each_module_has_its_reviewed_owner reported the missing root |

Both workspace checks and warnings-denied Clippy passed. Standard formatting passed. Advanced formatting requested a wrap of the MQR file read and passed on rerun. Groundwork counted 20 standard and 3 advanced crates. Structure, panic, deep threads and repeat coverage ran 87 tests. Advanced stack and placement ran 19. All passed.

D3 ran 1 test. The filtered nu11p_mqr no_capability_rests_on_it ran 5 checks. The Rust ratchet's splitting_the_library test ran once and printed the pre-split counts. All passed.

## 02. Empty modules

A tracked Rust and Python search for seam_p7 and testguard found no executable users beyond the declarations. Both files contained only documentation. Removed the empty files and declarations, updated the obsolete product wording and removed their two inventory rows. 270 modules, 654 module pairs, 53 item pairs. Counts unchanged. The actual scratch checks were untouched. advserve passed 22 tests and network_guard passed 1. Both workspace checks, warnings-denied Clippy, formatting, groundwork and the same 87 + 19 tests passed again.

## 03. Machine

`car-adv-machine` has rank 1 and only depends on car-machine. Composition takes that library. The advanced lock adds only the new package and edge. The release override is s. All six files were moved intact by filesystem rename because git mv could not create index.lock in the sandbox. Against HEAD, jsonx.rs, vocabulary.rs and vocabulary_gen.rs are byte-identical. The only changes to kept.rs, pytime.rs and runtime/turn.rs (now turn.rs) are visibility. The generator selects the machine folder for vocabulary_gen.rs and leaves four other destinations in composition. The repeat bridge scan and the 960-line I15 pin follow vocabulary_gen.rs.

Public contracts and why they cross the boundary

- Composition re-exports jsonx, pytime and vocabulary unchanged. Analytics calls days_from_civil. The underlying generated module stays private. Only its original Measurement is exposed under reference for the tag comparison via the existing test-only vocabulary_gen path.
- Runtime and arming need Kept construction, get/set and the two borrowing operations. The owner, lock, poison handling and TLS are private. Gil and outside_the_gil must use the same owner list across runtime and the IO adapters. Composition retains runtime::Gil and the crate-only wait entry.
- Tokens is re-exported from state::seam. Membership asks only for the presence of a borrowed ID. The compiler refused the blanket Word implementation alongside &str after ClosedWord moved (E0119). Moving Word with both unchanged implementations makes coherence local again. state::py re-exports it. The inventory now has 271 modules, 655 cross-item pairs and 53 item pairs.

### Evidence for 03

- `cargo check -j 2 --locked --all-targets` and `cargo fmt --check` passed in the advanced workspace, as did `cargo check -j 2 --locked -p car-adv --lib --features soak-probe`. The new library ran 1 unit test. The separate ratchet test passed with car-adv 81 / 879 / 64 / 1 and car-adv-machine 0 / 0 / 0 / 0. The sum was unchanged at each step. The per-package baseline has no machine entry yet and needs integration's redistribution before its normal check.
- `cargo test -j 2 --locked -p car-adv --lib -- --test-threads=2 --quiet` ran 230 cases, 227 passed, 1 ignored (R8 latency), 2 failed. The PING loopback in product::measuring::tests::a_child_past_the_limit_answers_none_and_one_in_time_its_output returned an answer at line 1848. report::github::tests::what_gh_started_does_not_outlast_its_time_limit got Failed("OSError") instead of Timeout. Both symptoms are recorded in STEP-R8.md. No independent baseline rebuild here.
- advgil_waits 3, advgil_codex_reads 1, advserve 22 and nu11p_mqr no_capability_rests_on_it 5 passed after the split. The adverse child-process cases above are separate from the turn and borrow tests.
- `tests/rustdiff/run.py --no-skips --reference v0.6.26 --reference-python bundled -v -k diffs_advpolicy_words -k diffs_advpolicy_pure -k diffs_portfixa` used freshly built debug examples advprobe and advportfix, the debug harness and stub, and bundled Python 3.14.10. Four of five policy tests passed. StatementDiff.test_statement timed out in advprobe at 900 seconds, leaving intended statement checks unreached. PortFixAGilDiff and PortFixABesideDiff passed. PortFixAFinishDiff and PortFixAGhDiff failed and PortFixAPoolDiff errored copying the fake engine. This was not a clean differential. No expectation changes.

- In a second run of those three portfixa tests, pointing the runner at a private copy of the debug car-fake-codex corrected the missing release-path fixture. Pool passed. Finish still failed at diffs_portfixa.py:209, after the outputs matched, because the reference itself reported exited instead of timed_out. Gh failed at line 193 on the first cmd echo case with OSError versus answered and left GH-LIMIT stale. No guard was relaxed. The two Rust library failures above reproduced separately.
- The r8:: filter passed 19 active tests, including the nested panic and wait, recovery from a poisoned writer, conflicting borrows and waiter release. nanoseconds_per_plug_call ran alone and passed (debug smoke only, no performance comparison). Both workspaces passed locked all-target checks, warnings-denied Clippy and formatting. Groundwork reported 20 standard and 4 advanced packages. The same 87 and 19 Python tests passed. runtime/mod.rs dropped from 793 to 792 lines. Its pin was lowered and the long-file test passed again.

## Scope and handoff

03 was still in proof at the 45-minute cutoff. By then the statement comparison had not returned. Per the assignment, 04 and 05 were not started. Platform credentials, the actual Registry implementation of Membership and the atomic replacement cut remain for the next part. The ordinary per-crate ratchet needs the new zero row from integration. No changed test path was present in the v0.6.26 tree, checked using git ls-tree. No ledger amendment. No whole-workspace cargo test, repeat_days, repeat_engine, rebuild, full differential, release build, proxy campaign or size experiment. The changed generator passed --check. The remaining generator checks and release gates were not repeated locally. The full release-profile comparison, wider CI gates and clean verification of the outstanding cases are left to integration.

### Gains and retained behaviour

- G1. Duplicate modules, stale roots, exact edge changes, grouped imports, rank violations and aggregate growth are detected independently. Both source guards cover the split.
- G2. The library compiles with only car-machine. The two placeholder modules are gone. Runtime, borrow state, generated words and shared traits have single owners.
- L1. The six file comparisons against HEAD and the generator check preserve all generated bytes and implementation bodies. The turn and borrow evidence is above.
- L2. The all-target checks compiled the old public paths, examples and tests. advserve and network_guard exercised scratch and refusal paths. No changes to bridge, storage schema, host, network transport, console launch policy or UI. Statement and process results above prevent a full parity claim.
- L3. Both locked workspace checks and git diff on the standard lock confirmed unchanged standard dependencies. Neither an allowance nor a test was removed to hide a failure.

The car-adv integration targets were divided alphabetically into 26 (a through g) and 24 (h through z), each run with cargo test -j 2 --locked --no-fail-fast and explicit --test selections. The first part passed, including all 28 goaltry_world cases, audit_fixb and the 13 bridge43_starts checks. In the second part the 57 nu11p_mqr checks and both race targets passed. repeat_host failed in host-mixed with CAR_REPEAT_SEED=20261219. SQLite bytes 879704, 884072, 897176 (3276 per call). No baseline or isolated repeat to establish cause. The remaining four targets passed, for 49 of 50 permitted integration targets passing overall. Changed-file privacy_scan, git diff --check and the standard lock comparison passed. The fake engine scratch directory was removed.

## Files against the base, including untracked destinations

- `STEP-R9.md`
- `src/advanced/rust/Cargo.lock`
- `src/advanced/rust/Cargo.toml`
- `src/advanced/rust/crates/car-adv-machine/Cargo.toml`
- `src/advanced/rust/crates/car-adv-machine/src/contracts.rs`
- `src/advanced/rust/crates/car-adv-machine/src/jsonx.rs`
- `src/advanced/rust/crates/car-adv-machine/src/kept.rs`
- `src/advanced/rust/crates/car-adv-machine/src/lib.rs`
- `src/advanced/rust/crates/car-adv-machine/src/pytime.rs`
- `src/advanced/rust/crates/car-adv-machine/src/turn.rs`
- `src/advanced/rust/crates/car-adv-machine/src/vocabulary.rs`
- `src/advanced/rust/crates/car-adv-machine/src/vocabulary_gen.rs`
- `src/advanced/rust/crates/car-adv/Cargo.toml`
- `src/advanced/rust/crates/car-adv/src/jsonx.rs`
- `src/advanced/rust/crates/car-adv/src/kept.rs`
- `src/advanced/rust/crates/car-adv/src/lib.rs`
- `src/advanced/rust/crates/car-adv/src/product/mod.rs`
- `src/advanced/rust/crates/car-adv/src/pytime.rs`
- `src/advanced/rust/crates/car-adv/src/runtime/mod.rs`
- `src/advanced/rust/crates/car-adv/src/runtime/turn.rs`
- `src/advanced/rust/crates/car-adv/src/seam_p7.rs`
- `src/advanced/rust/crates/car-adv/src/state/py.rs`
- `src/advanced/rust/crates/car-adv/src/state/seam/mod.rs`
- `src/advanced/rust/crates/car-adv/src/testguard.rs`
- `src/advanced/rust/crates/car-adv/src/vocabulary.rs`
- `src/advanced/rust/crates/car-adv/src/vocabulary_gen.rs`
- `src/advanced/rust/crates/car-adv/src/win/mod.rs`
- `src/advanced/rust/crates/car-adv/tests/nu11p_mqr.rs`
- `src/advanced/rust/tests/roots.rs`
- `src/advanced/tests/rust_placement.txt`
- `src/advanced/tests/test_advanced_rust_placement.py`
- `src/rust/crates/car-harness/tests/ratchet.rs`
- `src/rust/tools/check_groundwork.py`
- `tests/data/rust_long_files.json`
- `tests/rustdiff/gen_advpolicy.py`
- `tests/test_repeat_coverage.py`
- `tests/test_rust_structure.py`
