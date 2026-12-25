# R7 third part

Base `15708370c`. The launcher makes one commit. All checks here used direct PowerShell, offline Cargo with two jobs, the missing Codex executable, private home paths and the real-world guards including IPC. The direct invocations replace the Bash wrappers on this sandbox. The six watcher families below use the same comparisons through rediff_r7.py with a fresh debug harness and stub.

## R7-07

The loop, join, host adapters and scripted worlds use fail::Fault. StateFromNewerVersion alone exits 4 at open. Both newer kinds exit 4 in a tick. An unreadable setting before the engine stays quiet. StoreError and UpgradePending keep the tick label. The store variants use car_store::errors::Kind. Named, panic, unreadable and unjoined failures retain their exact messages including nonstandard scripted details. A known class raised by panic still selects the same loop branch. Equality continues to compare class and text. Failed and its constructor remain for compatibility until R9. The engine maker and the unjoined fallback still have callers.

The 2 r7_fault_words, 11 r7_tick_sort and 23 Python panic boundary tests passed. The advanced all-targets check, workspace formatting and warnings-denied Clippy passed.

The six watcher families ran 8 tests. Seven passed. SweepDiff.test_sweep failed while the Python fixture tried mklink /J. The comparisons reached 63 equal and 7 intended cases with zero other differences and zero stale expectations.

## R7-09

Tests went first on the live-read path. r7_tick now checks the number of snapshots and the heartbeat row even after a failed build or tick. It reads that row directly because the malformed settings case must refuse a new Store. r7_tray runs in a child with the same private environment. Seed 0x7629ac7 selects 50 delays from 0 through 7999 microseconds. A separate thread performs a real popup set_enabled while the plug answers Tray. It finishes before the tick can take the popup. Each round checks the durable bit, the queued view's paused bit, exactly one snapshot and Tray then Status. The test also holds the lock across a tick, sees no snapshot and only Tray, then checks the next snapshot. The existing surface test counts zero popup reads on contention.

The App keeps one Control for the baseline and icon, preserving the file identity, time and length checks. The open Store is borrowed. A tick owns the Look only until it draws. ControlPopup has two sources with one implementation of the eight writes. TickRead borrows the Look and the connection. Shared and the watcher use the same atomic counter. The read before Look is checked again under try_lock. A finished click selects the original live reader, and a busy popup skips this turn. A successful menu toggle or disarm also invalidates the earlier read. The language refresh and snapshot_now paths still use the previous snapshot. No change to heartbeat scheduling, home locks or shutdown order.

### Measured cost of failing reads

The same r7_tray fixture passed on both paths. After each SQL change the fixture restores the column or value and checks a good tick again. One retained row distinguishes read failure from a successful empty read.

| Read damaged | Plug questions | Snapshot and popup on both paths |
|---|---|---|
| Pending record, invalid thread | none | No snapshot |
| Stored settings, invalid enabled | none | No snapshot |
| Failure marks, unavailable history column | none | No snapshot |
| Thread tiers | Tray | Snapshot, read_failed, retained rows |
| Watcher heartbeat | Tray | Listing tolerates it, status cannot supply homes, retained rows |
| State counts, invalid UTF-8 in a nonpending state | Tray | Snapshot, read_failed, retained rows |
| Disabled threads without an unmatched candidate | Tray | Counts succeed, listing fails, retained rows |
| Disabled threads with an unheld unmatched candidate | none | No snapshot |
| Healthy | Tray, Status | One complete snapshot |

Look now stores the disabled result separately. Counts consult it only at the old lazy lookup point. The listing always needs it. This differs from the infallible set in the plan. The edition-only tray path still uses the narrower StoreTray read.

### Idle counts per body

Eight measured bodies per local run. The existing tick_time probe ran on disposable source copies with a scratch fixture and host DLL, offline with LTO and optimization off. The statement column sums the SQL helper calls including transaction boundaries. The begin wrapper itself is not a second statement. File opens count the instrumented file helper only.

| Stage | New state connections | Read begins | Write begins | Commits | Rows | Tuples | Execute | Statements | File opens first, later |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| R7-00 | 2 | 18 | 1 | 19 | 8 | 33 | 7 | 86 | 4, 3 |
| Before R7-09 | 2 | 17 | 1 | 18 | 7 | 33 | 7 | 83 | 4, 3 |
| After R7-09 | 0 | 9 | 1 | 10 | 2 | 8 | 1 | 31 | 3, 1 |
| Final R7-12 repeat | 0 | 9 | 1 | 10 | 2 | 8 | 1 | 31 | 3, 1 |

The loop still writes its heartbeat on every non-exiting tick, including the error cases. No single transaction is claimed for all the reads.

