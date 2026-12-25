# W2c · Statistics, Diagnostics and maintenance

This is an unshipped car-window page set. All Rust paths below are relative to `src/rust/crates/car-window/src`. The shipped C# window, bridge contracts, catalog, advanced plug, build inputs and test manifests are unchanged.

## Source map

| C# source | Rust owner and observable behaviour | Deferred or obsolete |
| --- | --- | --- |
| DashboardPages.cs · BuildStatistics | statistics.rs, statistics/period.rs and statistics/rows.rs. The period combo precedes the two cards on the page ground. The same choice survives remounts. Seven days, thirty days and all time use the shared Data period coalescer. | The current View has no owner window for the W1 non-activating drop. The W1 Combo and DropList paint last inside the page. The field exposes its selected value and expansion. Separate UIA list items and drawing beyond the client area need shell support. |
| DashboardActions.cs · LoadStatistics and ApplyStatistics | statistics.rs reads the statistics result, preserves category order, sorts positive counts by descending count then ordinal label and uses the supplied groups. Three different states cover loading, failure and a successful empty result. | Data owns lazy reads, repeats and rejection of a superseded answer. No WinForms invoke or child rebuilding. |
| Dashboard.cs · OutcomeChart and GateList | statistics/chart.rs draws lifts before fills, uses the role colours, mirrors coordinates and glides only matching labels. Accessible name, description and read-only value include the current counts. compat/gates.rs uses two non-selectable lists, W1 chips, flat rows and hairlines. | Image is the available chart role. System.Drawing, the animation timer and row controls fall away. |
| DashboardPages.cs · BuildDiagnostics and DiagnosticsSteps | diagnostics.rs and diagnostics/health.rs mount Health, Tools and Compatibility in that order. Shared Fact and Wait handle the first snapshot, update and report waits. The ten buttons follow the C# sequence. | The shell owns mount and remount. The WinForms layout holds and iterator are unnecessary. |
| DashboardData.cs and DashboardActions.cs · Diagnostics | The snapshot supplies Health, optional current memory, peak, managed state, usage, upgrade and Codex notices. The separately read header status drives Start versus Stop. Three supplemental answers drive plugin, state folder and host lines. | An ordinary snapshot retains the shared header rules. Advanced auto-check, narrow try and goal fallback are not produced by the standard C# page. WindowPlug currently has no Diagnostics card hook. |
| DashboardCompat.cs | compat.rs and compat/ implement report age and replacement, the live override, four supplemental reads, one-shot button refresh, six-state ladder, local and reported counts, route, caveats, callouts, and translated refresh notices. | This C# file has no separate report dialog. DashboardOwnReport.cs and own_report.rs are assigned to W2e by STEP-W2A-2. The button delegates to Tools. No Diagnostics network access on opening. |
| DashboardMaintenance.cs | maintenance.rs and maintenance/ implement the native file question, existing-file refusal, logs folder, careful watcher stop, repair lock, check and update worker, check fact and offers, notes consent, install progress and watcher identity check. | The shared Windows picker supports a suggested name but lacks the JSON-only filter and the switch to suppress its own overwrite question. The page still refuses an existing file. |
| SetupStart.cs, InstallerFlow.cs and InstallerWindow.cs · update path only | maintenance/start.rs, worker.rs, answer.rs, notes.rs and progress.rs use the existing platform starter and PowerShell builder, UTF-8 pipe readers, Install mutex, progress lines, last-line parser and handover protocol. All starts in tests are stand-ins. | W4 owns the full installer window. W1 questions and Wait cover the download, notes, installation and results here. Installer log, step list, shortcut, exact setup refusal log, finish page and dashboard reopen still need W4 and the shell. |

## Bridge and local starts

The table lists page commands. A dash means the normal no-argument call. The long-lived bridge sends no argument field in that case, as C# does. The two empty-object fixtures for compatibility do not turn these reads into live checks. The shared shell owns strings, version, status timing and acknowledgements.

