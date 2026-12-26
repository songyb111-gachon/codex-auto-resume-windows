# R9 fourth part

Base `816450d54`. The launcher owns the commit. All commands use the same offline target directory `src/advanced/rust/target`, two Cargo jobs, PowerShell and the absent Codex executable with real engine, power, launch, processes, secrets, network, IPC and toast disabled.

## 10. Live profiles and courier handles

The live host, single seal installer and profile constructor move into codex/live_profiles. Store accounts keep validation, masking, atomic writes and cleanup. The six live callers use the new module. The courier extension on Scoped borrows the same state, capability and on function. Each feed call still reads the state. Next are the workspace checks and focused proof.

Both `cargo check -j 2 --locked --all-targets` runs passed, standard in 6m17s and advanced in 2m54s. Placement has 282 files, 657 cross-item paths and 48 item pairs. The new r9_scoped test checks pointer identity, a changing on function, uncached feed reads and final owner drop. Focused proof follows.

The 13 focused Rust tests passed (r9_scoped 1, b2int_one_store 2, switch_ends 2, acctmask_card 5, r9_platform 2, engine::push 1). They include failed switch rollback and the shared replacement refusal. Groundwork passed for 21 standard and 7 advanced packages. Structure 57, placement 8 and ratchet passed unchanged. Fresh debug examples advcourier and advaccount built. Comparisons use `python -X utf8 tests/rustdiff/run.py --no-skips --reference v0.6.26 --reference-python bundled -v` with the focused selectors below.

10 passed. diffs_advcourier_state, diffs_advaccount_swap and diffs_advaccount_files.AuthFileActsDiff.test_read_and_replace ran 12 tests in 769 s, 1472 EQUAL, 3 INTENDED (ADVS-14 twice and F17-status-not-a-number once), 0 DIFFER, 0 STALE. Includes 22 recoveries, 9 unwind cases and 38 raising reads. The junction-dependent tests were outside the selection. Next is the store extraction.

## 11. Store

The state tree, profiles, ledger, images and watchlog now live in car-adv-store. A composition facade joins the store's account functions to the live Codex host at the old paths. AdvancedState uses machine's shared turn. Next are locked builds, generator and store checks.

The first compile exposed the separate profiles/bytes.rs child. Moving it with profiles resolved that failure. All 39 files were moved by filesystem rename because the index is read-only. The schema matches git show at the base. Six I15 pins and the SQL spelling check follow their owners. New rank 5 dependencies are car-adv-machine, car-adv-platform, car-adv-policy, car-config, car-machine, car-platform, car-policy, car-store and existing bundled rusqlite. No reverse edge or new external dependency. Placement now counts 282 / 655 / 46.
Both locked all-target checks and car-adv's separate soak-probe check passed. The courier needs AdvancedState::read and writing for borrowed connection callbacks. The runtime needs discard_old_attempt, host_waiting and host_end. Codex turns needs busy_within to retain the identical wait schedule. Only soak-probe exposes probe_cache. Connection ownership, transactions, schema helpers and agent_host module stay private.

The schema generator --check --ref v0.6.26 passed. Store unit tests 7, the R8 arming, claim and turn filters plus usage restart 14, goaltry_world 28, r9_ledger 3 and r9_scoped 1 passed. Both first-reader orders, rollback, the first loan, panic close and fault callbacks are covered. Ratchet --write-baseline --base 816450d54 moved 14 TypeError and 2 Raised from car-adv (81/863/64/1 to 67/861/64/1) to car-adv-store (14/2/0/0). Platform 0/15/0/0, policy 0/1/0/0, host 0/0/0/3, machine, window and bin zero. Libraries 81/879/64/1, edition 81/879/64/4, unchanged. Next are mutations, guards and comparisons.

