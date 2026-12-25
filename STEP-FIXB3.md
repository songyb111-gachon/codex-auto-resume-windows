# Five review findings on e63743a0b

## Findings already addressed

1. CORE-6 did not reproduce. Commit `cb4ce2b96` put a wake check between homes. In `car-watcher/src/watchloop.rs`, `tick_body` calls `slept_first` before the default tick and passes it into `Homes::look`. In `homes.rs`, `Homes::tick` calls it before each additional engine, after sync. A failed check returns before the tick. The existing `car-harness --test several_homes` passed all three tests, including a sleep during the preceding home's look, zero sends until approval and one afterwards. No edits.
2. The two-save PLAT-5 interleaving did not reproduce. Commit `98f0ec507` keeps the settings hold alive through the state write in both `Control::update_settings` and `restore_defaults`. The watcher's `App::observe_only` calls `settings::observed`, which takes the hold and rereads the file before writing. The old save cannot resume its state write after a newer successful save. `car-control --test observe_order` (1) and `car-policy --test bughunt_plat` (6) passed. These cover a blocked SQLite writer, concurrent saves and a watcher with stale cached settings. This evidence concerns the reviewed interleaving with working storage. The existing fallback for unreadable files and unavailable locks remains. No edits.

## Reproduced and changed

3. `car-adv/src/engine/usage/restart.rs` seeded the existing format-1 file with B before C in time and C before B in slot order, without warming the process cache. Before the change, `a_waiting_wrap_up_keeps_the_running_parts_slot_on_first_read` returned no waiting rows for the running turn at ordinal 1099511627781. The wrap-up and forced stop now bind their production reader to the watcher's existing chain memory. Both `LocalSource` and `Turns` get it, including owner and between-turn lookups. The production reader moved out of `usage.rs` into `usage/reader.rs`. Both first-reader orders and the existing returning-part test passed. No disk format change.
4. `car-adv/tests/goaltry_world.rs` failed with “late-marker blocked the SDK” even after correlation had reached `turn_started`. In `car-scheduler/src/watch.rs` the private `session_withdrawn` receipt now follows a successful `release_withdrawn`. No replay on a still-unconfirmed row. The advanced runtime leaves a bound session out of the ordinary session tripwire until that receipt. The tests now require availability before settlement and a persistent miss after proven non-delivery, including across restarts. A marker on the next poll or uncertain history leaves both the SDK and conversation available. All 28 `goaltry_world` tests passed. The release and the advanced receipt are separate writes. A crash between them could lose a miss.
5. `car-bin/tests/setup_refusals.rs` failed with “setup would mistake on for an update” after the core removed the Run value. Under setup's keep-entry flag, after the watcher stop check and before removing autostart, `car-bin/src/left.rs` now keeps the known on/off choice and creates setup's ordinary removal note in the owned home. A retry preserves the original on choice and an existing note. A plain CLI uninstall does not create the root note. The setup tests passed for both choices using the private registry. The two PowerShell installers and their frozen comparisons are unchanged. The next setup branch was checked in `src/setup/rust/install.ps1` at `$RemovalNote` and `Get-SignInLeft`. No live installation or reboot was performed. As with setup's own notes, persistence depends on a writable installation.

## User-visible changes and intentional differences from v0.6.26

- After a restart, a waiting wrap-up stays with its running turn even if an older part of the conversation has returned.
- A continuation that already started when Codex acknowledged deletion no longer blocks other conversations on the same Agents SDK.
- If removal stops after autostart is taken away, the next setup remembers the sign-in choice even while the old app folder remains.

These are the three reviewed exceptions. The split-slot and SDK-specific mechanisms postdate the reference. No changes to `tests/rustdiff/intended.json`, pinned lengths, frozen Python tests, screenshots or release documents.

## Verification

Ran from this worktree only, directly in PowerShell, offline, one test run at a time with two Cargo jobs. Used the requested absent Codex executable and all six CAR_NO_REAL guards. Both Cargo workspaces used `--locked` for builds and tests. The differences used locally built debug binaries, tag v0.6.26 and the pinned bundled Python 3.14.10.

