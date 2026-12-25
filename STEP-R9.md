# R9, third part

Base `1596e61e7` on `car-v0629-r9`. The launcher owns the commit. Direct PowerShell, two offline Cargo jobs and one shared target folder `src/advanced/rust/target`. Serial test commands under the absent Codex path, scratch homes and real engine, power, launch, process, secret, network, IPC and toast guards. Comparisons use `python -X utf8 tests/rustdiff/run.py --no-skips --reference v0.6.26 --reference-python bundled -v` with freshly built debug examples and the common harness and stub.

## 07. Evidence and live state

- Moved the outcome vocabulary, window and result serialization into try_result. Entry, Tries and GoalTries remain in the engine. The proof module owns the records, attempts, bounds, decisions and inherent methods. The proof_view module projects statements and diagnostics without opening the store. LocalProof, files, synchronization and beta_rows(Runtime) stay with the live owners. The original engine paths re-export the definitions. Arming, seam and the NU7 tests read the pure modules.
- New r9_evidence tests distinguish missing files, invalid JSON, malformed nested last and last_at values, and valid zero-count records. They check exact bytes on reserialization via the old paths. Lowered the arming and goaltry size pins and removed localproof's. Placement changed from 274 modules / 654 cross-item pairs / 51 item pairs to 277 / 649 / 50.
- Both workspaces passed `cargo check -j 2 --locked --all-targets`. The goaltry, localproof, NU7 and NU9 library filters passed 44 tests. goaltry_claim 3, goaltry_world 28, localproof_diagnostics 4, localproof_statement 4 and r9_evidence 2 passed.
- diffs_advcodex_compatdata and diffs_advturns_narrowtry_a passed all 7 tests in 805 s. The 160 homes left equal files. There were 852 adoption and in-force cases, 4920 overlay cases and 3162 validation and summary cases. The comparison counted 9237 EQUAL, 53 INTENDED, 0 DIFFER and 0 STALE.
- Groundwork passed for 21 standard and 6 advanced packages. test_rust_structure 57 and test_advanced_rust_placement 8 passed. The ratchet passed with the same counts as the base.

## 08. Policy

- `git mv` could not create index.lock, so the whole files were renamed in the filesystem for Git to detect. `car-adv-policy` takes rank 4 with direct dependencies on car-adv-machine, car-codex, car-config, car-machine, car-platform, car-policy and car-words. No dev-dependency, profile or unsafe allowance. The only new dependency of car-adv is policy. Both graph checks and the advanced lock agree.
- Composition re-exports arming, assessment, compat_views, measured, policy, proof, proof_view, registry, seam, standards, statement and try_result. The engine needs the goal result constructor, read/write and its Entry parsing helpers. LocalProof needs count, expire and orphans. The existing engine tests exercise the exact engine ordering used for eviction through engines(). The generated modules, Kept, machine aliases, LEAKED set and memo contents stay private to policy. The soak-probe feature only exposes the two lengths needed by memprobe. The runtime still lends its one memo and Faulted adapter. StatePort still has 33 fallible methods.
- The NUR tests now read pure format and revision constants. Moving the O1 tests intact to arming_words_tests.rs kept the original module name and let the arming ceiling fall to 2821. Placement is 278 / 649 / 50. `gen_advpolicy.py --check --ref v0.6.26` passed. The four moved outputs matched HEAD byte for byte against git show. Vocabulary stays in machine. test_rustdiff_soak's registry check and the three CatalogTests in test_advanced_arming_keep_choice_follows passed at their new paths.
- Both locked all-target checks and the separate car-adv library check with soak-probe passed. Policy passed 12 unit tests. The car-adv filters for R8, NU7, goaltry, localproof and the substitution table passed 59 active tests. The ignored latency benchmark was outside the requested run. nub_upkeep 9, r9_evidence 2, r9_platform 2 and advserve 22 passed.
- Five isolated in-memory mutations were caught and reverted. PlacementTests.test_each_module_has_its_reviewed_owner caught a stale root, wrong owner and duplicate owner. b17_findings reported a dev edge to car-adv. a1_findings named an injected writing call in the policy assessment module.
- `car-harness ratchet --write-baseline --base 1596e61e7` then the normal ratchet passed. In TypeError / Raised / Py< / unsafe order, car-adv went from 81 / 864 / 64 / 1 to 81 / 863 / 64 / 1. New policy has 0 / 1 / 0 / 0. Platform remained 0 / 15 / 0 / 0, machine, window and bin zero, host 0 / 0 / 0 / 3. Library sum before and after 81 / 879 / 64 / 1, edition sum 81 / 879 / 64 / 4. No change in standard rows.
- diffs_advpolicy_pure, the vocabulary, policy and registry tests of diffs_advpolicy_words and diffs_advnarrow_b passed all 7 tests in 644 s. 30170 EQUAL, 277 INTENDED, 0 DIFFER and 0 STALE. StatementDiff was deliberately left to GitHub.
- diffs_advpolicy_arming passed all 3 tests in 1298 s. 960 scenarios including 240 over real scratch AdvancedState, with 3531 steps in those 240. 852 EQUAL, 108 INTENDED, 0 DIFFER and 0 STALE. Groundwork passed (21 and 7), structure 57 and placement 8 passed.

