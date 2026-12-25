# R7 first part

Base `e63743a0b`. Local stages below are in proof order. The launcher commits them together.
PowerShell ran the tests directly, offline with two Cargo jobs, the missing engine path and all six real-world guards.
The four files shared with fixb3 were left alone. The watcher loop starts at its pin of 964 lines.

## R7-00

Added line and argument tables in car-control, a class list and a one-tick App fixture in car-watcher, and
`tests/rustdiff/rediff_r7.py` for the 18 families. The fixture answers the icon's two waits and asks for a stop
before the loop opens its stop event. It checks who holds the store when the engine drops and after the loop exits.
The existing watcher loop diff checks the final heartbeat, status and self-check files, baseline calls and waits.
Its scripted world disables the icon, so the new test runs the real tray and popup path.

Two details of the released wire govern this work.

- Unknown text reaches the plug only with a successfully decoded object. Text arguments are decoded first.
  Non-text commands and malformed arguments receive the unknown-command refusal without a plug call.
- Invalid IDs, including a boolean and text in the framing golden, are echoed on refusals.

### Measurements

`car-harness bench host --runs 20 --bridge-calls 200`, uninstrumented release, shared machine.
Times in milliseconds. Start ends at the first snapshot.

| Stage | Surfaces p50 | Start p50 | Bridge p50 | Bridge p99 |
|---|---:|---:|---:|---:|
| R7-00 | 101.6867 | 189.0563 | 1.5529 | 2.6952 |
| R7-01 | 103.5340 | 188.7456 | 1.5448 | 2.6352 |

The idle probe ran in a disposable copy under the worktree target directory. It used the existing
`tick_time.py --idle` anchors and fixture generator, with two Cargo jobs, LTO off and optimization off
for counts only. The first copy lacked the plugin manifest and the first relative fixture path was empty.
The successful run copied the manifest and generated an absolute fixture in the same process.
Eight bodies each opened the state twice and ran 18 read and one write transaction. The 86 helper
statements comprise 19 begins, 19 commits, 8 row and 33 tuple queries, and 7 other statements.
Four file opens on the first body, three thereafter. No timing anchor moved.

### Baseline checks

The six R7 binaries passed 16 tests. The control, surface and watcher crate run had seven failures
before any production edit. The two acting mutex tests and both popup_own_thread tests got unknown
for a held mutex. stop_windows got named_object_squatted. review_bridge could not create a junction.
api::tests::a_refused_start_says_what_pythons_oserror_says got the mandated launch refusal.
No guard was lifted. The structure and panic tests passed 81 tests, MCP discovery passed 326.
Clippy with warnings denied, fmt and advanced all-targets check passed. The exploratory run of all
18 R7 families was interrupted for time, so there is no full baseline differential verdict.

## R7-01

One declaration in `bridge/command.rs` supplies all 51 commands, the two compatibility slices
(used in units.rs), the argument flag and both directions of the name lookup. The bridge borrows
the request through Asked and distinguishes omitted keys with Given. The exhaustive dispatch returns
a Reply. Its conversion writes the success or refusal keys once, in order. Dashboard parts keep their
positions. The two stream writers and one-shot exit rule did not change. Three additional callers
of commands::run were in nu13_worked, twin_bridge_start_watcher and twin_control_dashboard.
They now supply a Command and convert replies before the same assertions.

The full car-control run retained only the three baseline failures. Clippy, fmt and advanced check passed.
The release bridge median was 0.0081 ms lower on this pair of runs. This is not a speedup claim.
`rediff_r7.py --no-build` ran diffs_bridge, diffs_bridge_acting.GoldenActsDiff,
diffs_bridge_commands.GoldenCasesDiff and diffs_cli.ParserDiff with the release harness and debug stub.
Seven tests passed against bundled v0.6.26, 0 DIFFER and 0 STALE, with 17 intended cases.
This included 11 framing goldens, 60 streams, 112 acting and 122 quiet cases and 43 CLI forms.
The other acting, quiet and CLI classes still need integration's run.

## R7-02

The eight Method names and exhaustive invocation live in `mcp/server/method.rs`.
RpcError writes the ordered JSON-RPC error. Parse and non-object errors have their own variants
to preserve the two framing sentences. Control refusals remain tool results. Validation still runs
before method lookup. The plug's open tool set and tool bodies required no change.
mcp_panel, r7_mcp_order, r7_bridge_order, the 326 Python MCP tests, clippy and advanced check passed.
The debug harness ran diffs_mcp.FramingDiff.test_streams and diffs_mcp.GoldenMcpDiff against the
bundled reference. 117 streams, 20 tool files and the list and protocol cases passed with three
intended differences, 0 DIFFER, 0 STALE. The remaining MCP classes and long stream were not run.

## R7-03

Added `car_surface::wire` and its bridge reader tests. No new edge or crate. The extension getter
in lib.rs shares the existing popup EXTRA constant without importing popup code into wire.
Envelope::read also accepts the two malformed IDs in the framing golden. invalid_id retains
the original value separately from the integer ID. Envelope::from_value consumes a parsed object.
Part retains errors independently, and the popup derives readiness from read, error presence and
paused. No ready key was added to an event. No producer calls wire in production.

All four r7_wire_goldens tests passed. The 52 bridge files held 171 replies and ten framed responses.
Comparison uses the ordered writer on the parsed reference and the reconstructed value, including
integer and floating reset_at, with a separate partial-dashboard and odd-enabled example. Popup
tests use the real view producer, including retained data after an unsuccessful read.