R7-09 checks passed for r7_tick_sort, r7_store_closed, r7_plug_questions, r7_tray, number_line_loop and repeat_host including host-watcher-cycle. Advanced check, fmt and Clippy passed. The watcher families and surface_popup gave 12 passes and the same blocked SweepDiff junction setup. The 523 popup model scripts covered 6909 steps. The view cases covered 22 languages. The comparison rails reported zero unexpected differences and zero stale expectations.

The 93 host-contract, structure and panic checks, three control Look tests, watcher_api and host_watcher passed. The watcher library, popup_own_thread and stop_windows showed the same four failures before and after switching the reader, listed below.

## R7-10

collect_bundle calls eleven parts serially, using one Redactor. Nine helpers are in diagnostics/parts.rs. Control::installation stays in diagnostics.rs and bundle_compatibility keeps its public caller. Keys are inserted at the same positions. This table records the ordinary error paths from the code. A partial result below leaves prior parts intact and permits later probes unless the row says it ends collection.

| Part in order | Result on failure |
|---|---|
| Header, product and system | Direct clock, version and system values. No local error conversion |
| Settings | A load failure returns the error and ends collection before status |
| Status | Redacted error text truncated to 200 characters under error. A non-object answer gives null |
| Once words | count is null |
| State | records and events both empty, redacted state_error up to 200 characters, no statistics. An already read schema_version stays even after a later failure |
| Installation | Language may be null. Each registration may say unreadable. Missing files give false |
| Compatibility | Invalid settings yield status invalid and the exception class. Otherwise the host view retains its own status |
| Detection check | Object with error set to the raised class |
| Compatibility report | Object with error set to the class. A normal refusal remains data |
| Edition | A deferred answer omits the key. A contribution is redacted in place before logs |
| Logs | A missing file is omitted. An unreadable existing file gives an empty list from logbook::tail |

The 12 diagnostics library tests, twin_plug_surfaces and r7_observed passed. Advanced check, fmt and Clippy passed. The 10 host_checks, GoldenActsDiff and DiagnosticsDiff comparisons passed, including 42 golden streams over 29 commands and 112 cases, 25 detection worlds and 10 rescan worlds. The redaction and local status allowances accounted for all 29 intended differences.

## R7-11

Before removing defaults, git grep across src/advanced for Outside, Refusal::NotPorted, cli::not_ported and the five standard crate paths returned 98 lines. The two mentions of Outside are prose. There is no advanced implementation or dependency on the removed names. Unlike the plan's two implementors, the tree has three. SystemOutside, WorldOutside and tests/twin_machine::Recording all provide backend, resource_users and doctor_live_view.

The 16 names in ActionKind::ALL correspond to 16 Act variants. Toggle and disarm, open dashboard and chat, and the two seen actions retain their paired handling. The ABI dispatch matches ActionKind exhaustively. The named adapter still returns not_ported on an unsupported scripted action. Host requests still pass Action::parse first. Numbers count typed calls with the old log, numbers and notice exceptions. Work returns bytes, refusal or nothing. Refusal serialization stays inside the guard and hand_out alone transfers ownership. No change to the ABI number, names, field tables, POPUP_CALLS, run_deep, exit codes, role dispatch, core stub or event encoding.

The host library passed 11 cases including every_host_action_matches_the_named_adapter. Both host_watcher cases, both watcher_api cases and the 35 host contract and panic boundary cases passed. Advanced check, fmt and warnings-denied Clippy passed.

The 42 CLI, bridge_acting, host_checks and surface_notifier tests passed. The comparisons covered 598 bridge requests, 43 CLI parser lines, 35 CLI command runs, 192 setup runs, detection and rescan, 198 activation cases and 1910 notification builds. There were no unexpected differences or stale expectations. The six watcher families were already run at both watcher stages.

The release car_core.dll was passed to abi_exports. All five tests passed including the list of exports, imports and absence of panic and soak hooks. The panic-test feature passed a_panic_costs_one_tick_and_one_call. No window or screenshot was used.

The final five-crate run added car-host and the new tests. It reported 374 passed, 15 failed and 3 ignored. All 15 failure names were present before these edits.

### Sandbox comparison

Before the change, cargo test --locked --no-fail-fast -j 2 for car-bin, car-control, car-surface and car-watcher gave 353 passed, 15 failed and 3 ignored. The ignored helper, launcher_helper and role are child entry points. The following failures match the prior run recorded in part two. These are observations on this machine. IPC and process guards, unavailable junctions and the execution environment limit what can be inferred about CI.