All five in-memory mutations failed for the intended reasons. PlacementTests.test_each_module_has_its_reviewed_owner rejected omitted store root, ledger claimed as composition, and a duplicate physical owner. b17_findings caught a dev edge back to car-adv, a1_findings a turn/start literal in ledger. Changes discarded, original owner check passed. test_pyword_scan passed 13. Groundwork caught the missing declaration for the store's direct rusqlite dependency. The manifest check now requires that exact additional external name while the internal graph remains exact.

The corrected groundwork passed for 21 standard and 8 advanced crates. Structure 57, placement 8 and normal ratchet passed. Next are focused advstore, advusage and store_ledger comparisons.

11 passed. diffs_advstore (all except generator and migrations), diffs_advusage_codes.MeterDiff (kept backend, reading warnings and samples, skipped looks) and diffs_store_ledger passed 17 tests in 353 s. 2053 EQUAL, 2 INTENDED for saved account masks, 0 DIFFER, 0 STALE. The 12 claim races granted exactly one record each. 136 scoped calls, 279 script calls including 81 refusals, and 56 cross-reads agreed. The standard ledger comparison used the existing debug harness.

## 12. Codex dependencies

Home selection and its one proxy override, the OS constructor and the 256-entry host cache move to codex/home. The shared error lives in machine. Project root discovery and version live in codex/discovery. Product keeps package policy and the process runner adapter. Sessions release the original machine turn directly. Next are the workspace checks, focused tests and comparisons.

Both locked all-target checks passed. Raised keeps the original fields, track_caller and constructors with Self return types. The same cache and proxy override are shared through the old paths. The remaining CODEX to ENGINE source edge is solely the compatibility re-export of ProcessRunner, to become a composition facade at extraction.

The session, source tree and unreadable-host filters passed 7 tests. bridge43_starts passed 13 checks including nine starts over five reads for both cards and usage. advserve passed 22. Groundwork, structure 57, placement 8 (286 / 659 / 45) and ratchet passed. car-adv now 67/855/64/1, machine 0/5/0/0. Using Self in the moved constructors reduced aggregate Raised by one. All else stayed fixed, libraries 81/878/64/1 and edition 81/878/64/4. Fresh advcodex, advfake, advaccount and advtime built.

12 passed. diffs_advcodex_session, diffs_advaccount_files.AuthFileActsDiff.test_read_and_replace and diffs_advtime_supervise ran 4 tests in 296 s. 308 EQUAL, 1 INTENDED (F6-advanced-reader-ended), 0 DIFFER and 0 STALE.

## 13. Codex

Codex, autocheck, compatdata and its NU7 tests move into car-adv-codex, with the old account runner path composed at the car-adv root. Session::for_recovery is needed by product worlds, probe_kept only by the soak build. Turns::with_chains lends the watcher's shared memory without exposing a mutable field. Next are the compiler, scan and comparison checks.

The compiler found an orphan implementation of swap::BackendFor for account::Live. Both belong to Codex, so its implementation moved intact from product/surfaces to account. Both locked all-target checks and the separate soak-probe check passed after that move. Rank 6 depends on machine, platform, policy and store from the split plus car-codex, car-config, car-control, car-machine, car-platform, car-policy, car-store, car-surface and bundled rusqlite. Placement 286 / 658 / 44. The former runner re-export no longer points up. Six I15 pins, the autocheck thread and the precise writing sites follow Codex. The NU7 tests use policy's proof only. The rediff_nub, rediff_gf3 and rediff_auditleft selectors follow the new owners of compatdata, NU9, registry beta and O1.

The advanced formatter requested four wrapping changes, applied only to the two new crates. Codex unit tests 25, advgil_codex_reads 1, ci83_spellings 1, nu11p_mqr's ownership and methods rows 7 checks, car-adv source tree, host retry and first reads 6 passed. Fresh advcodex, advfake, advaccount and advusage built. Ratchet --write-baseline --base 816450d54 apportioned 10/107/14/0 to Codex, leaving car-adv 57/748/50/1. All other rows unchanged since 12. Next are the comparisons and final checks.