| Trigger | Calls in order | Repeat and reply |
| --- | --- | --- |
| Show Statistics | `statistics {"days":7}` initially, then `dashboard` if absent or at least two seconds old | The selected period survives page switches. A fresh selection sends only `statistics` with 7, 30 or `{}`. One superseded read is discarded. |
| Show Diagnostics | `plugin-copy` → `state-access` → `host-app` → `compatibility` → conditional `dashboard`, all – | Shared Data skips the four while compatibility is loading. F5 and the five-second tick put `dashboard` before the supplement for the selected page. |
| Start while stopped | `start-watcher` – once → `status` – | Shared prompts and the header start hold. |
| Confirm stop | `stop-watcher` – → `dashboard` – | Even after refusal. No call when dismissed. |
| Export | `diagnostics {"path":…}` | One native save question, one action. No action on cancel or an existing file. |
| Refresh data | `compat-refresh` – once | If busy on Install, skip that call. Without a returned view, reread the four supplements. Never run another live check for this answer. |
| Check or finish update with a compatibility line | Only for refreshed data, `compatibility {"live":true}` once, then the four ordinary supplements | The live view is retained until the report catches up, its reading changes or the live check reaches 4,500 seconds. No line means no compatibility read. |
| Successful install without handover | `status` – → `dashboard` – | Compare watcher PID and start time with the old dashboard. Handover and Later do not repeat the install. |
| Repair | Local core `setup --keep-state` → `dashboard` – | Keep the Install lock through the attempt. A 120-second timeout leaves the child running. |
| Logs, check, install | Explorer on logs, or the absolute Windows PowerShell via `pwsh::argv` and bootstrap.ps1 | CheckOnly has 120 seconds. Update or Version with AskFirst has 1,200 seconds, excluding the notes question. No tool or installer is started by the render job. |

The current page contract accepts no page-local worker completion effect. Maintenance uses deep-stack workers and drains their channels in Tick, Shown and the install modal. Check and repair disable this page's buttons. The shell cannot yet count those workers as globally busy or wake a hidden page. A completion while away waits for a return to Diagnostics. The shared Book does count bridge actions and dispatches their replies to their original page. Add a worker completion and busy effect for the shell before switching executables.

The four supplementary rereads use page-owned `Work::Read` calls. Data does not offer an effect to ask only for the four. Their answers supersede old Data entries until a new shared read. A concurrent external F5 is unaware of private requests. A shared supplement effect and read generation would remove the race. The five provisional Tool keys are `logs`, `demo`, `versions`, `detection-check` and `own-report`, each with null payload. W2e must agree the names and own the report window.

Only a validated preview reaches Version. The setup request is consumed once, requires consent and is constrained to the token's unpacked directory and the Update switches. The Rust reader refuses a malformed or duplicate request, a reparse point or an executable it cannot hold. C# can answer `no` or proceed without a hold. Returning `refused` instead prevents a second launcher from bypassing a refusal. A successful setup handover currently says to reopen using the catalog and does not launch another Dashboard. The shell needs a close and open-once path and coordination with an update already in progress. Exact C# window handover and setup failures are not proven by process descriptions.

## Ledger

The following are Rust test names in this crate. The ledger combines responsibilities from several seats. Cases below identify the part exercised here. A cross-seat dependency remains open until its owner closes it.