| Crate and target | Failed tests |
|---|---|
| car-bin lib | a_core_given_up_on_ends_with_everything_it_started |
| car-bin outside_seams | the_command_line_s_outside_answers_as_v0_6_26_does |
| car-bin race_cli_stop | downgrade_state_stops_a_watcher_that_had_not_made_its_stop_event, stop_stops_a_watcher_that_had_not_made_its_stop_event, uninstall_stops_a_watcher_that_had_not_made_its_stop_event |
| car-bin relay_handles | codex_reads_the_end_of_the_output_only_when_the_core_ends_as_v0626_did, the_relay_hands_the_core_every_inheritable_handle_as_process_start_did |
| car-bin twin_cli | an_uninstall_aborts_on_an_unknown_or_running_watcher_and_removes_no_registration |
| car-control acting | a_scratch_home_asks_a_watcher_mutex_of_its_own, the_watcher_asking_on_its_own_thread_is_running |
| car-control review_bridge | a_junction_at_config_is_refused_by_ensure_and_by_the_store |
| car-watcher lib | a_refused_start_says_what_pythons_oserror_says |
| car-watcher popup_own_thread | the_popup_drawn_on_the_thread_holding_the_watcher_mutex_says_it_runs, the_watchers_own_probe_on_the_holding_thread_says_it_runs |
| car-watcher stop_windows | a_stop_ends_the_watcher_whenever_the_host_asks_it |

## R7-12

Release car-harness bench host --runs 20 --bridge-calls 200, 20 starts and 4000 calls in each series. The first snapshot ends startup. Times in milliseconds on a shared machine. The changed tree includes R6 and other intervening work, so this comparison cannot isolate causation. See R7-09 above for per-body counts.

| Stage | Surfaces p50 | Start p50 | Bridge p50 | Bridge p99 |
|---|---:|---:|---:|---:|
| R7-00 | 101.6867 | 189.0563 | 1.5529 | 2.6952 |
| R7-12 | 80.2703 | 127.0966 | 1.0839 | 2.3994 |

The harness has no standalone bench alloc command. Its allocator is part of bench tick. The long allocation and days runs remain with the conductor.

### Deliberate mistakes

Each was applied alone to the source, checked with cargo test --locked -j 2 and the exact test filter, and restored byte for byte before the next. Each named test failed, exit 101.

| Mistake | Test that caught it |
|---|---|
| Put edition before version | r7_observed::observed_facts_reach_the_window_in_wire_order |
| Let absent conversation text fall through to null | r7_bridge_order::absent_and_explicit_null_go_to_their_own_operations |
| Replace the Status question with another Tray question | r7_plug_questions::one_tray_then_one_popup_status |
| Ignore a changed Acted counter | r7_tray::completed_click_wins_over_earlier_read |
| Map StateFromNewerVersion to an ordinary store refusal | r7_tick_sort::newer_state |

## Hand-off to R9 and the window seats

A literal whole-word Map census in every .rs under the five src trees counts comments, signatures and in-source tests as well as operations. It measures remaining spellings, not allocations or distinct data models.

| Crate | Files with Map | Spellings | Consumers of remaining maps |
|---|---:|---:|---|
| car-control | 36 | 221 | Bridge payloads, dynamic command replies, ordered status and dashboard parts, MCP tool parameters and JSON-RPC, settings and managed policy, edition additions, diagnostic and report redaction, legacy state, record descriptions |
| car-surface | 19 | 122 | Borrowed wire views and unknown window fields, popup rows, menus, catalog and card words, toast commands, tray marks and odd scripted inputs for the Python comparisons |
| car-watcher | 32 | 223 | Engine adapters for scripted record and settings calls, home and health data, checkup and rescan, notice details, popup actions and ordered snapshots, counters and edition payloads |
| car-bin | 2 | 11 | CLI settings, records, platform replies and setup arguments |
| car-host | 2 | 11 | ABI envelopes, parsed action fields in table order, event and refusal objects |

Remaining store row readers include control actions for binding, enabling, cancellation, rescan and usage, codexstart and look for older stores, records for pending-all and timelines, and diagnostics for the full export. Watcher callers include the armed afterwork decision, checkup, homes, waking, join/maker recovery facts, join/engine corroboration and the join/store compatibility surface. The CLI uses them for pending, cancellation and install. No extra all_records is added on a tick. Health writes its separate file earlier. Store::get is distinct from looking up a key in a Map.

Keep Failed and its constructor, the Watcher::post_action text adapter, PLAIN and WITH_ARGUMENT, poll_seconds for unvalidated inputs and tray::model::snapshot_from until their callers migrate. Keep the deep bridge and watcher stacks until deep Value destruction is safe. The window seats still need wire fields, row menus and event bytes. No readiness key was added.

### Odd values still retained

