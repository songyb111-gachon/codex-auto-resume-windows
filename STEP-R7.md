# R7, second part

Base 6672f804b. The launcher owns the single commit. All runs were serial, offline and guarded against real engine, launch, process, power, secrets, network, IPC and registry access. Rust used the locked debug workspace with two jobs. Git Bash cannot start in this sandbox, so the runs used PowerShell directly. No goldens or pins were edited.

## R7-04

G1. `car-control/src/status/observed.rs` owns the status facts and writes the ordered map once. The watcher running flag comes from the same observation as the nested one. The dashboard calls the existing status entry and appends current memory only there. MCP adds compatibility in place. Its panel now sets language before state open using the very settings the observation will return. The edition still sees the whole base status exactly once and can replace usage in place. The listing renderer adds its nine fields to a Record in wire order.

L1. `cargo test --locked -p car-control` with targets memnow, nu5_status_text, nu13_worked, twin_control_dashboard, twin_homes_full, twin_plug_surfaces and r7_observed passed 39 tests. `rediff_r7.py --no-build` with the debug harness passed bridge.FramingDiff.test_goldens_framing_cases, bridge_acting.GoldenActsDiff, bridge_commands.GoldenCasesDiff, mcp.GoldenMcpDiff and surface_popup.ViewDiff (6 tests, no unexpected differences). This covers ordering, partial failures, plug output, framing, MCP documents and popup wording in 22 languages.

The computed flags are bool, including enabled after the administrator pause, and nullable mutex/ticking answers remain nullable. Counts come from SQLite integer counts. Heartbeat engine_state, last_tick_at, last_tick_ok, code_version, pid, started_at, awake_since, memory_peak, ended and ended_at round trip via Lax, including Odd. Usage and self_check remain arbitrary values. A missing engine_state is unknown. The other missing copied values are null. Awake and self_check still require a running watcher.

## R7-05

G2. Counts uses one scan and lazily asks for disabled threads at most once. A read moves the popup rows and status into the model. The actual Shared field carries Readiness beside the map. All three event writers send only the original map. The diagnostics probes remain serial.

L2. `cargo test --locked` on the surface and watcher libraries plus twin_usage_surfaces, review8_seam_panics, r7_counts and r7_plug_questions had only the baseline refused-start failure. The readiness test serializes the actual field, reads it through wire::PopupField, compares bytes and checks NeverRead, ReadFailed, Ready, Ready retaining a nonempty row after failure, and NoStatus. The seam still accepts mapping-like pairs and assigns rows before testing the status. Enabled and next_at preserve odd kinds through Lax. The disabled lookup still precedes hashing on a candidate. `python -m unittest` passed 101 tests in test_host_icon_tick and the non-window classes of test_tray_popup. The live test_host_tray_live and test_tray_popup.WindowsTests require the GUI lock unavailable here.

The R7-05 rediff selection covered six surface families (review8.EdgeDiff) and watcher_pieces. 20/22 passed, including 523 popup scripts, 850 perform cases, 509 tray snapshots and the 22-language views. ToastDiff.test_toasts expected a recorded start but the toast guard suppresses it. SweepDiff.test_sweep could not make the fixture junction with mklink /J. These tests require a suitable external runner. No guard was lifted.

## R7-06

G3. Operational settings now cross the current store boundary as SettingsFacts. The old row was produced by read_settings_facts().into_row(), so validation still precedes every field read. The before-change r7_tick_sort run passed 10 tests including the two new raw SQL probes. They change the scratch state after open, capture the real log and test the interval directly. The only production change before that run was exposing poll_interval to the integration test.

L3. The table below is the before and after contract. Each current store reader in the next table uses all four checks together even when it needs only one field. A rejected row raises StoreError before truth testing, string conversion or arithmetic. Kinds below refer to SQLite results after affinity. A missing row, multiple rows or a singleton other than one is rejected.

| Stored field | Absent | Null | Wrong kind | Out of range |
|---|---|---|---|---|
| enabled | reject | reject | reject | only integer 0 or 1 (or bool) |
| observe_only | false | reject | reject | only integer 0 or 1 (or bool) |
| poll_seconds | reject | reject | reject including floats | only integer 5 through 3600 |
| armed_at | reject | reject | reject non-numeric or non-finite | 0 through 253402300799 inclusive, zero refused when enabled. Numeric kind retained |