The 3 comparisons passed in 79 s. diffs_advcodex_autocheck.AutocheckDiff.test_the_table_and_the_judge covered 603 schemas. diffs_advcodex_session and diffs_advusage_codes.MeterDiff.test_kept_backend_checks_again covered session and cache behaviour. 686 EQUAL, 1 INTENDED (F6-advanced-reader-ended), 0 DIFFER and 0 STALE. The BackendFor implementation was placed before the test module for Clippy.

All five in-memory mutations were detected and restored. Placement rejected the omitted Codex root, a composition claim on compatdata and the duplicate Codex root. b17_findings caught the dev dependency on car-adv and a1_findings caught the injected turn/start in compatdata. Both cargo fmt --all --check runs passed after the four wrapping changes. Clippy and the final guards are next.

Both `cargo clippy -j 2 --locked --all-targets -- -D warnings` runs passed (standard 5m30s and advanced 2m19s). Base blob comparison found 35 of the store's 39 old files and 20 of Codex's 25 byte-identical including schema_gen. The nine changed moves were state/{agent_host,scoped,session,seam/accounts} and codex/{account,kept,mod,session,turns}. Three new Codex modules cover discovery, home and live profiles. No frozen tests changed.

Groundwork passed with 21 standard and 9 advanced packages. The final normal ratchet passed. Across the four units the edition went from 81/879/64/4 to 81/878/64/4, in TypeError, Raised, Py< and unsafe order. Standard rows and the standard Cargo.lock are unchanged.

## 14. Hook

`hook/{mod,format,handler}` move unchanged into car-adv-hook, rank 4, over car-adv-machine, car-codex, car-machine, car-platform and car-policy. `product/hook`, the live hands, stays in E. `car_adv::hook` is a re-export. No external dependency.

Both locked all-target checks passed. The crate's own test 1, race_stophook 7, d15_engine 2 and r9_platform 2 passed. Placement 8 (rows unchanged), groundwork 21 and 10. All five planted faults were caught (root left out, wrong owner, second owner, dev edge up, writing call in handler.rs) and the tree was clean after them. Ratchet row 0/0/0/0, every other row unchanged.

14 passed. diffs_advhook (claim, handler, plugin) ran 6 tests in 431 s, 1403 EQUAL, 0 INTENDED, 0 DIFFER and 0 STALE. Structure, repeat coverage and deep threads passed (64).

## 15. Shared remote operations

`courier/remote` now owns the names, `Failed`, `Layer`, snapshot, listing, metrics, resolve and the actions that `control/remote` held, together with the resident's vocabulary, `setup_time`, `starts` and `stopped` from `engine/remote`. The Dashboard cards stay in control, the errand and its `Code` in the engine, and both name the moved items at their old paths. The runtime's implementation of the courier's contract and `SharedAdapter` move to `product/courier_runtime`. `courier::main::SharedAdapter` stays as a re-export until the extraction. The courier takes the machine's turn directly. It has no source edge to control and only that re-export to the engine.

Both locked all-target checks passed. car-adv's own courier and remote filters 12, advgil_waits 3, bughunt_advs 56, d15_courier 4, r9_scoped 1, network_guard 1 and advserve 22 passed. The filters include the loopback API after a request that panicked. Placement 8, 288 modules. Groundwork and the ratchet passed with every row unchanged.

15 passed. diffs_advcourier_pure and diffs_advcourier_state ran 8 tests, 512 EQUAL, 3 INTENDED (ADVS-14 twice, F17-status-not-a-number once, as in unit 10), 0 DIFFER and 0 STALE. Structure and deep threads passed. The Dashboard's cards are compared only through the proxy, which GitHub runs.

## 16. Courier

`courier/**`, with its template, moves into car-adv-courier, rank 6, over car-adv-machine, car-adv-platform, car-adv-policy, car-adv-store, car-codex, car-config, car-machine, car-platform, car-words and the existing bundled rusqlite. 22 of 23 Rust files and the template are byte-identical. `courier/main` loses only the unit 15 re-export, which car-adv's `courier` module now composes beside the contracts. The four line ceilings, five thread rows, two deep-thread allowances and gen_nameprep follow the files. `gen_nameprep.py --check` says the tables are current.