## 09. Ledger and fault ownership

- The pre-move r9_ledger tests passed against the two original readers (two test cases in one run). They exercised attached-schema argument order, a missing row, a future hold, the 900-second expiry, the one-day spend cutoff, other capability and thread rows, and the two malformed timestamp error messages. The same tests also checked the object and column forms of freshness at the since boundary, future, used, boolean and exact expiry cases. The engine now re-exports the store's held and spent_on readers, capability and hold duration. Ledger and Send now share state::freshness. The numeric helper remains accessible through control::resets.
- state::faults owns the data and the single pair of class and replacement installers. The runtime retains Faulted and re-exports the original proxy API. Its only forwarding change is the move_to lookup. The replacement accessor releases the lock before returning the callback. The new third r9_ledger test lends the same fault set and has a callback disable its own replacement. A first build caught an over-broad edit to raises, restored from HEAD before rerunning.
- Both locked all-target checks passed. r9_ledger 3, guard_asked_again 1, race_stophook 2, rcnow_revision 2, advserve 22 and the R8 arming and claim filters 8 passed. Placement is 280 / 650 / 49. The control/resets.rs ceiling fell to 860. The ratchet passed with the same counts as 08.
- diffs_advhook_claim, diffs_advstore.LedgerDiff and WatchlogDiff, and diffs_store_ledger passed all 6 tests in 634 s. 350 EQUAL, 0 INTENDED, 0 DIFFER and 0 STALE. That covers 45 hook homes, a held lock, ledger claims both with and without the attached database, 12 claim races, 118 watch log lines and 9 store ledger scenarios.
- Three further diffs_advstore tests passed in 48 s. DamagedDiff, ScopedDiff and ScriptDiff recorded 525 EQUAL and no other outcomes. Two hand-edited files received 55 calls each. Scoped and eleven handles received 136 calls. ScriptDiff compared 279 calls including 81 refusals and 56 cross-reads of each other's files.
- The next eight diffs_advstore tests passed in 72 s (ChoicesDiff, FreshDiff, GeneratedDiff, ImagesDiff, LenientProfilesDiff, ProfilesDiff and PruneDiff). Schema, vocabulary and registry generator checks matched the tag. 1087 EQUAL, 2 INTENDED account masking cases, 0 DIFFER, 0 STALE.
- MigrationDiff.test_historic_statements passed in 321 s. All 288 comparisons matched for 16 historic or malformed files opened by a read first and a write first. Only test_older_releases in diffs_advstore remains for CI.

## Final checks

Both workspaces passed `cargo clippy -j 2 --locked --all-targets -- -D warnings`. The standard fmt check passed. The advanced fmt check requested wrapping the re-export list in car-adv/src/lib.rs and passed after that correction. Groundwork passed with 21 standard and 7 advanced packages. test_rust_structure, test_rust_panic_boundaries, test_rust_deep_threads and test_repeat_coverage passed 86 tests, including the 273 covered repeat sites. test_advanced_rust_placement and test_advanced_stack passed 20 tests. The multi-root D3 test passed once and nu11p_mqr no_capability_rests_on_it passed 5 checks.

Across the seven comparison commands, 35 tests passed with 42509 EQUAL and 440 INTENDED cases, 0 DIFFER and 0 STALE. The changed-file privacy scan and git diff --check passed. The standard lock has no diff. None of the 71 paths was a frozen test at v0.6.26. All existing changed files decoded as UTF-8 without BOM.

## Gains and retained behaviour

- G1. Policy now builds independently of the engine, automatic-check implementation and store. Live evidence owners can use one shared record model and the same pure decisions as statements and diagnostics.
- G2. The store now owns the fault settings and request freshness it consumes. The hook and ledger use the same SQL readers.
- L1. Locked all-target builds and the focused Rust tests above exercise the old entry points. The new file tests held exact record bytes. The four tables were unchanged in git show and the generator check.
- L2. The focused comparisons above checked reference answers, persisted state and existing intended differences. No changes to platform selection, protocol, language resources, launchers or exit handling were requested or made. No claim of full end-to-end coverage.
- L3. No test was relaxed. No new size ceiling. The five negative checks were restored before the clean placement and structure checks.

## Handoff

Units 10 and 11 remain unstarted. The time left after 09 could not cover the courier and account comparisons and final checks. No car-adv-store package yet. No work on 22–28 or the retired size experiment. No edits to the window crates or the standard lock. GitHub still owes the full differential (including StatementDiff, test_the_record and diffs_advstore.MigrationDiff.test_older_releases), the whole car-adv test set, check_rebuild and the edition audit. No direct commit, release or external write.

## Paths relative to the worktree

Before the launcher commit, git diff --name-only HEAD plus git ls-files --others --exclude-standard includes both ends of each rename.