| TEST-LEDGER rows | Rust evidence or remaining responsibility |
| --- | --- |
| gui_outcome_chart 1–6, gui_v0623_motion 54 | `chart_uses_the_group_colour_rounded_ends_and_only_soft_lifts`, `recorded_facts_chart_groups_duration_and_spoken_value`, `only_the_same_rows_glide_and_only_to_new_ratios`. WIC ink and shape assertions use the C# frame's independent coordinates. |
| gui_v0626_optical 1–2, fields_off_card_owner 1–2, gui_skeleton 2 | `statistics_audit_all_catalogs_lights_designs_scales_and_waits`, `period_ignores_superseded_results_and_escape_keeps_the_selection`. The audit deliberately rejects a one-pixel wider requirement. |
| gui_first_switch_whole 2–6, gui_layout 26, 30, 36, 44, 71 | `opening_orders_and_lazy_settings`, `four_reads_in_order_no_live_check_and_no_pile_up` and the page audits cover mount, loading, fresh reads and reflow. Actual presentation order, scroll clipping and window transitions belong to the shell. |
| gui_v0611_tools 11, gui_diagnostics_watcher_button 1–8 | `start_uses_the_header_status_once_and_tools_keep_their_own_questions`, `stop_and_repair_cancel_accept_reread_and_refuse_inside`, `diagnostics_audit_all_catalogs_lights_designs_scales_and_changes`. The header light itself remains covered by W2a. |
| gui_v0617_diagnostics 1–7, diagnostics_v0617 1, memory_now 1, 3, gui_layout_codex_changed 1 | `the_host_and_state_folder_facts_explain_only_a_reported_problem`, `health_words_preserve_only_reported_facts` and Diagnostics audit. The real process capture and other pages are outside the page. |
| gui_compat 1–9, 24–31, 33 | `refresh_is_once_or_refused_before_a_call`, `four_reads_in_order_no_live_check_and_no_pile_up`, `live_ends_at_report_catchup_change_or_age`, `last_line_and_exit_code_agree_or_fail_closed`, `live_once_four_reads_then_offer_install_status_and_dashboard`. The lock is a stand-in. W2a owns dispatch on separate transports. |
| gui_compat 10–23, 32, 34–38, gui_compat_local 1, mcpui_compat 1 | `full_ladder_counts_route_notices_and_read_failures`, `reports_local_counts_and_route_do_not_grade_the_registry`, `compatibility_audit_all_catalogs_lights_designs_scales_and_longest_notices`. The panel and its tests stay unchanged. |
| gui_skeleton 4–5, 7–8 | Wait groups on the update fact and compatibility values. Diagnostics and Compatibility audits and the check and refresh tests cover loading and reply states. The spoken chart value is checked separately. A live screen reader during the waits still needs the shell. |
| gui_update 1, prerelease_offer 1, rule_copies 2, advanced_update_check_log 1 | `prerelease_is_strict_and_never_displaces_a_stable_offer`, `last_line_and_exit_code_agree_or_fail_closed`, `handover_exit_codes_and_watcher_identity_are_independent_of_the_version`, `maintenance_dialog_audit_questions_notes_notices_and_wait`. Advanced log output remains with its plug. |
| window_core 4, compat_bootstrap 1, installer 1, installer_progress_lines 13, installer_window 31–32, gui_setup_start 1, update_reopens_on_page 1, 3 | `no_real_start_only_the_allowed_switches_environment_and_one_handover`, `notes_are_readable_and_consumed_once`, `live_once_four_reads_then_offer_install_status_and_dashboard`. These cover process descriptions, page, counts, consent and handover rules. The real bootstrap, deadlines, refusal messages and installer lifecycle still need W4 integration. |
| DashboardMaintenance export and logs | `save_asks_once_and_never_overwrites`. No live file picker, Explorer or write. |
| dashboard_not_opened_twice 1–4, update_after_own_finish 1–3, 5, upgrade_handover 1–18 | Open for W2a and W4. This page has no authority to close the owner, answer a peer or launch a replacement on its behalf. |
| Other W2c-tagged rows about Overview, Pending, History, settings, the title, build or advanced-only pages | The shell, W2b, W2d, W2e and advanced seats retain these. This change does not close those ledger rows or retire any C# test. |

## Audit and integration

The matrix in statistics/audit.rs uses all 22 catalogs, Soft, Classic and Plain, Light, Dark and system contrast, five DPI factors from 1 to 2 and the shell's 100% and 150% text scales. That makes 1,980 rooms per pass. It mounts the real tree, uses DirectWrite and calls the shared car-ui checks. Statistics exercises first wait and loaded data, Diagnostics exercises the wait and the changed-Codex and policy case, Compatibility exercises the full legend and longest notice followed by absence. Maintenance builds stop, repair, update, preview, notes, wait and notice dialogs. A wrong combo width and a spurious maximise button prove the checks reject planted faults. No HWND or desktop is needed.

For the main session's merge into `tests/data/repeat_coverage.json` the new entry is

