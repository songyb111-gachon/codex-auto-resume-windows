# The core ledger's 85 differences, reviewed one by one

The merged core ledger (`tests/rustdiff/coreproxy/CORE-LEDGER`, explained in `tests/rustdiff/coreproxy/ledger.py`
`DIFFERS` and `settings_ledger.py` `DIFFERS`; commit 8a34abaf6) counts 85 test outcomes that pass on the v0.6.26 Python
reference and not on the Rust core reached through the core proxy. They are 64 distinct test ids: 21 of them run in both
the standard and the advanced lane (test_store 3, test_downgrade 2, test_single_rules 3, test_state_readable_from 1,
test_plug_points 12), so they count twice. The ledger calls every one a "limit" of the proxy. This review checks that
claim against the code: for each id, what differs, the reference and Rust code involved, any Rust test that holds the same
behaviour, and a verdict.

Verdicts:
- **INTENDED** - a maintainer decision already recorded covers it (named: DECISIONS.md is `outputs/plans/v0627-rust/DECISIONS.md`,
  `tests/tag_amendments.json`, `tests/rustdiff/intended.json`, the standards).
- **TEST-ONLY** - the test pins a Python detail (a patched private function or constant, object identity, a Python type
  JSON cannot carry); the behaviour the test is about is held by the Rust code (named).
- **PORT-BUG** - something a person or Codex could notice behaves differently from v0.6.26 (the scenario given).

Reviewed 2026-12-08 on car-v0627-diff85 (dev a4550f83f); no code changed. Rows count as the ledger counts them
("x2" = both editions).

## Summary

| Group | Ids | Rows | Verdict |
|---|---|---|---|
| A. The test skips itself on the Rust lane; a Rust twin holds the check | 24 | 29 | INTENDED |
| B. The test replaces or traces the reference store's own connection | 7 | 14 | TEST-ONLY |
| C. Settings: a patched Python function or constant, identity, a tuple | 17 | 17 | TEST-ONLY |
| D. Codex, platform, surface: a patched Python internal or a Python-only type | 8 | 9 | TEST-ONLY |
| E. The test's Control carries a Python plug the proxy cannot hand to Rust | 8 | 16 | TEST-ONLY |
| **Total** | **64** | **85** | **no PORT-BUG found** |

Each row of B-E was traced to the Rust code that does the same as the reference. The ids where no Rust-side test pinned
the behaviour at first each have a Rust twin now (2026-12-08, "Gaps, closed" at the end), each shown red against a
mutation of the code it guards.

## A. Skipped on the Rust lane, each with its Rust twin (24 ids, 29 rows) - INTENDED

Each test carries `if os.environ.get("CODEX_AR_CORE") == "rust": self.skipTest(...)`, an amendment of class W-d in
`tests/tag_amendments.json` ("coverage dropped: each dropped check has a Rust twin"), made under the maintainer's decisions of
2026-11-29 (DECISIONS.md "Gate check 2 and the tag's edited tests", Q1: every check a W-d edit drops gets a Rust twin),
2026-12-01 ~11:45 ("Gate check 2's PATCH/LEDGER rows go on the amendment list") and 2026-12-01 ~19:35 ("Two maintainer
answers": rows whose honest amendment would drop a check get Rust twins). A skip is not a pass, so the ledger counts each
as a difference; the behaviour is proven on the Rust side by the twin named in the skip, and every twin below exists and
names the Python test it stands for. The only part not held by any twin is test_single_rules Utf8's refusal checks (a
stream without `reconfigure`, a ValueError/OSError from it): Rust has no Python stream that can lack or refuse it, recorded
as such in the twin's header (seat heldfix, RETIRED candidate) - nothing a person or Codex can meet.