- `STEP-R9.md`
- `src/advanced/rust/Cargo.lock`
- `src/advanced/rust/crates/car-adv-policy/Cargo.toml`
- `src/advanced/rust/crates/car-adv-policy/src/arming.rs`
- `src/advanced/rust/crates/car-adv-policy/src/arming_localproof.rs`
- `src/advanced/rust/crates/car-adv-policy/src/arming_nu9_tests.rs`
- `src/advanced/rust/crates/car-adv-policy/src/arming_nur_tests.rs`
- `src/advanced/rust/crates/car-adv-policy/src/arming_words_tests.rs`
- `src/advanced/rust/crates/car-adv-policy/src/assessment.rs`
- `src/advanced/rust/crates/car-adv-policy/src/compat_views.rs`
- `src/advanced/rust/crates/car-adv-policy/src/lib.rs`
- `src/advanced/rust/crates/car-adv-policy/src/measured.rs`
- `src/advanced/rust/crates/car-adv-policy/src/measured_gen.rs`
- `src/advanced/rust/crates/car-adv-policy/src/policy.rs`
- `src/advanced/rust/crates/car-adv-policy/src/proof.rs`
- `src/advanced/rust/crates/car-adv-policy/src/proof_view.rs`
- `src/advanced/rust/crates/car-adv-policy/src/registry.rs`
- `src/advanced/rust/crates/car-adv-policy/src/registry_beta_tests.rs`
- `src/advanced/rust/crates/car-adv-policy/src/registry_gen.rs`
- `src/advanced/rust/crates/car-adv-policy/src/seam.rs`
- `src/advanced/rust/crates/car-adv-policy/src/standards.rs`
- `src/advanced/rust/crates/car-adv-policy/src/standards_gen.rs`
- `src/advanced/rust/crates/car-adv-policy/src/statement.rs`
- `src/advanced/rust/crates/car-adv-policy/src/statement_gen.rs`
- `src/advanced/rust/crates/car-adv-policy/src/try_result.rs`
- `src/advanced/rust/crates/car-adv/Cargo.toml`
- `src/advanced/rust/crates/car-adv/src/arming.rs`
- `src/advanced/rust/crates/car-adv/src/arming_localproof.rs`
- `src/advanced/rust/crates/car-adv/src/arming_nu9_tests.rs`
- `src/advanced/rust/crates/car-adv/src/arming_nur_tests.rs`
- `src/advanced/rust/crates/car-adv/src/assessment.rs`
- `src/advanced/rust/crates/car-adv/src/compat_views.rs`
- `src/advanced/rust/crates/car-adv/src/compatdata_nu7_tests.rs`
- `src/advanced/rust/crates/car-adv/src/control/resets.rs`
- `src/advanced/rust/crates/car-adv/src/control/sendnow.rs`
- `src/advanced/rust/crates/car-adv/src/engine/goaltry.rs`
- `src/advanced/rust/crates/car-adv/src/engine/hookclaims.rs`
- `src/advanced/rust/crates/car-adv/src/engine/localproof.rs`
- `src/advanced/rust/crates/car-adv/src/engine/localproof_diag.rs`
- `src/advanced/rust/crates/car-adv/src/ledger.rs`
- `src/advanced/rust/crates/car-adv/src/lib.rs`
- `src/advanced/rust/crates/car-adv/src/measured.rs`
- `src/advanced/rust/crates/car-adv/src/measured_gen.rs`
- `src/advanced/rust/crates/car-adv/src/memprobe.rs`
- `src/advanced/rust/crates/car-adv/src/policy.rs`
- `src/advanced/rust/crates/car-adv/src/registry.rs`
- `src/advanced/rust/crates/car-adv/src/registry_beta_tests.rs`
- `src/advanced/rust/crates/car-adv/src/registry_gen.rs`
- `src/advanced/rust/crates/car-adv/src/runtime/faults.rs`
- `src/advanced/rust/crates/car-adv/src/seam.rs`
- `src/advanced/rust/crates/car-adv/src/standards.rs`
- `src/advanced/rust/crates/car-adv/src/standards_gen.rs`
- `src/advanced/rust/crates/car-adv/src/state/faults.rs`
- `src/advanced/rust/crates/car-adv/src/state/freshness.rs`
- `src/advanced/rust/crates/car-adv/src/state/mod.rs`
- `src/advanced/rust/crates/car-adv/src/state/seam/hooks.rs`
- `src/advanced/rust/crates/car-adv/src/state/small.rs`
- `src/advanced/rust/crates/car-adv/src/statement.rs`
- `src/advanced/rust/crates/car-adv/src/statement_gen.rs`
- `src/advanced/rust/crates/car-adv/src/watchlog.rs`
- `src/advanced/rust/crates/car-adv/tests/r9_evidence.rs`
- `src/advanced/rust/crates/car-adv/tests/r9_ledger.rs`
- `src/advanced/tests/rust_placement.txt`
- `src/advanced/tests/test_advanced_arming_keep_choice_follows.py`
- `src/advanced/tests/test_advanced_rust_placement.py`
- `src/rust/crates/car-harness/tests/data/emulation_baseline.json`
- `src/rust/tools/check_groundwork.py`
- `tests/data/rust_long_files.json`
- `tests/rustdiff/gen_advpolicy.py`
- `tests/test_rust_structure.py`
- `tests/test_rustdiff_soak.py`