```json
{
  "rust-thread: src/rust/crates/car-window/src/maintenance/worker.rs | thread | try_spawn_deep": "excluded: each explicit repair or update starts a finite worker and pipe readers, each setup wait ends with its child, and no periodic task starts one"
}
```

All of these launches use the deep stack and catch panic at the thread boundary. The page timers are the existing shell Tick. There is no new repeating timer. The shared coverage file is deliberately left to the main session under W2c's file ownership rule.

## Offscreen reference comparison

The reference frame list assigns 8 to Statistics, 9 to Diagnostics and 15 to the bottom of Diagnostics. Sizes are 1,500 × 927. Counts cover the whole frame including chrome, DirectWrite and the page. Smaller counts do not establish parity. The shared executable examples only render to WIC and compare the supplied stills. Nothing here regenerates the C# or shipped pictures.

| Look | 8 | 9 | 15 |
| --- | ---: | ---: | ---: |
| ar-soft-light | 67200 | 162915 | 143543 |
| en-classic-light | 23111 | 97760 | 93047 |
| en-soft-dark | 54555 | 147953 | 151062 |
| en-soft-light | 71017 | 156361 | 156710 |
| ja-soft-light | 71183 | 165979 | 170810 |
| ko-plain-dark | 18297 | 91168 | 92538 |
| ko-soft-light | 65463 | 157478 | 153200 |
| ru-soft-light | 73434 | 171282 | 168182 |

Measured changes include the initial English Soft Statistics discrepancy falling from 156,872 to 71,017, the Classic card mark reducing frame 8 from 26,243 to 23,111, and the Russian legend correcting a 25-pixel list shift in frame 15, from 283,825 to 168,182. The Cyrillic break opportunities are confined to the painted label. Its spoken text remains untouched.

Remaining differences need review before adoption. On the English Soft pair the chart begins at x=1,018, at y=359, 401 and 443, and the facts' value origin differs by one pixel. The second Tools card starts at x=746 instead of 745. W1 rounds the two equal columns and the lift edges. On the scrolled page the shared host clips to y=209 through 900 instead of 200 through 926, cutting off the bottom of the last button at the initial position. The groove is at x=1,452 instead of 1,478 in LTR, reflected in RTL. This also changes the thumb length and clips the outside of Soft card shadows. The header, caption, tabs and Classic header mark are shared. The selected English tab is about 5–6 pixels left of C#. Text antialiasing, label widths, some wrapping (including one Japanese character), and W1 edge antialiasing remain visible. The counts include all these regions. No claim of one-pixel parity for every glyph or isolation of every blended pixel.

## Commands checked

- `cargo test --locked -j 2 -p car-window -- --test-threads=2` passed 79. The pre-existing `app::tests::hidden_main_installs_the_provider_and_names_caption_commands` was ignored for the GUI lock. After the Classic paint change, `cargo test --locked -j 2 -p car-window --lib -- pages::statistics:: pages::diagnostics:: compat:: --test-threads=2` passed all 15 affected tests including the three full matrices.
- `cargo test --locked -j 2 -p car-window --example dashboard_job` passed all three. Rebuilt dashboard_job and compared frames 8, 9 and 15 using window_jobs and the supplied against.py. Each job exited 0.
- `cargo clippy --locked -j 2 -p car-window --all-targets -- -D warnings`, `cargo fmt --all -- --check`, advanced `cargo check --locked -j 2 --all-targets` and `python -X utf8 src/rust/tools/check_groundwork.py` passed.
- `python -X utf8 -m unittest test_rust_structure test_rust_panic_boundaries test_rust_deep_threads test_repeat_coverage` ran 87 with one failure. Only `CoverageTests.test_everything_that_repeats_has_an_answer_and_every_answer_is_for_something` failed for the new worker. The original scanner's `problems(scan(), listed() | proposed_row, actions())` returned an empty list with the proposed row in memory. No shared list or test was modified.
- Tests used the prescribed engine and real-access guards, offline Cargo and a single test process. Git Bash is unavailable in this sandbox, so these were direct PowerShell runs. No live installation, watcher, file chooser, registry write, setup handover or actual timeout was exercised.