Placement 8 with 288 modules, 661 cross-item paths and 44 item pairs. Groundwork 21 and 11. All five planted faults were caught (root left out, wrong owner, second owner, dev edge up, writing call in api.rs) and the tree was clean after them.

Both locked all-target checks passed. The crate's own tests 12, advgil_waits 3, advhost_idna 3, bughunt_advs 56, d15_courier 4, network_guard 1, r9_platform 2, r9_scoped 1, nu11p_mqr's whole program (it scans every library root) and advserve 22 passed. The ratchet moved 7/50/0/1 from car-adv (57/748/50/1 to 50/698/50/0) to car-adv-courier. The one unsafe is the CSP literal. Edition totals are unchanged at 81/878/64/4.

16 passed. diffs_advcourier (pure, state, mailtime) ran 9 tests in 66 s, 523 EQUAL, 3 INTENDED (ADVS-14 twice, F17-status-not-a-number once), 0 DIFFER and 0 STALE.

Both clippy runs with warnings denied and both fmt checks passed. Structure, panic boundaries, deep threads, repeat coverage, pyword scan and Windows languages passed (105).

## Gains and retained behaviour

- G1. Store builds without courier, Codex, engine or a report runner. The product supplies one live profile host while file handling stays with the store.
- G2. Codex builds without the advanced engine, courier or report. The process adapter stays in composition, discovery is shared and the usage reader injects the original chain memory.
- G3. The hook builds without registry, store or engine, and the courier without Codex reading, control or engine. A send path or an engine call from either is now a manifest change that the structure guard refuses.
- L1. The old module paths still compile via re-exports, including seal and home installers and the account runner. Rust callers of outbox and feed import CourierScoped. The r9_scoped test checks live borrows. Session comparisons check engine messages and replies. Both first-reader orders and the host retry test passed after extraction.
- L2. No schema, policy, wire format, command, external version, profile or shipping change. The focused checks above exercise scratch files, refusal classes, read/write order and rollback. No test was removed or weakened.

## Integration

The full differential, including StatementDiff, test_the_record, older releases and unselected junction fixtures, full car-adv tests, check_rebuild and edition audit are for GitHub. The rediff scripts were syntax checked without starting their full lanes. The merge of car-v0629-next (0805f1144) had one conflict, the ratchet baseline's base line. Both sides' counts stand.

### What is left after unit 16

- Units 17 to 19 prepare cuts 10 and 11 inside car-adv, 20 extracts car-adv-control, 21 closes the composition. Unit 17 comes first: a borrowed context for control/resets, sendnow, codexstart and opencodex. `control/remote` takes the courier's Runtime contract and has no engine edge left, so it is ready for unit 20. `control/courier` keeps one, to engine/push.
- `(COURIER, HOOK)` and `(HOOK, PLATFORM)` in PORT_EDGES come only from product/courier and product/hook, which stay composition.
- Owed to GitHub, besides the list above: the advanced proxy lane, which alone compares the Dashboard's remote cards and the resident's errand, and repeat_threads.

### The last guard (seat R9E)

test_a1_a_send_from_the_control_layer raised a ScanError. Its cause predates this part. rustscan cut a test-only struct field through the end of the file, so car-ui's edit/layout.rs could not be read, and the caller search first reached that file when the advanced window called String::leak (ad846a453). The reader now ends a field, variant or arm at its comma. Across all 1660 files under src only layout.rs gives different tokens, from an error to 2267. A1 and its lists are unchanged. After it Structure 58, panic boundaries, deep threads, repeat coverage, pyword scan and tag amendments passed, as did placement and advanced stack (20), groundwork 21 and 9, the ratchet, both clippy runs and both fmt checks.
