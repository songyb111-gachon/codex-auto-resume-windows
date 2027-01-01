"""Setup retry regressions using only the existing scratch scripts and stand-ins."""
import sqlite3
from contextlib import closing

import test_setup_hunt as hunt
from test_setup_hunt import INSTALL, BOOT, region, script, bootstrap


class Confirmation(hunt.Scratch):
    def test_only_the_confirmed_installation_can_be_removed(self):
        check = region(script, "if ($Uninstall) {\n    # Nothing is deleted", "    $verifier = $PayloadCore")
        for change in ("same", "edition", "data", "purge", "app", "version"):
            with self.subTest(change):
                got = self.run_body(INSTALL, r"""
$Purge = $Uninstall = $true
$stamp = (Get-Item -LiteralPath $AppDir).CreationTimeUtc.ToFileTimeUtc()
$root = (Get-Item -LiteralPath $OwnedHome).CreationTimeUtc.ToFileTimeUtc()
$edition = if ($env:CASE -eq 'edition') { 'advanced' } else { 'standard' }
$version = if ($env:CASE -eq 'version') { '0.6.25' } else { '0.6.29' }
$accounts = [int]($env:CASE -eq 'data')
$delete = [int]($env:CASE -ne 'purge')
if ($env:CASE -eq 'app') { $stamp++ }
$env:CODEX_AR_REMOVE_CONFIRM = "1-2-3|$root|$stamp|$edition|$version|$accounts|$delete"
""" + check + "'passed'\n}", expected=int(change != "same"), CASE=change)
                self.assertEqual("passed" in got, change == "same")

    def test_entry_failure_puts_back_the_pick_before_installing(self):
        gate = region(bootstrap, "        $entry = Remove-EntryBeforeOlder", "    Step 'Installing'")
        for case in ("failed", "held", "clear"):
            got = self.run_body(BOOT, r"""
$installed = '0.6.29'
$target = '0.6.10'
$converted = 'converted 1 0 0 0 0'
$pickSince = Get-Date
$pickKept = Join-Path $OwnedHome ($env:CASE + '.ps1')
$pickKeptCopy = $pickBackup = ''
$NoStartup = $pickWatcherStopped = $false
if ($env:CASE -eq 'held') { [IO.File]::WriteAllText($pickKept, 'held') }
function Remove-EntryBeforeOlder { if ($env:CASE -eq 'failed') { 'failed' } else { 'removed' } }
function Restore-AfterFailedPick { Write-Host 'put back'; 'restored' }
function Remove-PickRecord {}
if ($true) {
""" + gate + "'installer started'", expected=int(case != "clear"), CASE=case)
            self.assertEqual("installer started" in got, case == "clear")
            self.assertEqual("put back" in got, case != "clear")

    def test_unknown_inventory_preserves_both_registrations_for_retry(self):
        fixture = hunt.Removal()
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        original = fixture.prelude
        for inventory in ('[{"installed":[]}]',
                          '{"installed":[{"name":"plugin","marketplaceName":"market","source":{"path":"C:file"}}]}',
                          '{"installed":null}', '{"installed":{}}', '{"installed":[{}]}',
                          '{"installed":[{"name":"plugin","marketplaceName":"market","source":{}}]}',
                          '{"installed":[{"name":"plugin","marketplaceName":"market","source":{"path":""}}]}', '{'):
            with self.subTest(inventory):
                fixture.prelude = original.replace("if ($call -eq 'plugin list --json --marketplace market') {",
                    "if ($call -eq 'plugin list --json --marketplace market') { return @{Code=0;Out='" + inventory + "'};")
                output = fixture.remove("ok", 1)
                self.assertNotIn("plugin marketplace remove", output)
                for name in fixture.chain:
                    self.assertTrue((fixture.home / name).is_file())
        fixture.prelude = original
        fixture.retry()

    def test_refused_conversion_restarts_only_a_watcher_the_pick_stopped(self):
        refused = region(bootstrap, "            if ($converted -cnotlike 'converted *'", "            if ($converted -clike 'converted *')")
        for stopped in ("yes", "no"):
            got = self.run_body(BOOT, r"""
$ExitPickRefused = 8
$converted = 'failed'
$pickWatcherStopped = $env:CASE -eq 'yes'
$pickStopped = $true
$NoStartup = $false
function Start-CurrentWatcher { Write-Host 'started a watcher' }
function Remove-PickRecord { Write-Host 'retired' }
""" + refused, expected=8, CASE=stopped)
            self.assertIn("pick: refused state", got)
            self.assertIn("retired", got)
            self.assertEqual("started a watcher" in got, stopped == "no")

    def test_entry_failure_restores_the_database_from_this_pick(self):
        fixture = hunt.Pick()
        fixture.setUp()
        self.addCleanup(fixture.doCleanups)
        fixture.prepare()
        gate = region(bootstrap, "        $entry = Remove-EntryBeforeOlder", "    Step 'Installing'")
        output = fixture.run_body(BOOT, r"""
$installed = '0.6.29'
$target = '0.6.10'
$converted = 'converted 1 0 0 0 0'
$pickSince = Get-Date
$pickKeptCopy = ''
$pickKept = Join-Path $installHome 'uninstall\install.ps1'
$pickBackup = (Get-Item -LiteralPath (Join-Path $installHome $env:CAR_BACKUP)).FullName
$NoStartup = $pickWatcherStopped = $false
function Remove-EntryBeforeOlder { 'failed' }
if ($true) {
""" + gate + "'installer started'", expected=1, CAR_BACKUP="config/" + fixture.backup)
        self.assertNotIn("installer started", output)
        self.assertFalse((fixture.home / hunt.pick.RECORD).exists())
        with closing(sqlite3.connect(fixture.db)) as db:
            self.assertEqual(db.execute("PRAGMA user_version").fetchone(), (5,), output)
            self.assertEqual(db.execute("SELECT enabled, state FROM settings, interruptions").fetchone(),
                             (1, "waiting"))

    def test_the_stop_reply_can_prove_no_watcher_was_stopped(self):
        conversion = region(bootstrap, "            $pickStopped = $true", "            if ($converted -clike 'converted *')")
        for answer in ("no running watcher found", "stop requested; watcher exited"):
            got = self.run_body(BOOT, r"""
$pickWatcherStopped = $null
$NoStartup = $false
$ExitPickRefused = 8
function Test-CurrentWatcherStopped { return $null }
function Invoke-InstalledSetup { return @{Printed=@($env:ANSWER)} }
function Save-PickRecord {}
function Find-NewStateBackup { '' }
function Convert-StateForOlder { 'failed' }
function Start-CurrentWatcher { Write-Host 'started a watcher' }
function Remove-PickRecord {}
""" + conversion, expected=8, ANSWER=answer)
            self.assertIn("pick: refused state", got)
            self.assertEqual("started a watcher" in got, answer.startswith("stop requested"))