| Reader | Same result before and after |
|---|---|
| watchloop poll_interval | A nonzero override bypasses storage and is clamped. Bad row logs `poll interval read failed (StoreError); no submission was made` and gives 30 seconds. The separate poll_seconds seam still applies Python integer conversion. |
| watchloop tick_body | On error the tick fails before announcing either enabled answer or entering the engine tick. The last enabled answer is unchanged. |
| watchloop keep_awake | Off skips the query. Otherwise reject within the existing guarded wake operation. Enabled and the administrator pause still decide pause. |
| App managed_pause | A rejection is logged under administrator's pause. Only a valid enabled row is switched off. |
| afterwork paused | A rejection propagates. Disabled, administrator pause, stored observe_only or the file's exact true still pauses. |
| health status writer | A rejection stops that write. Valid observe_only still combines with file truthiness. |
| checkup | store_failed still handles rejection. Valid enabled still combines with the policy pause. Engine::detection_since gets the unchanged ordered row at that boundary. |
| StoreTray settings | The seam gets the same ordered row or store error class. |
| status observe | from_store on rejection. Valid enabled still respects the policy pause and observe_only still combines with file truthiness. |
| records described | from_store on rejection. Valid enabled goes to the public description as a bool. |
| actions set_enabled and not_checked | Both reject through from_store. One reads back the saved flag, the other keeps the policy and file checks. |
| codexstart paused_for_codex | Existing state with a bad row still raises through from_store. A missing database or refused open still answers false. A valid flag is inverted. |
| CLI status and installation | Both reject through store_error. Status preserves armed_at when enabled. Install reports the validated switch. |

Homes::requests_left still skips a missing record. It now uses InterruptionId and Store::record. Both old and new accessors validate home_key first, rejecting absent, null, non-text or a nonempty value other than 64 lowercase hex digits. An empty key names the default home. The lookup still skips non-UTF-8 request keys and only marks an unserved home after every home had its turn.

Paths::path borrows the same required strings (no optional, null, wrong-kind or numeric cases). File existence, links, size limits and fallback paths are unchanged. Preview with edits uses Settings::read and its max_recovery_attempts getter at the old coerce site. Absent, null, wrong and out-of-range inputs still use the same field coercer. Only integers 1 through 20 survive and all other inputs default to 4. An odd result is retained by to_value. Without edits the clamped settings are read unchanged. Already clamped settings are never coerced a second time.

Four legacy readers retain LegacyStore::settings (actions, codexstart, status and CLI install). There is no current store.settings() production reader in the changed crates. TrayStore::settings is the arbitrary-value seam. The test in car-watcher/src/join/store.rs remains untouched. The settings lock and the per-home sleep check remain in place.

The R7-06 selection of rediff_r7 ran watcher_check, watcher_launcher, watcher_loop, watcher_nu5, watcher_pieces and watcher_reload, the three R7-04 bridge selections, CLI ParserDiff and CommandsDiff.test_status_and_doctor. 12/13 passed. SweepDiff.test_sweep again failed on the fixture junction. Through the comparison rules there were 126 equal, 24 intended, 0 different and 0 stale cases. The four-crate rerun had 350 passed with the same 15 failures and three helper roles ignored. It finished with over 35 minutes remaining.

## R7-08

G4. `car-control/src/look.rs` owns the facts of a tick without holding a connection. The list and status each have one renderer shared by live and supplied facts. A standalone command reads its own subset of a look so it does not acquire the other part's failures. Status shares one heartbeat between the nested watcher and homes. The watcher tolerates a failed read as before. The homes field propagates that failure. A listing tolerates a failed heartbeat. Failed tiers belong to the list and failed state counts to status.

L4. `cargo test --locked -p car-control --lib look::tests` passed three tests. One real bridge serve request for status with a pending row called watcher_status once. The count at the car-control boundary was one pending_of result with exactly state, last_error and queue_id, zero other columns. The output had one waiting_reset code. These are the three inputs read by domain::public::public_code. This is a count of columns delivered to the bridge, not physical SQLite column reads. Inside car-store, pending_of goes through selected_as, sorted_as and validated_record before only discards other fields. The plan excludes car-store. A narrower SQL SELECT would need a separate decision about rejecting invalid fields outside the projection.

The second test checks byte equality of both results, one heartbeat for a shared look, no new code query, and separate error propagation. The third checks that only rendering asks the edition, the extra key stays last and the newer meter reading reaches the watcher. The dashboard, edition and r7_plug_questions tests also passed. No R7-08 watcher change was made.

### Next part

R7-09 can borrow the loop store and call control.look once. Pass look.pending, look.disabled, Lax::Typed(look.settings.enabled) and look.marks to Counts::of. Use pending_with and get_status_with in TickRead. observe_with, like observe, returns pre-edition facts. get_status_with applies the edition once. The listing still reads usage checks from the supplied store, and the host probes and settings file remain live. The current direct tray path asks for disabled threads lazily. Look acquires the set up front, so verify the disabled-read failure boundary before switching the live tick. Keep the popup click race, the language refresh snapshot and the serial diagnostic probes in their own stages. The C# event has no readiness field.