| # | Test id (tests/…) | Skip at | Reference code | Rust code / twin | Verdict |
|---|---|---|---|---|---|
| A1 | test_cli.CliTests.test_switching_a_conversation_off_tells_the_editions_plug_and_switching_it_on_does_not | test_cli.py:224 | src/codex_auto_resume/commands/records.py:44 `cmd_disable` | src/rust/crates/car-bin/tests/twin_cancel_told_off.rs:41 | INTENDED (W-d, twin) |
| A2 | test_cli.CliTests.test_logs_command_and_rotation_setup | test_cli.py:287 | commands/records.py:125 `cmd_logs` | car-bin/tests/twin_cli.rs:263 `the_command_lines_log_is_the_rotating_one` | INTENDED (W-d, twin) |
| A3 | test_cli.CliTests.test_the_watcher_loop_reads_only_this_tests_codex_home | test_cli.py:321 | commands/watcher.py:13 `cmd_run` | twin_cli.rs:313; car-bin/src/cli.rs:798 `cmd_run` | INTENDED (W-d, twin) |
| A4 | test_cli.CliTests.test_a_power_stop_from_a_toast_writes_the_stop_and_raises_the_stopped_toast | test_cli.py:352 | commands/watcher.py:46 `cmd_activate` | twin_cli.rs:387 | INTENDED (W-d, twin) |
| A5 | test_cli.UninstallSafetyTests.test_an_uninstall_that_keeps_the_state_says_which_edition_it_took_away (skipped only for the edition not running) | test_cli.py:604 | commands/install.py:157 `cmd_uninstall` | car-bin/src/cli.rs:1815 `cmd_uninstall`; twin_cli.rs | INTENDED (W-d, twin) |
| A6 | test_cli.UninstallSafetyTests.test_uninstall_aborts_when_watcher_state_is_unknown | test_cli.py:624 | install.py:157 | twin_cli.rs:138 | INTENDED (W-d, twin) |
| A7 | test_cli.UninstallSafetyTests.test_an_aborted_uninstall_removes_no_registration_either | test_cli.py:649 | install.py:157 | twin_cli.rs:138 | INTENDED (W-d, twin) |
| A8 | test_cli.UninstallSafetyTests.test_uninstall_keeps_a_notification_identity_that_is_not_ours | test_cli.py:678 | install.py:157; startup.py:218 | twin_cli.rs:217 | INTENDED (W-d, twin) |
| A9 | test_cli.UninstallSafetyTests.test_uninstall_removes_a_notification_identity_that_is_ours | test_cli.py:697 | install.py:157; startup.py:312 | twin_cli.rs:217 | INTENDED (W-d, twin) |
| A10 | test_cli.StartupTests.test_registered_command_always_pins_the_effective_home | test_cli.py:858 | commands/install.py:21 `cmd_install`; startup.py:424 | twin_cli.rs:51 | INTENDED (W-d, twin) |
| A11 | test_cli.StartupTests.test_cli_install_startup_registers_once | test_cli.py:884 | install.py:21; startup.py:424 | twin_cli.rs:51 | INTENDED (W-d, twin) |
| A12 | test_continuation.WatcherSendsTheConfiguredMessageTests.test_a_failure_building_the_text_falls_back_and_is_logged | test_continuation.py:361 | continuation.py:535 `for_settings`, :367 `build` | car-engine/tests/twin_continuation.rs:23, :58 | INTENDED (W-d, twin) |
| A13 | test_continuation.WatcherSendsTheConfiguredMessageTests.test_the_text_is_decided_before_anything_is_claimed | test_continuation.py:376 | continuation.py:535 | twin_continuation.rs:23 | INTENDED (W-d, twin) |
| A14 | test_control.BridgeTests.test_a_dashboard_part_that_fails_costs_only_that_part | test_control.py:677 | controlcli.py:445-450 (`<part>_error`) | car-control/tests/twin_control_dashboard.rs:98, :117 | INTENDED (W-d, twin) |
| A15 | test_control.StartWatcherTests.test_the_bridge_exposes_it | test_control.py:1078 | control/watcher.py:302 `start_watcher` | car-control/tests/twin_bridge_start_watcher.rs:14 (skip text names rust_watcher.rs, which also exists) | INTENDED (W-d, twin) |
| A16 | test_downgrade.ConvertedStateUnderTheInstallLockTests.test_a_notifications_cancel_and_the_commands_under_the_lock_upgrade_nothing (x2) | test_downgrade.py:896 | commands/install.py:313 `cmd_downgrade_state`; store/downgrade.py:42 | car-bin/tests/twin_downgrade.rs:103 | INTENDED (W-d, twin) |
| A17 | test_downgrade.ConvertedStateUnderTheInstallLockTests.test_the_installers_own_setup_switches_through_the_older_store_and_its_watcher_upgrades (x2) | test_downgrade.py:927 | install.py:313, :365; store/legacy.py:24 | twin_downgrade.rs:167 | INTENDED (W-d, twin) |
| A18 | test_edition.EditionFromTests.test_in_the_standard_edition_the_change_is_noted_and_nothing_is_done | test_edition.py:824 | commands/install.py:100 `_edition_changed` | car-bin/src/cli.rs:1636 `edition_changed`; car-bin/tests/twin_edition_from.rs:152 | INTENDED (W-d, twin) |
| A19 | test_edition.EditionFromTests.test_the_new_editions_plug_is_told_which_edition_it_replaced | test_edition.py:835 | install.py:100 | twin_edition_from.rs:152 (step "told which edition it replaced, once") | INTENDED (W-d, twin) |
| A20 | test_edition.EditionFromTests.test_a_package_that_cannot_be_loaded_refuses_the_change | test_edition.py:865 | install.py:100 | twin_edition_from.rs:152 (`damaged`, :68) | INTENDED (W-d, twin) |
| A21 | test_edition.EditionFromTests.test_a_plug_that_fails_to_set_itself_up_fails_the_install | test_edition.py:874 | install.py:100 | twin_edition_from.rs:152 (`failing`, :64) | INTENDED (W-d, twin) |
| A22 | test_single_rules.InstalledHomeTests.test_the_bridge_and_the_mcp_server_find_the_same_home (x2) | test_single_rules.py:416 | config.py:76 `installed_home` | car-bin/tests/twin_installed_home.rs:64 | INTENDED (W-d, twin) |
| A23 | test_single_rules.Utf8Tests.test_the_mcp_server_states_it_on_both_streams_and_tolerates_only_a_missing_method (x2) | test_single_rules.py:461 | controlcli.py:140 `_use_utf8`; mcp/server.py:530 `main` | car-control/tests/twin_utf8_streams.rs:27, :48 (UTF-8 out, "\n" line ends, CRLF input read as its line) | INTENDED (W-d, twin; the refusal sub-checks have no Rust counterpart, see above) |
| A24 | test_plug_points.MovedTests.test_null_is_never_told (x2) | test_plug_points.py:1716 | engine/announce.py:63-74 `moved` | car-engine/tests/twin_null_never_told.rs:29 | INTENDED (W-d, twin) |

