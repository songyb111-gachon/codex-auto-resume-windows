"""Setup interruption and retry boundaries. Only lifted functions and scratch homes."""
import os
from pathlib import Path
import sqlite3
import sys
import tempfile
import unittest
from contextlib import closing

_TESTS = Path(__file__).resolve().parent
if str(_TESTS) not in sys.path:
    sys.path.insert(0, str(_TESTS))

import test_installer_v0623_audit as audit
import test_rev_bootstrap as pick

INSTALL = _TESTS.parent / "src/setup/rust/install.ps1"
BOOT = _TESTS.parent / "scripts/bootstrap.ps1"
script = INSTALL.read_text(encoding="utf-8")
bootstrap = BOOT.read_text(encoding="utf-8")


@unittest.skipUnless(os.name == "nt", "Windows PowerShell")
class Scratch(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.home = self.root / "home"
        self.config = self.home / "config"
        self.config.mkdir(parents=True)
        self.db = self.config / "state.sqlite"
        pick.installation(self.home, "0.6.29")

    def run_body(self, source, body, expected=0, **env):
        pre = r"""
$OwnedHome = $InstallHome = $installHome = $env:USERPROFILE
$AppDir = Join-Path $OwnedHome 'app'
$RunDir = Join-Path $OwnedHome 'runtime'
$PickRecord = $PickRecordName = '.codex-auto-resume-pick.json'
$PickUninstallerName = '.codex-auto-resume-pick-uninstaller.ps1'
$RemovalNote = '.codex-auto-resume-removing'
$OwnerMarker = '.owned-by-codex-auto-resume'
$watcherCode = 1
$calls = Join-Path $OwnedHome 'calls.txt'
"""
        code, output = audit.run_ps(pre + pick.pick_restore.STAND_IN + body, script=source,
                                    USERPROFILE=str(self.home), LOCALAPPDATA=str(self.root / "local"),
                                    CODEX_HOME=str(self.root / "codex"), **env)
        self.assertEqual(code, expected, output)
        return output


class Pick(Scratch):
    save = """Save-PickRecord -Home_ $OwnedHome -Installed '0.6.29' -WasStopped $false -Before @{} -KeptCopy 'absent'
"""
    backup = "state.v5-backup-20261225T120000Z.sqlite"

    def prepare(self):
        with closing(sqlite3.connect(self.db)) as db:
            db.executescript("""
                PRAGMA user_version=5;
                CREATE TABLE settings(enabled INTEGER);
                INSERT INTO settings VALUES (1);
                CREATE TABLE interruptions(state TEXT);
                INSERT INTO interruptions VALUES ('waiting');
            """)
            self.run_body(BOOT, self.save)
            db.execute("VACUUM INTO ?", (str(self.config / self.backup),))
            db.executescript("BEGIN IMMEDIATE; PRAGMA user_version=3; COMMIT;")

    def check(self, sql, after, wanted):
        self.prepare()
        if sql:
            with closing(sqlite3.connect(self.db)) as db, db:
                db.execute(sql)
        if after == "installer":
            said = self.run_body(INSTALL, "Restore-PickedState -Root $OwnedHome -Installed '0.6.29'")
        elif after == "restart":
            said = self.run_body(BOOT, "Resume-InterruptedPick -Home_ $OwnedHome")
        else:
            # The copy by the name Find-NewStateBackup gives it, which is not a short 8.3 spelling's.
            said = self.run_body(BOOT, r"""
$copy = (Get-ChildItem -LiteralPath (Join-Path $OwnedHome 'config') -Filter '%s').FullName
Restore-AfterFailedPick -Home_ $OwnedHome -Installed '0.6.29' -Converted 'converted 1 0 0 0 0' -KeptCopy '' -Backup $copy
""" % self.backup)
        with closing(sqlite3.connect(self.db)) as db:
            actual = db.execute("SELECT enabled, state FROM settings, interruptions").fetchone()
            self.assertEqual(actual, wanted, said)
            self.assertEqual(db.execute("PRAGMA user_version").fetchone()[0], 3 if sql else 5, said)

    def test_pause_after_conversion(self):
        self.check("UPDATE settings SET enabled=0", "failure", (0, "waiting"))

    def test_cancel_after_conversion(self):
        self.check("UPDATE interruptions SET state='cancelled'", "restart", (1, "cancelled"))

    def test_pause_before_archive_repair(self):
        self.check("UPDATE settings SET enabled=0", "installer", (0, "waiting"))

    def test_untouched(self):
        self.check("", "failure", (1, "waiting"))

    def test_record_not_published(self):
        got = self.run_body(BOOT, "function Move-Item { throw 'held' }\ntry {\n" + self.save +
                            " 'continued' } catch { 'stopped' }")
        self.assertIn("stopped", got)
        self.assertFalse((self.home / pick.RECORD).exists())


def region(source, start, end):
    at = source.index(start)
    return source[at:source.index(end, at)]


class Install(Scratch):
    prelude = r"""
$edition = 'standard'
$Core = Join-Path $AppDir 'bin\codex-auto-resume.exe'
$advancedLeft = $fromPython = $SkipStartup = $script:SignInAnswered = $false
$SignInLeftName = 'sign-in-left.txt'
$Payload = $OwnedHome
$pendingPath = Join-Path $OwnedHome '.codex-auto-resume-installing'
$installTag = Join-Path $AppDir '.codex-auto-resume-installing'
function Get-OwnedWatcherProcess { return ,@() }
function Remove-LeftLauncher {}
function Remove-SignInLeft {}
function Remove-OwnedItem { param($path) [IO.File]::Delete($path); return $true }
"""
    decision = region(script, "    $upgrade = Test-Path -LiteralPath $AppDir", "    # Sweep up copies")
    args = region(script, "    $setupArgs = @('setup')", "    # 2 means everything was done")

    def test_health_check_cut(self):
        success = region(script, "    # The new setup has run:", "    foreach ($name in @($PickRecord,")
        got = self.run_body(INSTALL, self.prelude + """
Save-PendingInstall -From first -Running $false -Version ''
$upgrade = $false
""" + success + self.decision + self.args + r"""
# Paused and signed out of startup while the installer was gone, as cmd_setup sees it.
$enabled = $registered = $false
if ($setupArgs -notcontains '--keep-state') {
    $enabled = $true
    if ($setupArgs -notcontains '--no-startup') { $registered = $true }
}
Write-Output "$enabled $registered"
""")
        self.assertIn("False False", got)

    def test_watcher_before_pick(self):
        got = self.run_body(INSTALL, self.prelude + """
foreach ($stopped in @($false, $true)) {
    [IO.File]::WriteAllText((Join-Path $OwnedHome $PickRecord),
        (ConvertTo-Json @{ installed='0.6.29'; stopped=$stopped; before=@() }))
""" + self.decision + self.args + """
    Write-Output ($setupArgs -join ' ')
    Complete-InstallRecord
}
""")
        self.assertEqual(got.splitlines(), ["setup --keep-state", "setup --keep-state --watcher-was-stopped"])

    def test_missing_runtime_before_copy_commit(self):
        check = region(script, "        # Keep this inside the existing copy rollback", "        # Every file is in place:")
        got = self.run_body(INSTALL, r"""
function Write-MissingWatcherFile {}
$bin = [IO.Directory]::CreateDirectory((Join-Path $AppDir 'bin')).FullName
foreach ($name in 'CodexAutoResume.exe','car_core.dll','codex-auto-resume.exe') {
    [IO.File]::WriteAllText((Join-Path $bin $name), 'ok')
}
$null = [IO.Directory]::CreateDirectory((Join-Path $AppDir 'src\codex_auto_resume'))
foreach ($missingName in 'pythonw.exe','python.exe','none') {
    foreach ($name in 'pythonw.exe','python.exe') {
        $path = Join-Path $RunDir $name
        if ($missingName -eq $name) { [IO.File]::Delete($path) }
        else { [IO.File]::WriteAllText($path, 'ok') }
    }
    try {
""" + check + """
        'commit'
    } catch { 'rollback' }
}
""")
        self.assertEqual(got.splitlines(), ["rollback", "rollback", "commit"])

    def test_newer_core_without_compatibility_program(self):
        (self.home / "runtime/python.exe").unlink()
        (self.home / "app/bin").mkdir()
        (self.home / "app/bin/codex-auto-resume.exe").touch()
        got = self.run_body(BOOT, """
$installed = Get-InstalledVersion $OwnedHome
$current = '0.6.27'
if ($installed) { $current = $installed }
Compare-ProductVersion -Left $current -Right '0.6.28'
""")
        self.assertEqual(got.strip(), "1")

    def test_removed_during_download(self):
        got = self.run_body(BOOT, """
[IO.File]::Delete((Join-Path $AppDir '.codex-plugin/plugin.json'))
if (Get-ReplacedMeanwhile $OwnedHome '0.6.27' standard '0.6.28' standard) { 'stop' } else { 'go' }
""")
        self.assertEqual(got.strip(), "stop")

    def test_changed_after_handover(self):
        hand = region(bootstrap, "        $mode = 'install'", "        Step ('Handing over")
        check = region(script, "$edition = Get-Edition -Src (Join-Path $Payload", "$script:SetupClaim = Get-SetupClaim")
        self.run_body(BOOT, self.prelude + """
$unpacked = $OwnedHome
$foundVersion = '0.6.27'
$targetEdition = $foundEdition = 'standard'
$Force = $Pick = $NoStartup = $DeleteSavedAccounts = $false
$Update = $true
$plan = @{ Verdict='same' }
""" + hand)
        for after in ("same", "removed", "newer", "other edition"):
            with self.subTest(after):
                pick.installation(self.home, "0.6.27")
                if after == "removed":
                    (self.home / "app/.codex-plugin/plugin.json").unlink()
                elif after == "newer":
                    pick.installation(self.home, "0.6.29")
                elif after == "other edition":
                    pick.installation(self.home, "0.6.27", "advanced")
                got = self.run_body(INSTALL, self.prelude + """
$Payload = Join-Path $OwnedHome 'payload'
""" + check + "'passed'", expected=int(after != "same"))
                self.assertEqual("passed" in got, after == "same")

    def test_wait_includes_stop(self):
        for source, stop in [(script, "$null = Invoke-InstalledEngine @('stop')"),
                             (bootstrap, "$null = @(& $core 'stop' 2>$null)")]:
            with self.subTest(stop):
                at = source.index(stop)
                loop = source[at:source.index("Start-Sleep", at)]
                self.assertIn("[Diagnostics.Stopwatch]::StartNew()", source[at-160:at])
                self.assertNotIn("Get-Date", loop)
                self.assertNotIn("StartNew()", loop)

    def test_slow_stop_and_clock_set_back(self):
        install = region(script, "        # The version installed now stops its own:", "        if ((Get-OwnedWatcherProcess).Count -gt 0)")
        older = region(bootstrap, "    if ($LASTEXITCODE -eq 1) { return 'not-running' }", "\n}")
        for chunk in (install, older):
            with self.subTest(chunk=chunk[:60]):
                # Stand in for the two clocks, the running core and its ten-second stop request.
                chunk = chunk.replace("[Diagnostics.Stopwatch]::StartNew()", "(Start-Clock)")
                got = self.run_body(INSTALL, """
$global:LASTEXITCODE = 0
$script:elapsed = 0
$script:timer = $null
function Start-Clock { $script:timer = [pscustomobject]@{ElapsedMilliseconds=0}; return $script:timer }
function Get-Date { return [datetime]::Today.AddMilliseconds(-$script:elapsed) }
function Start-Sleep {
    param([int]$Milliseconds)
    $script:elapsed += $Milliseconds
    if ($script:timer) { $script:timer.ElapsedMilliseconds += $Milliseconds }
    if ($script:elapsed -gt 70000) { throw 'wall clock' }
}
function Get-OwnedWatcherProcess { return ,@(1) }
function Invoke-InstalledEngine { if ($args[0] -eq 'stop') { Start-Sleep -Milliseconds 10000 } }
$core = 'Invoke-InstalledEngine'
$WaitSeconds = 60
& {
""" + chunk + """
}
Write-Output $script:elapsed
""")
                self.assertEqual(got.splitlines()[-1], "60000")


class Removal(Scratch):
    # The tail is the same one a kept script runs from Settings after the verifier has answered.
    prelude = r"""
$script:CodexTimedOut = $false
$script:CodexWaitSeconds = 0
$CodexListSeconds = 9
$MarketplaceName = 'market'
$PluginName = 'plugin'
$ChosenRuntimes = Join-Path $OwnedHome 'runtimes'
$Core = Join-Path $AppDir 'bin\codex-auto-resume.exe'
$Python = Join-Path $RunDir 'python.exe'
$PluginCacheRoot = Join-Path $OwnedHome 'plugins'
$keptScript = Join-Path $OwnedHome 'uninstall\install.ps1'
$listed = Join-Path $OwnedHome 'listed'
$Purge = $env:CASE -eq 'held'
function Get-CodexCli { return 'fixture' }
function Get-OwnedMcpProcess { return ,@() }
function Remove-HomeLocks {}
function Progress {}
function Read-UninstallEntry {
    param($Name)
    if ($Name -eq 'CodexAutoResume' -and [IO.File]::Exists($listed)) {
        return @{ InstallLocation=$OwnedHome; UninstallString=('powershell.exe -File "' + $keptScript + '"') }
    }
}
function Remove-UninstallEntry {
    if ($env:CASE -eq 'registry') { throw 'held key' }
    [IO.File]::Delete($listed)
}
function Invoke-Codex {
    param($Exe, $Arguments)
    $call = $Arguments -join ' '
    Write-Host "$call wait=$script:CodexWaitSeconds"
    if ($call -eq 'plugin list --json') {
        return @{ Code=0; Out=(ConvertTo-Json -Depth 5 @{installed=@(@{
            name='plugin'; marketplaceName='market'; source=@{path=$AppDir}
        })}) }
    }
    if ($call -eq 'plugin marketplace list --json') {
        switch ($env:CASE) {
            'timeout' { return @{ Code=$null; TimedOut=$true; Out=$null } }
            'error' { return @{ Code=1; Out='' } }
            'empty' { return @{ Code=0; Out='' } }
            'bad' { return @{ Code=0; Out='{' } }
            'shape' { return @{ Code=0; Out='{"marketplaces":null}' } }
            'missing' { return @{ Code=0; Out='{"marketplaces":[]}' } }
        }
        return @{ Code=0; Out=(ConvertTo-Json -Depth 4 @{marketplaces=@(@{name='market';root=$AppDir})}) }
    }
    return @{ Code=0; Out='' }
}
"""
    tail = region(script, "    } else {\n        Fail 'The uninstaller could not start.", "\n}\n\n# ---").split("    }\n", 1)[1]

    def setUp(self):
        super().setUp()
        self.chain = ["listed", "CodexAutoResumeSettings.exe", "uninstall/install.ps1", ".owned-by-codex-auto-resume"]
        for name in self.chain + ["app/bin/codex-auto-resume.exe", "config/.owned-by-codex-auto-resume"]:
            path = self.home / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("fixture", encoding="ascii")
        self.db.touch()

    def remove(self, case, code):
        return self.run_body(INSTALL, self.prelude + self.tail, expected=code, CASE=case)

    def retry(self):
        for name in self.chain:
            self.assertTrue((self.home / name).is_file(), name)
        self.remove("missing", 0)
        for name in self.chain:
            self.assertFalse((self.home / name).exists(), name)

    def test_all_followups_have_a_deadline(self):
        got = self.remove("ok", 0)
        self.assertIn("plugin remove plugin@market wait=9", got)
        self.assertIn("plugin marketplace list --json wait=9", got)
        self.assertIn("plugin marketplace remove market wait=9", got)

    def test_marketplace_no_answer(self):
        for case in ("timeout", "error", "empty", "bad", "shape"):
            with self.subTest(case):
                self.remove(case, 1)
                self.assertTrue((self.home / "app/bin/codex-auto-resume.exe").is_file())
        self.retry()

    def test_entry_removal_failure(self):
        self.remove("registry", 1)
        self.retry()

    def test_purge_cannot_remove_database(self):
        with self.db.open("rb"):
            self.remove("held", 1)
        for name in self.chain + ["app/bin/codex-auto-resume.exe", "config/.owned-by-codex-auto-resume"]:
            self.assertTrue((self.home / name).is_file(), name)
        self.remove("held", 0)
        self.assertFalse(self.db.exists())
        self.assertFalse((self.home / "listed").exists())

    def test_plugin_failure_after_purge_and_a_later_reinstall(self):
        # The core has removed the state and Run. Codex answers with an error before
        # the program files go. The later installation supersedes the removal in turn.
        pending = self.home / ".codex-auto-resume-installing"
        pending.write_text("standard running on 0.6.28", encoding="ascii")
        self.db.unlink()
        self.run_body(INSTALL, self.prelude + "$Purge = $true\n" + self.tail, expected=1, CASE="error")
        self.assertFalse(pending.exists())
        self.assertEqual((self.home / ".codex-auto-resume-removing").read_text(encoding="utf-8").strip(), "purge")
        got = self.run_body(INSTALL, Install.prelude + Install.decision + Install.args +
                            "Write-Output ($setupArgs -join ' ')\n")
        self.assertEqual(got.strip(), "setup")
        self.assertTrue(pending.read_text(encoding="utf-8").startswith("first "))
        self.assertFalse((self.home / ".codex-auto-resume-removing").exists())

    def test_reinstall_after_older_update_and_removal_preserves_sign_in(self):
        pending = self.home / ".codex-auto-resume-installing"
        pending.write_text("standard running on 0.6.28", encoding="ascii")
        (self.home / "app" / pending.name).touch()
        (self.config / "sign-in-left.txt").write_text("on", encoding="ascii")
        self.remove("error", 1)
        got = self.run_body(INSTALL, Install.prelude + Install.decision + Install.args +
                            "Write-Output ($setupArgs -join ' ')\n")
        self.assertEqual(got.strip(), "setup")