- `cargo fmt --check` passed for car-bin, car-scheduler and car-adv. `test_rust_structure` and `test_rust_panic_boundaries` passed 81 cases. The first invocation also requested `test_advanced_rust_placement` on the standard path, which could not import it. On the advanced path all 5 placement cases passed. The size check reports smaller files, including usage.rs (1788), watch.rs (741) and cli.rs (2172).
- `cargo test -p car-scheduler -p car-bin --no-fail-fast` had 117 passes, 8 failures, 2 ignored child roles. All 11 scheduler cases passed. The 7 setup_refusals tests passed including the new setup test. Repeating the five failing targets with my standard production changes reverse-applied gave 35 passes, 8 failures and 2 ignored. The first baseline invocation had no captured child output, so I repeated it with captured output. The source edits were restored byte for byte each time. The exact Windows cause has not been established.
- `car-adv --lib` had 228 passes, 2 failures, 1 ignored. `product::measuring::tests::a_child_past_the_limit_answers_none_and_one_in_time_its_output` failed its timeout assertion. `report::github::tests::what_gh_started_does_not_outlast_its_time_limit` got OSError instead of Timeout, as anticipated under the guards. `--example advserve` passed 22 tests and `--doc` had 0.
- `tests/rustdiff/run.py --no-skips -k diffs_advstore -k diffs_advusage_` passed 42 tests. Of 18,419 comparisons, 18,413 matched and 6 had existing intended differences. No unexpected or stale differences.
- `-k diffs_engine` passed all 27 tests (17 equal, 10 with intended differences). `-k diffs_watcher_ -k diffs_settings` had 17 passes and 2 fixture errors before comparison. `diffs_settings_files.StatusTreeDiff.test_status_homes_edition` got WinError 5 creating a junction. `diffs_watcher_pieces.SweepDiff.test_sweep` failed at `mklink /J`. The completed comparisons had no unexpected differences.
- `tests/rustdiff/advproxy/ledger.py --debug --run` on the 19 `test_advanced_usage*.py` files passed 18 files. The entry for `test_advanced_usagestop.ThroughThePipeTests.test_the_stop_goes_through_the_apps_channel` reported no differing outcome between lanes but a failed test. The fake app saw zero calls on its scratch pipe. The proxy's AskCodex uses the unchanged default of the new binding method, so this comparison does not exercise the live file-backed reader. The exact cause is unverified.
- The extra `-k diffs_cli -k diffs_fixa_cli` comparison was stopped for the time limit. Six progress dots are not a verdict.
- `cargo clippy --locked -j 2 --all-targets -- -D warnings` passed for car-bin and car-scheduler in the standard workspace and car-adv in the advanced workspace.
- Additional `car-adv` integration tests passed in parts. `bughunt_adve` passed 20, `gfr_review` passed 11 and `goaltry_claim` passed 3, in addition to the 28 `goaltry_world` tests. The 110-minute limit left the other advanced integration targets unrun. No repeat_days, repeat_engine, full workspace or full rustdiff run.

### Follow-up for integration

The maintainer can rerun the junction fixtures, scratch pipe and Windows-dependent failures on an unrestricted test machine, finish the remaining advanced targets and CLI comparisons, and decide whether the reviewed differences need ledger entries. The engine and advanced store/usage comparisons passed with the existing ledger.

### car-bin failures also reproduced with unchanged standard sources

- `answers::tests::a_core_given_up_on_ends_with_everything_it_started`
- `outside_seams::the_command_line_s_outside_answers_as_v0_6_26_does`
- `race_cli_stop::{downgrade_state,stop,uninstall}_stops_a_watcher_that_had_not_made_its_stop_event`
- `relay_handles::codex_reads_the_end_of_the_output_only_when_the_core_ends_as_v0626_did`
- `relay_handles::the_relay_hands_the_core_every_inheritable_handle_as_process_start_did`
- `twin_cli::an_uninstall_aborts_on_an_unknown_or_running_watcher_and_removes_no_registration`