The settings seat's ledger explains these rows with one generic sentence ("the Rust-core lane's own skip of this test");
the ids and twins above are what that sentence stands for.

## B. The reference store's own connection, replaced or traced (7 ids, 14 rows) - TEST-ONLY

The proxy's Store answers from car-store's connection inside car-harness; the `_connection` a test can touch is a side
connection of its own, so a crash injected there, or a trace laid on it, never meets the Rust store. Every write in
car-store goes through `begin` (src/rust/crates/car-store/src/session.rs:418-443: ROLLBACK on error, an unwind guard on
panic).

| # | Test id | What the test does | Reference code | Rust code holding the behaviour | Rust-side proof | Verdict |
|---|---|---|---|---|---|---|
| B1 | test_store.CrashInjectionTests.test_T19_register_with_a_parent_is_all_or_nothing (x2) | a crashing `_connection` (test_store.py:763) | store register (one transaction) | car-store/src/records.rs:98-241: row, parent lookup, the owner's `recovery_turn_id` link (:312) and the "detected" event in one `BEGIN IMMEDIATE` (`Store::transaction`, session.rs:248) | src/rust/crates/car-store/tests/twin_crash_injection.rs `a_register_with_a_parent_is_all_or_nothing` | TEST-ONLY |
| B2 | test_store.CrashInjectionTests.test_T19_reserve_is_all_or_nothing (x2) | same | store/claims.py reserve | car-store/src/claims.rs:374-566 `reserve_ledgered` in `self.transaction` (:387): gates, `state='submitting'`, the "claim" event | src/rust/crates/car-store/tests/twin_crash_injection.rs `a_reserve_is_all_or_nothing` | TEST-ONLY |
| B3 | test_store.MigrationTests.test_T19_T37_a_crash_during_migration_leaves_the_old_schema_or_the_new (x2) | patches `store.sqlite3.connect` to count and crash (test_store.py:1649, 1662) | store/session.py `_open` | session.rs:157-179: `migrate` (migrations.rs:278, no BEGIN/COMMIT of its own, every `user_version` in the same transaction) runs inside `begin(.., "BEGIN IMMEDIATE")`: the old schema or the newest, never a stop between | src/rust/crates/car-store/tests/twin_crash_injection.rs `a_crash_during_migration_leaves_the_old_schema_or_the_new` | TEST-ONLY |
| B4 | test_state_readable_from.MarkTests.test_a_mark_written_in_a_transaction_goes_with_it (x2) | `Store._read_settings` raises after the mark (test_state_readable_from.py:144); asserts `application_id` stays 0 | store/session.py `_open` | session.rs:194-197: `write_mark` (schema.rs:81) then `read_settings(connection)?` in the same `begin` body; a failure rolls the mark back | src/rust/crates/car-store/tests/twin_crash_injection.rs `a_mark_written_in_the_openings_transaction_goes_with_it` | TEST-ONLY |
| B5 | test_plug_points.LedgerTests.test_a_ledger_attaches_no_file_the_connection_has_already (x2) | reads `PRAGMA database_list` on `_connection` (test_plug_points.py:1111) | store/ledger.py authorizer | car-store/src/ledger.rs:60-109 `authorize` (ATTACH arm :80), :130 `attachable`, :143 `same_file`: a file already attached under any spelling, a hard link, a bound or computed name, a `file:` URI refused; DETACH denied. The test's own `done == []` does run against this authorizer (car-harness coreproxy_store.rs:21-24); only its last read of `_connection` cannot | the passing part of the same test | TEST-ONLY |
| B6 | test_plug_points.LedgerTests.test_the_standard_editions_claim_runs_no_statement_it_did_not_run (x2) | `set_trace_callback` on `_connection` (test_plug_points.py:1261) | store/claims.py | claims.rs:432-441 asks the ledger only when `plugged && ledger`; ledger.rs:225 is the only `SAVEPOINT claim_ledger`; NULL gives `plugged: false` (car-engine dispatch.rs:583, routes.rs:193) | src/rust/crates/car-store/tests/twin_crash_injection.rs `the_standard_editions_claim_never_asks_a_ledger`; car-engine/tests/twin_standard_edition_asks_nothing.rs `every_claim_is_plugged_only_where_the_plug_is_not_null` | TEST-ONLY |
| B7 | test_plug_points.TickTests.test_the_standard_edition_reads_no_consent_for_an_outcome_it_asks_nobody_about (x2) | traces `_connection`, counts `thread_enabled` (test_plug_points.py:1346) | engine/announce.py:59-61 | car-engine/src/announce.rs:84-89: `!self.plug.is_null()` is checked before `self.allowed(row)?` (options.rs:384), the reference's short-circuit order: NULL reads no consent | car-engine/tests/twin_standard_edition_asks_nothing.rs `null_reads_no_consent_for_an_outcome` (source order) | TEST-ONLY |