## Deliberate changes rejected by tests

Each changed source was restored byte for byte and the test was run again.

| Temporary mistake | Failing test |
|---|---|
| Reverse version and edition | r7_observed::observed_facts_reach_the_window_in_wire_order |
| Write null instead of an odd pid | r7_observed::an_odd_heartbeat_is_copied_verbatim |
| Fetch disabled threads for every candidate | r7_counts::unmatched_candidates_share_one_disabled_read |
| Drop retained rows on failure | surface::tests::readiness::real_popup_readiness_matches_the_event_even_after_a_failed_refresh |
| Substitute 29 for the failed poll read | r7_tick_sort::odd_settings_refuse_the_tick_and_keep_the_poll_fallback |

## Integration evidence

`cargo test --locked --no-fail-fast` for car-control, car-surface, car-watcher and car-bin before edits gave 343 passed, 15 failed, 3 ignored. The following is the baseline failure set.

| Target | Failing cases |
|---|---|
| bin lib and outside_seams | a_core_given_up_on_ends_with_everything_it_started, the_command_line_s_outside_answers_as_v0_6_26_does |
| bin race_cli_stop | downgrade_state_stops_a_watcher_that_had_not_made_its_stop_event, stop_stops_a_watcher_that_had_not_made_its_stop_event, uninstall_stops_a_watcher_that_had_not_made_its_stop_event |
| bin relay_handles | codex_reads_the_end_of_the_output_only_when_the_core_ends_as_v0626_did, the_relay_hands_the_core_every_inheritable_handle_as_process_start_did |
| bin twin_cli | an_uninstall_aborts_on_an_unknown_or_running_watcher_and_removes_no_registration |
| control acting | a_scratch_home_asks_a_watcher_mutex_of_its_own, the_watcher_asking_on_its_own_thread_is_running |
| control review_bridge | a_junction_at_config_is_refused_by_ensure_and_by_the_store |
| watcher lib | a_refused_start_says_what_pythons_oserror_says |
| watcher popup_own_thread | the_popup_drawn_on_the_thread_holding_the_watcher_mutex_says_it_runs, the_watchers_own_probe_on_the_holding_thread_says_it_runs |
| watcher stop_windows | a_stop_ends_the_watcher_whenever_the_host_asks_it |

The guards and sandbox affect process launches, named objects, resource discovery and junction creation. These are measured failures here, not assertions about another machine.

After R7-06, observe_order, bughunt_plat, several_homes, r7_plug_questions, r7_store_closed, r7_tick_sort and review_core passed 25 tests. The check covers the observe-only lock and the per-home sleep order from fixb3. All 429 Python cases passed in test_rust_structure, test_rust_panic_boundaries, test_consumer_fields, test_wire_types, test_bridge_encoding and test_mcp*. The changed files whose pins may come down are car-bin/src/cli.rs 2177, car-surface/src/popup/model.rs 1221, car-watcher/src/afterwork.rs 738, app.rs 958 and watchloop.rs 951. The structure test also reports existing headroom for car-adv/src/engine/usage.rs 1788, car-adv/src/runtime/mod.rs 793, car-engine/src/dispatch.rs 759, car-policy/src/plug/mod.rs 810 and car-scheduler/src/watch.rs 741.

The final R7-08 rediff selection passed all seven tests. It repeated the three bridge selections and MCP goldens and added ToolsDiff.test_watcher_states and ToolsDiff.test_homes_and_policies. 20 MCP tool files and 16 tool-list and protocol cases matched. There were 39 intended changes, zero unexpected differences and zero stale expectations.

Three extra bridge_commands comparisons also passed, WorldDiff.test_managed_keys, DamagedDiff.test_older_watchers_states and DamagedDiff.test_states_of_other_schemas. These covered managed settings, v0.6.10 and v0.6.13 installations with and without the install lock, and altered schema versions. The 429 Python tests passed again after R7-08.

The final four-crate run gave 353 passed, exactly the same 15 failures and 3 ignored. The ignored functions helper, launcher_helper and role are child entry points. They are not separate tests. Each stage passed the advanced workspace check with --locked --all-targets, fmt and clippy with warnings denied after the popup test consumer was adapted to Field.map. The final read-only car-harness ratchet passed. In TypeError, Raised, Py<, unsafe order it reported car-control 5/110/10/0, car-surface 11/44/124/0, car-watcher 10/99/121/17 and car-bin 4/42/0/0.

The next integration run owns the full 18 families, long runs, live windows and cases the sandbox refused. No dependency, lock file, baseline or golden changed. No real registration was written.