- Control status decodes engine_state, last_tick_at, last_tick_ok, code_version, pid, started_at, awake_since, memory_peak, ended and ended_at losslessly. Usage, homes, self_check and edition payloads still have open shapes.
- Surface wire/status keeps enabled, observe_only, watcher_running, upgrade_pending, startup_enabled, pending, failure_unseen, unconfirmed_unseen, running, ticking, last_tick_at, last_tick_ok, pid, started_at, awake_since, memory_peak, ended_at, memory_now, read_at, used_percent, window_minutes and reset_at.
- Surface wire/pending keeps thread_enabled, attempt_limit, once_words, eligible_at, recovery_attempts and terminal. The underlying Record retains the original row.
- Surface wire/tray keeps enabled, waiting, running, held, unmatched, next_at, blocked, failure_unseen and unconfirmed_unseen. Counts retains the seam's odd enabled and computed next_at. The new live reader uses Typed only for the store's already validated enabled boolean.
- Arguments still distinguish an absent field from explicit null. Popup calls, usage windows and unknown extensions keep the original values. No new Odd coercion was introduced.

### Pins

Measured lines in the five crates. Unchanged pins can stay. The lower candidates are car-bin cli 2172, car-host abi 929, car-watcher app 932, checkup 1131, launcher 770 and watchloop 949. car-watcher api is 658 and can leave the long-file list. Other pinned files are car-bin argparse 775 and parsers_gen 777, car-control actions 958, host 978, mcp/tools 797 and ownreport/evidence 807, car-surface notice_card 1236, notifier 1063, notify 1144 and popup/model 1221, car-watcher afterwork 738 and join/maker 797.

## Final checks and remaining integration work

After restoration, the 23 cases in r7_observed, r7_bridge_order, r7_plug_questions, r7_tick_sort, r7_tray, r7_fault_words and r7_store_closed passed again. All 3 several_homes tests passed. Python ran 441 tests successfully in test_rust_structure, test_rust_panic_boundaries, test_host_contract, test_consumer_fields, test_wire_types, test_bridge_encoding and the ten test_mcp* modules. No tests were skipped there.

### Ratchet

The same release car-harness ratchet --root scanned a disposable git archive of HEAD and the worktree. Both exited 1 with exactly two findings. car-platform has 536 unsafe lines against 526 allowed. car-window is missing from the provisional baseline. Neither crate nor the baseline changed here. The columns below are TypeError, Raised, Py< and unsafe in that order.

| Crate | 15708370c | Final |
|---|---|---|
| car-control | 5 / 110 / 10 / 0 | 5 / 110 / 10 / 0 |
| car-surface | 11 / 44 / 124 / 0 | 11 / 44 / 124 / 0 |
| car-watcher | 10 / 99 / 121 / 17 | 10 / 94 / 121 / 17 |
| car-bin | 4 / 42 / 0 / 0 | 4 / 37 / 0 / 0 |
| car-host | 0 / 0 / 0 / 53 | 0 / 0 / 0 / 53 |

G1. Typed watcher failures now select the loop branch. G2. One open connection and one pending set feed both views on an uncontended tick. G3. The diagnostic parts are independently readable in the original order. G4. The compiler requires a watcher mapping for each host action and a decision for every reply.

L1. cargo test on the R7 watcher tests plus the six watcher comparisons checked the exception words, exit branches, snapshots and questions. L2. The SQL and click tests, host_watcher and repeat_host checked error boundaries, click freshness, shutdown and event delivery. L3. rediff_r7.py checked CLI exits, output, actor effects, diagnostic files and localized popup and notification values. L4. abi_exports, panic_feature and test_host_contract checked ABI 1, the six exports and recovery after panic. L5. Advanced all-targets checks and the git path audit kept both editions compatible without changing advanced code, goldens, pins or baselines.

The rediff entry point was rediff_r7.py --no-build with explicit family selectors and rebuilt debug binaries. This covers watcher_check, watcher_launcher, watcher_loop, watcher_nu5, watcher_pieces, watcher_reload, surface_popup, host_checks, bridge_acting, cli and surface_notifier. The separate rediff_watcher.py and rediff_host.py wrappers would rebuild the other workspaces. The latter also includes the engine families outside R7. The conductor owns those, the full 18-family run, long runs, live UI and sandbox refusals. No claim is made for those checks. The two ratchet findings need integration outside these paths.

The final git diff --name-only plus untracked-file audit found 47 Rust paths and this report. By crate, car-watcher 32, car-harness 6, car-control 4, car-bin 2, car-host 2 and car-surface 1. The repeat/days.rs change is the harness accessor required by Fault. No days test was run. No changes under src/advanced, car-engine, car-policy, car-codex, car-window, car-tray or the repository tests tree. The final advanced cargo check --locked --all-targets, cargo fmt --all -- --check and cargo clippy --locked --all-targets with warnings denied for the six crates passed again after mutation restoration.