## C. Settings: a patched Python function or constant, identity, a tuple (17 ids, 17 rows) - TEST-ONLY

| # | Test id | What the test patches | Reference code | Rust code holding the behaviour | Rust-side proof | Verdict |
|---|---|---|---|---|---|---|
| C1 | test_settings_unreadable.ReadTests.test_a_held_file_is_unreadable_and_never_the_defaults | `pathlib.Path.read_text` raises: a file held by another process (test_settings_unreadable.py:54) | settings.py:600-617 `read` | car-policy/src/settings/mod.rs:833-889 `read`: the open goes through car-machine/src/pyfile.rs:28 (Python's share mode); pyfile.rs maps Windows errors 5/32/33 to PermissionError; any error but NotFound is `Unreadable{transient: true}`, never the defaults | tests/rustdiff/diffs_settings_files.py:115 `locked` (a real CreateFileW handle, share mode 0: settingsdiff.py:66-72, car-harness/src/policy.rs:270-276) through read/load/update/save on both sides | TEST-ONLY |
| C2 | test_settings_unreadable.ReadTests.test_a_save_never_writes_the_defaults_over_a_file_it_could_not_read | same | settings.py update | mod.rs:990 `update` calls `kept(path)?` (:899) before writing: a held file refuses and writes nothing; the words (mod.rs:462-476) are the reference's | diffs_settings_files.py `locked`; car-policy/tests/review5_replace.rs:48 | TEST-ONLY |
| C3 | test_settings_unreadable.ReadTests.test_no_file_is_the_defaults_and_load_keeps_its_fallback | only its last assertion: after saving observe_only=True, `load` must give the defaults while `read_text` is patched | settings.py `load` | mod.rs:892 `load` turns Unreadable into the defaults; NotFound is the defaults (the first assertion holds on Rust) | diffs_settings_files.py `locked` | TEST-ONLY |
| C4 | test_settings_unreadable.LoopTests.test_the_watcher_waits_quietly_for_a_good_read | same patch | engine settings reload | car-watcher/src/app.rs:330-340 `read_settings` says "could not be read (reason)" once, keeps the settings in force, re-reads next tick; app.rs:601 and watchloop.rs:826-830 write no state and no adapter-failure line before a good read | tests/rustdiff/diffs_watcher_reload.py:199 | TEST-ONLY |
| C5 | test_settings_edit_unreadable.ConversationMessageTests.test_a_held_file_refuses_and_keeps_every_other_conversations_message | `read_text` held (test_settings_edit_unreadable.py:65) | control/policy.py:50 | car-control/src/layer.rs:119 `stored_settings` (uses `kept`, refuses `request_failed`), :416 `set_conversation_message` | diffs_settings_files.py `locked` | TEST-ONLY |
| C6 | test_settings_edit_unreadable.ConversationMessageTests.test_taking_one_away_on_a_held_file_takes_nothing_else_away | same (:76) | control/policy.py:50 | layer.rs:416, :119 | as C5 | TEST-ONLY |
| C7 | test_settings_edit_unreadable.DismissedHomeTests.test_not_now_on_a_held_file_keeps_the_folders_set_aside_before | same | control/policy.py:156-171 | car-control/src/homefind.rs:265 `dismiss_home_suggestion` through `stored_settings` | as C5 | TEST-ONLY |
| C8 | test_settings_edit_unreadable.ProjectRuleTests.test_always_on_a_held_file_keeps_both_lists | same | control project rule | car-control/src/actions.rs:688 `set_project_rule` (a view read, then the stored read, as the reference) | as C5 | TEST-ONLY |
| C9 | test_settings_edit_unreadable.StoredSettingsTests.test_the_view_still_shows_the_defaults_for_a_held_file | same (:147) | control get_settings | layer.rs:111 `get_settings` uses `load`: the view shows the defaults | as C5 | TEST-ONLY |
| C10 | test_settings_size.BoundTests.test_a_save_past_the_bound_is_refused_and_writes_nothing | `settings.MAX_SETTINGS_BYTES` = 4096 (test_settings_size.py:159) | settings.py:33 (4 MiB), :641 | mod.rs:47 `MAX_SETTINGS_BYTES = 4 * 1024 * 1024`; mod.rs:969-975 refuses with the same words before any temp file exists (src/gui/SoftTheme.cs:35 agrees) | car-policy/tests/twin_settings_bound.rs (the bound and the window's; checked before the temporary file - source order) | TEST-ONLY |
| C11 | test_cli.ConfinementTests.test_settings_temp_is_unique_and_errors_are_wrapped | `config.os.replace` raises OSError (test_cli.py:438) | settings.py:653-659; config.py:513-520 | mod.rs:925-958 `temporary_named` (random `settings.<x>.json.tmp`, `create_new`); mod.rs:979-985 removes the temp, refuses "cannot save settings"; car-policy/src/settings/config.rs:47, :62-65 wraps it as ConfigError | car-policy/tests/review5_replace.rs:48; diffs_settings_files.py `locked`/`readonly` list the folder after | TEST-ONLY |
| C12 | test_home_suggestions.ControlTests.test_add_goes_through_the_one_add_path_and_is_then_not_offered | `homefind.looks`, `homefind.app_homes`, `userenv.codex_home` (test_home_suggestions.py:259-262) | homefind.py; control/policy.py:156-171 | car-control/src/homefind.rs:130 `found`, :165 `candidates` (leaves out the default, the added - by key and by folder identity - and the dismissed), :236 `home_suggestion`; Rust's seams are `Host::installed/app_homes/account_codex_home` (host.rs:170-175, :675-687) | tests/rustdiff/diffs_bridge_commands.py:209 (installed and checkout); diffs_covhost.py:201-285 | TEST-ONLY |
| C13 | test_home_suggestions.ControlTests.test_the_bridge_offers_it_and_adds_nothing | same | same | homefind.rs:236, read-only `{on, path, full}` | diffs_bridge_commands.py:209 | TEST-ONLY |
| C14 | test_home_suggestions.ControlTests.test_three_added_it_says_so_and_a_fourth_is_refused | same | homes.py MAX_EXTRA | homefind.rs:236 (`full` at `homes::MAX_EXTRA`); `update_settings` -> `strict_homes` refuses a fourth | car-control/tests/twin_homes_full.rs `three_added_it_says_so_and_a_fourth_is_refused` | TEST-ONLY |
| C15 | test_managed.ClampTests.test_with_no_key_the_settings_are_the_ones_read | `assertIs`: object identity (test_managed.py:133) | managed.py clamp | car-policy/src/settings/managed.rs:269 `clamp` returns an equal clone | tests/rustdiff/diffs_settings_policy.py (clamp) | TEST-ONLY |
| C16 | test_managed.ParseTests.test_a_malformed_value_is_ignored | one case hands a list `[1, 4]` where the registry reader gives a tuple (test_managed.py:83); the proxy refuses it | managed.py:138-168 | managed.rs:99 `pair`, :111 `unreadable`, :170-226 `parse`: wrong type, length, a string for a DWORD, out of range all ignored; the registry reader never makes a list | diffs_settings_policy.py (malformed shapes) | TEST-ONLY |
| C17 | test_settings.DescribeTests.test_describes_every_field_exactly_once | its last assertion empties NOT_YET_OFFERED, ROW_ACTION_FIELDS, DASHBOARD_ONLY (test_settings.py:239, 244) | settings.py ~682-702 | car-policy/src/settings/mod.rs:53-55 from vocab_gen.rs:31-33, generated from the reference (`start_with_codex`; the three row-action fields; `codex_homes`, `home_suggestions`, `home_suggestions_dismissed`, `notice_click`); schema.rs:58-64 `describe` lists every other field once | tests/rustdiff/diffs_settings_values.py:127 | TEST-ONLY |

## D. Codex, platform, surface: a patched Python internal or a Python-only type (8 ids, 9 rows) - TEST-ONLY

| # | Test id | What the test patches | Reference code | Rust code holding the behaviour | Rust-side proof | Verdict |
|---|---|---|---|---|---|---|
| D1 | test_source.LocalSourceTests.test_a_deleted_file_is_nothing_to_project_and_one_that_cannot_be_stated_is_unknown | `Path.stat` raises PermissionError (test_source.py:764) | codex/history.py:668-675: FileNotFoundError skips, any other OSError is unknown | car-codex/src/source.rs:2050-2055: NotFound skips, any other metadata error returns `unknown()` - the same; on the Rust lane the real file is stated, so it answers history True | car-codex/tests/twin_stat_unknown.rs (source: NotFound skips, any other failure is unknown) | TEST-ONLY |
| D2 | test_checkup.VerdictTests.test_it_asks_the_watchers_own_rule | `values.OWN_THREAD_SOURCES` = {'user'} (test_checkup.py:82) | codex/values.py:30, :42-52 | car-codex/src/values.rs:19 (the same three: "user", "chatgpt_handoff", None), :55-76 `taken_thread_source` | tests/test_eligibility.py reads the constant | TEST-ONLY |
| D3 | test_domain_vectors.InterruptionIdTests.test_detection_gives_each_failure_its_recorded_id | `codex.values.epoch` widened past 2000-2100 (test_domain_vectors.py:94) | domain/states.py:138-166; codex/values.py:89-90 | car-machine/src/domain/states.rs:17, :76-90; car-codex/src/values.rs:103-106: the same window (946684800..=4102444800); zero, negative, subnormal times give None as the unpatched reference | states.rs `epochs` (:139); car-codex/tests/readers.rs:166-196 | TEST-ONLY |
| D4 | test_single_rules.EpochTests.test_codex_history_accepts_2000_to_2100 (x2) | an int subclass `Stamp` the reference's `exact=True` refuses (test_single_rules.py:506) | domain/states.py:158-166 | states.rs:76-90: every plain value the test lists is answered alike; Rust has no int subclass, and Codex's values come from JSON or SQLite as plain numbers | states.rs `epochs` | TEST-ONLY |
| D5 | test_power_action.DocumentTests.test_anything_else_is_refused | `carried` as a tuple (test_power_action.py:123) | poweraction.py:125-166 (`isinstance(carried, list)`, :164) | car-policy/src/settings/poweraction.rs:137-198 `armed_ok`, :200-253: every other case the test lists is refused; the document only ever comes from JSON (the reference round-trips it itself, control/poweraction.py:126, :183) | tests/rustdiff/diffs_settings_policy.py:157-159 | TEST-ONLY |
| D6 | test_tray_cards.AppWiringTests.test_with_the_card_hosted_a_notice_goes_to_the_card_and_raises_no_toast | `notify._local_time` = "14:05" for its expected notice (test_tray_cards.py:100) | notifier.py deliver; notify.py:155 | car-surface/src/notifier.rs:756-778 `deliver` (card hosted, no sound, presence allows: the card, no toast); car-watcher/src/app.rs:990-1039; the time shown is the real local clock, as the unpatched reference's | car-watcher/src/notices.rs:273; car-surface/src/notice_inbox.rs:108; diffs_surface_notify.py (`_local_time`, 22 languages) | TEST-ONLY |
| D7 | test_notice_stay.SettingTests.test_it_is_offered_in_the_dashboard_alone | registers a kind in the test's own Python process (test_notice_stay.py:137) | notice_kinds.py; advanced plug.py:171-199 | car-policy/src/settings/notice_kinds.rs:91 `REGISTERED`, :119 `register`; schema.rs:97-121 (group "windows"); car-control/src/mcp/tools.rs:23-29, :278 (Codex is not offered "windows"); the advanced edition registers its nine kinds - the same nine as plug.py:171-184 - at src/advanced/rust/crates/car-adv/src/plug.rs:31-96, from `plug::create` (:385) | diffs_settings_values.py:213, :233-235 | TEST-ONLY |
| D8 | test_notice_stay.SettingTests.test_a_save_where_an_edition_s_kind_has_no_box_keeps_it | same (test_notice_stay.py:158) | control/policy.py:72, :131-143 | car-control/src/layer.rs:159, :211-247 `keep_unlisted_kinds`: an id no listed kind owns survives a save from the standard Dashboard | car-control/tests/twin_kept_kinds.rs `a_save_where_an_editions_kind_has_no_box_keeps_it` | TEST-ONLY |

## E. The test's Control carries a Python plug (8 ids, 16 rows) - TEST-ONLY

The tests build a Control with a plug of their own (`Asked`, tests/test_plug_points.py). The proxy's SettingsMixin forward
(tests/rustdiff/coreproxy/settings.py:459) refuses such a Control: car-control cannot ask a plug that answers in Python,
and a forward never falls back to the reference. In the product the plug is Rust (car-policy's `Plug` trait; car-adv's
plug in the advanced edition), and car-control asks it as the reference does:

| # | Test id (all x2) | Reference code | Rust code holding the behaviour | Rust-side proof | Verdict |
|---|---|---|---|---|---|
| E1 | test_plug_points.StartRouteTests.test_a_decline_with_the_setting_off_asks_only_for_a_route | control/codexstart.py:256-376 | car-control/src/codexstart.rs:306-316 `decide_for_codex`: setting off asks `start_route` once; DEFER -> "off" / "off (held: word)"; NULL's answer is DEFER | car-control/tests/twin_start_route.rs `a_decline_with_the_setting_off_asks_only_for_a_route` | TEST-ONLY |
| E2 | test_plug_points.StartRouteTests.test_a_named_route_is_carried_out_outside_the_job | same | codexstart.rs:331-341, :389-413 `start_through_route`: the stable launcher's `run` line (car-platform startup.rs:87), "started through WMI pid N"; core never launches inside the job | car-control/tests/twin_start_route.rs `a_named_route_is_carried_out_outside_the_job` | TEST-ONLY |
| E3 | test_plug_points.StartRouteTests.test_a_route_is_not_taken_while_an_installation_is_in_progress | same | codexstart.rs:325 and again :390, before `route.start` | car-control/tests/twin_start_route.rs `a_route_is_not_taken_while_an_installation_is_in_progress` | TEST-ONLY |
| E4 | test_plug_points.StartRouteTests.test_a_route_that_refuses_records_the_code_and_starts_nothing | same | codexstart.rs:421-426: "not started: WMI refused (21)"; a `pid` of true counts as 1, as Python's bool | car-control/tests/twin_start_route.rs `a_route_that_refuses_records_the_code_and_starts_nothing` | TEST-ONLY |
| E5 | test_plug_points.StartRouteTests.test_a_start_core_makes_itself_with_the_setting_on_asks_nothing | same | codexstart.rs:306 (`if !setting_on`), :350: setting on and no job, core launches itself and asks nothing | car-control/tests/twin_start_route.rs `a_start_core_makes_itself_with_the_setting_on_asks_nothing` | TEST-ONLY |
| E6 | test_plug_points.StartRouteTests.test_the_refusal_stands_when_the_plug_names_no_route | same | codexstart.rs:331-339; car-policy/src/plug/mod.rs:636 `Guarded::start_route` -> `Answer<Box<dyn StartRoute>>`: anything but a route is DEFER, so "not started: this Codex ends what its plugins start" and nothing launched. The test's bogus answers (`"wmi"`, `3`, `object()`) cannot be written in Rust's type | car-control/tests/twin_start_route.rs `the_refusal_stands_when_the_plug_names_no_route` | TEST-ONLY |
| E7 | test_plug_points.SurfaceTests.test_a_bridge_command_of_the_plugs_own_is_answered_by_it_and_by_nothing_else | controlcli.py:557-573 | car-control/src/bridge.rs:309-328 `plugged`, :355-371 `known`: the bridge's own commands never reach the plug; an unknown one reaches a non-NULL plug as `Surface::Bridge` `{command, argument}`, only an `Is` object answers `{"ok": true, "result": ..}`, else "unknown command"; car-adv/src/surfaces.rs:345 | car-control/tests/twin_plug_surfaces.rs `a_bridge_command_of_the_plugs_own_is_answered_by_it_and_by_nothing_else` | TEST-ONLY |
| E8 | test_plug_points.SurfaceTests.test_the_diagnostics_bundle_redacts_what_a_plug_adds | diagnostics.py:292-294, `_redacted` | car-control/src/diagnostics.rs:253-275 `Redactor::redacted`, :637-641: the plug's `Surface::Diagnostics` answer is redacted (paths `<path>`, addresses `<email>`, numbers kept) under `EXTRA`; car-adv surfaces.rs:324 | car-control/tests/twin_plug_surfaces.rs `the_diagnostics_bundle_redacts_what_a_plug_adds` | TEST-ONLY |

## Verdict

None of the 85 is a PORT-BUG: no scenario was found in which a person or Codex meets a behaviour v0.6.26 did not have.
29 rows are INTENDED (maintainer decisions of 2026-11-29 and 2026-12-01: W-d amendments, each with its Rust twin); 56 are
TEST-ONLY (the test pins a Python internal, an object identity or a Python-only type, and the Rust code named does the
same thing). The ledger's word "limit" holds for every row.

## Gaps, closed (2026-12-08)

The rows above whose behaviour rested on reading the port alone each have a Rust test now, named in the table's proof
cell, with a header naming the Python test it twins. Each was shown to fail against a deliberate mutation of the code it
guards, the mutation then reverted (`git apply -R`; the tree clean after each):

| Rows | Test | Mutation that turned it red |
|---|---|---|
| B1-B4 | car-store twin_crash_injection.rs (a trigger whose body fails, added while the store is open, cuts the write at 5 points) | `begin` commits instead of rolling back (all four red); and one each: a COMMIT between the register's row and its event (B1), between the claim's UPDATE and its event (B2), after `add_schema_5` (B3), after `write_mark` (B4) |
| B6 | twin_crash_injection.rs `the_standard_editions_claim_never_asks_a_ledger`; car-engine twin_standard_edition_asks_nothing.rs | `&& options.plugged` dropped from the claim's ledger condition; `plugged: true` in dispatch.rs, `\|\| true` in routes.rs |
| B7 | car-engine twin_standard_edition_asks_nothing.rs | `self.allowed(row)?` moved before `!self.plug.is_null()` in announce.rs |
| C10 | car-policy twin_settings_bound.rs | a temporary file made before the bound is checked; the bound set to 8 MiB |
| C14 | car-control twin_homes_full.rs | homefind.rs `full` at `>` not `>=`; homes.rs's count check at `MAX_EXTRA + 1` |
| D1 | car-codex twin_stat_unknown.rs | a metadata failure other than NotFound skips the conversation; `unknown` answers history True |
| D8 | car-control twin_kept_kinds.rs | `keep_unlisted_kinds` keeps nothing (`if true`) |
| E1-E6 | car-control twin_start_route.rs | `if !setting_on` as `if false` (E1) and `if true` (E5, E6); `if job_ends` as `if false` (E2, E4, E6); a pid must pass 99,999 (E2); the refusal's code not read (E4); the second install look removed from `start_through_route` (E3) |
| E7, E8 | car-control twin_plug_surfaces.rs | `settings` dropped from the bridge's own commands (E7); the plug's addition put in unredacted (E8) |

Still held on source rather than behaviour, and why: B7 (the engine is built only behind its store, source and backend
seams, and a NULL-plug engine reaching an outcome needs the whole recovery world - held as twin_null_never_told.rs holds
P14), C10 (no value `coerce` keeps reaches 4 MiB, and car-policy has no test hook for its bound; none was added), D1
(`activity` calls std's `metadata` with no seam, and no file on this PC makes it fail other than NotFound once
confinement has let the path through: std opens with no access asked, and lists the folder on a sharing violation).
The engine half of B6 is held on source for B7's reason; its store half is behaviour.

Stale comments fixed: src/rust/crates/car-store/src/claims.rs:9-14 (the claim ledger IS ported: `reserve_ledgered`,
ledger.rs) and src/rust/crates/car-engine/src/seam.rs:35 (car-store asks P11 for a plugged claim).

How this was checked: the 64 ids and their reasons from ledger.py `DIFFERS` and settings_ledger.py `DIFFERS`; each Rust
twin's file and its naming of the Python test (grep); each B-E row read in the test, the reference and the Rust code
(spot checks repeated by hand: pyfile.rs's error mapping, `MAX_SETTINGS_BYTES`, source.rs:2050-2055 against history.py:
668-675, session.rs's `begin` around `migrate`/`write_mark`/`read_settings`, announce.rs:84-89). No test was run.