### Lax::Odd paths retained

The view keeps the input map. A wrong scalar kind, or an integer outside i64 in a count, stays
available unchanged. Missing nullable fields decode as null. The number type retains the original
integer or float. The affected getters are

- StatusSnapshot enabled, observe_only, watcher_running, upgrade_pending, startup_enabled,
  pending, failure_unseen, unconfirmed_unseen.
- WatcherView running, ticking, last_tick_at, last_tick_ok, pid, started_at, awake_since,
  memory_peak, ended_at, memory_now.
- UsageReading read_at and UsageWindow used_percent, window_minutes, reset_at.
- PendingRow thread_enabled, attempt_limit, once_words, eligible_at, recovery_attempts, terminal,
  plus Record's existing ID, thread, turn, state and generic scalar accessors. The listing spells
  its count recovery_attempts, so callers should use that getter.
- TraySnapshot enabled, waiting, running, held, unmatched, next_at, blocked, failure_unseen,
  unconfirmed_unseen. The power_armed getter borrows the action text when present.

Borrowed text, array and map getters return None for an unexpected kind. The original object is
still available. Usage windows iterate object entries. No stored value or host input was normalized.

### Mutation checks

Five independent changes each failed the named test, then the exact bytes were restored.

| Change | Test |
|---|---|
| Omit the missing conversation text check | r7_bridge_order absent_and_explicit_null_go_to_their_own_operations |
| Count bytes for MAX_LINE | r7_bridge_order the_first_bad_field_decides_the_refusal |
| Bypass the plug | r7_bridge_order only_unknown_text_with_an_object_argument_reaches_the_plug |
| Return invalid params for an unknown method | r7_mcp_order validation_precedes_notification_then_params_then_method_lookup |
| Respond to notifications | r7_mcp_order validation_precedes_notification_then_params_then_method_lookup |

### Next part

Less than 35 minutes remained at R7-03. Start at R7-04. Keep the watcher probe and Run key read,
status plug order, optional key positions and in-place usage replacement. The server also has
`mcp/server/snapshot.rs`. The dashboard puts its three fallible parts after status.
R7-05 should feed the real popup result through the readiness pair test, including the retained
rows case. NeverRead requires the host's read flag. Diagnostic probes stay serial. The C# event
bytes must not move. The watcher source and timing anchors, pins, baselines and lock files are untouched.

### Final Rust checks

`cargo test --locked -j 2 --no-fail-fast -p car-control -p car-surface -p car-watcher` in src/rust
reported 237 passed, 7 failed, 1 ignored. Only the same seven tests failed before and after.
The ignored launch_detached child is started by its parent. No R7 test was skipped.

| Target | Failed tests |
|---|---|
| car-control acting | a_scratch_home_asks_a_watcher_mutex_of_its_own, the_watcher_asking_on_its_own_thread_is_running |
| car-control review_bridge | a_junction_at_config_is_refused_by_ensure_and_by_the_store |
| car-watcher lib | api::tests::a_refused_start_says_what_pythons_oserror_says |
| car-watcher popup_own_thread | the_popup_drawn_on_the_thread_holding_the_watcher_mutex_says_it_runs, the_watchers_own_probe_on_the_holding_thread_says_it_runs |
| car-watcher stop_windows | a_stop_ends_the_watcher_whenever_the_host_asks_it |

Fmt and all-target clippy with warnings denied passed on these crates, as did advanced
`cargo check --locked --all-targets`. The read-only harness ratchet passed.
Counts in TypeError, Raised, Py<, unsafe order were 5/110/10/0 for control, 12/44/124/0 for surface
and 10/99/121/17 for watcher. The server is now 667 lines. Integration can remove its old
735-line entry in tests/data/rust_long_files.json. This change leaves all pins alone.

The final structure and panic run passed all 81 tests. For an additional check, a temporary
inspection in the development harness compared each successful popup view and tray snapshot
with the value and wire encoding returned by its new reader. The harness source was restored
byte for byte immediately after building. With that probe, rediff_r7 ran the ModelDiff, TrayDiff
and ViewDiff classes of diffs_surface_popup. All three passed, including 523 scripts with 6,909
steps, 509 snapshots and 645 popup view cases across 22 languages. There were 450 intended cases,
0 DIFFER and 0 STALE. No expectation or golden changed.

### Integration

The time limit allowed focused comparisons. Run the full 18 families with
`python -X utf8 tests/rustdiff/rediff_r7.py` in integration, and repeat the seven baseline failures
where named object checks, junctions and the launch test can run under the normal CI policy.
No claim is made about the full edition audit, full product lanes, live Windows or the days run.
The next part owns the status and listing producers and the tray and popup model changes.

The normal harness rebuilt after removing the probe. test_consumer_fields, test_wire_types and
test_bridge_encoding passed 22 tests. Groundwork and the five advanced placement tests passed.
An additional 68 tests across test_no_console_windows, test_tag_amendments and test_core_ledger
had two failures. StdlibTests.test_diagnostics_says_what_platform_would_have_said saw None versus
an empty platform.machine() with no PROCESSOR_ARCHITECTURE. BranchTests.test_every_amendment_was_made_by_the_commits_it_names
could not create Git's temporary object directory for the remerge log. A retry using scratch
objects timed out at 125 seconds. Repeat both on CI. Neither test or its inputs were edited.
