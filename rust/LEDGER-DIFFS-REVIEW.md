# The core ledger's 85 differences, reviewed one by one

The merged core ledger (`tests/rustdiff/coreproxy/CORE-LEDGER`, explained in `tests/rustdiff/coreproxy/ledger.py`
`DIFFERS` and `settings_ledger.py` `DIFFERS`; commit 8a34abaf6) counts 85 test outcomes that pass on the v0.6.26 Python
reference and not on the Rust core reached through the core proxy. They are 64 distinct test ids: 21 of them run in both
the standard and the advanced lane (test_store 3, test_downgrade 2, test_single_rules 3, test_state_readable_from 1,
test_plug_points 12), so they count twice. The ledger calls every one a "limit" of the proxy. This review checks that
claim against the code: for each id, what differs, the reference and Rust code involved, any Rust test that holds the same
behaviour, and a verdict.

Verdicts:
- **INTENDED** - an owner decision already recorded covers it (named: DECISIONS.md is `outputs/plans/v0627-rust/DECISIONS.md`,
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

Each row of B-E was traced to the Rust code that does the same as the reference; the ids where no Rust-side test pins the
behaviour (it rests on reading the port) are listed under "Gaps" at the end - follow-ups, not differences.

## A. Skipped on the Rust lane, each with its Rust twin (24 ids, 29 rows) - INTENDED

Each test carries `if os.environ.get("CODEX_AR_CORE") == "rust": self.skipTest(...)`, an amendment of class W-d in
`tests/tag_amendments.json` ("coverage dropped: each dropped check has a Rust twin"), made under the owner's decisions of
2026-11-29 (DECISIONS.md "Gate check 2 and the tag's edited tests", Q1: every check a W-d edit drops gets a Rust twin),
2026-12-01 ~11:45 ("Gate check 2's PATCH/LEDGER rows go on the amendment list") and 2026-12-01 ~19:35 ("Two owner
answers": rows whose honest amendment would drop a check get Rust twins). A skip is not a pass, so the ledger counts each
as a difference; the behaviour is proven on the Rust side by the twin named in the skip, and every twin below exists and
names the Python test it stands for. The only part not held by any twin is test_single_rules Utf8's refusal checks (a
stream without `reconfigure`, a ValueError/OSError from it): Rust has no Python stream that can lack or refuse it, recorded
as such in the twin's header (seat heldfix, RETIRED candidate) - nothing a person or Codex can meet.

| # | Test id (tests/…) | Skip at | Reference code | Rust code / twin | Verdict |
|---|---|---|---|---|---|
| A1 | test_cli.CliTests.test_switching_a_conversation_off_tells_the_editions_plug_and_switching_it_on_does_not | test_cli.py:224 | src/codex_auto_resume/commands/records.py:44 `cmd_disable` | rust/crates/car-bin/tests/twin_cancel_told_off.rs:41 | INTENDED (W-d, twin) |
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
car-store goes through `begin` (rust/crates/car-store/src/session.rs:418-443: ROLLBACK on error, an unwind guard on
panic).

| # | Test id | What the test does | Reference code | Rust code holding the behaviour | Rust-side proof | Verdict |
|---|---|---|---|---|---|---|
| B1 | test_store.CrashInjectionTests.test_T19_register_with_a_parent_is_all_or_nothing (x2) | a crashing `_connection` (test_store.py:763) | store register (one transaction) | car-store/src/records.rs:98-241: row, parent lookup, the owner's `recovery_turn_id` link (:312) and the "detected" event in one `BEGIN IMMEDIATE` (`Store::transaction`, session.rs:248) | session.rs:507 `a_panic_in_a_body_rolls_back` (the primitive only) | TEST-ONLY |
| B2 | test_store.CrashInjectionTests.test_T19_reserve_is_all_or_nothing (x2) | same | store/claims.py reserve | car-store/src/claims.rs:374-566 `reserve_ledgered` in `self.transaction` (:387): gates, `state='submitting'`, the "claim" event | as B1 | TEST-ONLY |
| B3 | test_store.MigrationTests.test_T19_T37_a_crash_during_migration_leaves_the_old_schema_or_the_new (x2) | patches `store.sqlite3.connect` to count and crash (test_store.py:1649, 1662) | store/session.py `_open` | session.rs:157-179: `migrate` (migrations.rs:278, no BEGIN/COMMIT of its own, every `user_version` in the same transaction) runs inside `begin(.., "BEGIN IMMEDIATE")`: the old schema or the newest, never a stop between | none (structure) | TEST-ONLY |
| B4 | test_state_readable_from.MarkTests.test_a_mark_written_in_a_transaction_goes_with_it (x2) | `Store._read_settings` raises after the mark (test_state_readable_from.py:144); asserts `application_id` stays 0 | store/session.py `_open` | session.rs:194-197: `write_mark` (schema.rs:81) then `read_settings(connection)?` in the same `begin` body; a failure rolls the mark back | none (structure) | TEST-ONLY |
| B5 | test_plug_points.LedgerTests.test_a_ledger_attaches_no_file_the_connection_has_already (x2) | reads `PRAGMA database_list` on `_connection` (test_plug_points.py:1111) | store/ledger.py authorizer | car-store/src/ledger.rs:60-109 `authorize` (ATTACH arm :80), :130 `attachable`, :143 `same_file`: a file already attached under any spelling, a hard link, a bound or computed name, a `file:` URI refused; DETACH denied. The test's own `done == []` does run against this authorizer (car-harness coreproxy_store.rs:21-24); only its last read of `_connection` cannot | the passing part of the same test | TEST-ONLY |
| B6 | test_plug_points.LedgerTests.test_the_standard_editions_claim_runs_no_statement_it_did_not_run (x2) | `set_trace_callback` on `_connection` (test_plug_points.py:1261) | store/claims.py | claims.rs:432-441 asks the ledger only when `plugged && ledger`; ledger.rs:225 is the only `SAVEPOINT claim_ledger`; NULL gives `plugged: false` (car-engine dispatch.rs:583, routes.rs:193) | none | TEST-ONLY |
| B7 | test_plug_points.TickTests.test_the_standard_edition_reads_no_consent_for_an_outcome_it_asks_nobody_about (x2) | traces `_connection`, counts `thread_enabled` (test_plug_points.py:1346) | engine/announce.py:59-61 | car-engine/src/announce.rs:84-89: `!self.plug.is_null()` is checked before `self.allowed(row)?` (options.rs:384), the reference's short-circuit order: NULL reads no consent | none (twin_null_never_told.rs covers `moved`, not `outcome`) | TEST-ONLY |
