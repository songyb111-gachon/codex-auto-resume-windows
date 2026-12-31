"""Setup interruption and retry boundaries. Only lifted functions and scratch homes."""
import json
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

    def test_a_file_hold_leaves_the_conversion_for_a_clean_retry(self):
        self.prepare()
        rollback = region(bootstrap, "    $restored = $null", "    exit $code\n} catch")
        hold = r"""
$state = Join-Path $OwnedHome 'config\state.sqlite'
$hold = [IO.File]::Open($state, 'Open', 'Read', 'Read')
$Pick = $RestartAfterCheck = $true
$code = 9
$installed = '0.6.29'
$converted = 'converted 1 0 0 0 0'
$pickSince = [datetime]::MinValue
$pickBackup = (Get-ChildItem -LiteralPath (Join-Path $OwnedHome 'config') -Filter 'state.v*').FullName
$pickKeptCopy = ''
$NoStartup = $pickWatcherStopped = $false
function Start-CurrentWatcher { Write-Host 'RESTARTED' }
function Start-WatcherAfterOlder { Write-Host 'RESTARTED' }
try {
"""
        for source, action in ((BOOT, rollback + "Write-Host $restored"),
                               (BOOT, "Resume-InterruptedPick -Home_ $OwnedHome"),
                               (INSTALL, "Restore-PickedState -Root $OwnedHome -Installed '0.6.29'")):
            out = self.run_body(source, hold + action + "\n} catch { Write-Host 'incomplete' } finally { $hold.Dispose() }")
            self.assertTrue((self.home / pick.RECORD).exists(), out)
            self.assertNotIn("RESTARTED", out)
            self.assertIn("incomplete", out)
        self.run_body(BOOT, "Resume-InterruptedPick -Home_ $OwnedHome")
        self.assertFalse((self.home / pick.RECORD).exists())
        with closing(sqlite3.connect(self.db)) as db:
            self.assertEqual(db.execute("PRAGMA user_version").fetchone()[0], 5)

    def test_pause_after_conversion(self):
        self.check("UPDATE settings SET enabled=0", "failure", (0, "waiting"))

    def test_cancel_after_conversion(self):
        self.check("UPDATE interruptions SET state='cancelled'", "restart", (1, "cancelled"))

    def test_pause_before_archive_repair(self):
        self.check("UPDATE settings SET enabled=0", "installer", (0, "waiting"))

    def test_untouched(self):
        self.check("", "failure", (1, "waiting"))

    # The installed version over a real database, for whichever command the lifted region gives it: a watcher runs until it is
    # asked to stop, writes its end as it does (watchloop `ended`), and only then can the state be converted, in one commit.
    ENGINE = r"""
import pathlib, sqlite3, sys
from contextlib import closing
home, answers, words = pathlib.Path(sys.argv[1]), sys.argv[2], sys.argv[3:]
runs, state = home / "runs", home / "config" / "state.sqlite"
def stop():
    if runs.exists():
        with closing(sqlite3.connect(state)) as db, db:
            db.execute("CREATE TABLE ended(at INTEGER)")
        runs.unlink()
        return "stop requested; watcher exited"
    return "no running watcher found"
if words[0] == "watcher-running":
    sys.exit(2 if answers.startswith("cannot say") else 0 if runs.exists() else 1)
if words[0] == "stop":
    print("stop requested; watcher still finishing" if answers.endswith("keeps running") else stop())
if words[0] == "downgrade-state":
    if answers == "keeps running":
        print("downgrade: watcher-running")
        sys.exit(3)
    stop()
    with closing(sqlite3.connect(state, isolation_level=None)) as db:
        db.execute("VACUUM INTO ?", (str(state.with_name("state.v5-backup-20261225T120000Z.sqlite")),))
        db.executescript("BEGIN IMMEDIATE; PRAGMA user_version=3; COMMIT;")
    print("downgrade: converted 1 0 0 0 0")
"""

    VOICE = "function Fail($m) { Write-Host $m }\nfunction Warn($m) { Write-Host $m }\n"

    def picked(self, answers, after, sql="", ran=True):
        """The pick's own region from its record to its converted state, then the way back `after` names."""
        with closing(sqlite3.connect(self.db)) as db:
            db.executescript("""
                PRAGMA user_version=5;
                CREATE TABLE settings(enabled INTEGER);
                INSERT INTO settings VALUES (1);
            """)
        if ran:
            (self.home / "runs").touch()
        engine = self.root / "engine.py"
        engine.write_text(self.ENGINE, encoding="utf-8")
        converting = region(bootstrap, "        # And written down where", "            if ($converted -ceq 'watcher-running')")
        got = self.run_body(BOOT, r"""
function Invoke-InstalledSetup {
    param([string]$Home_, [string[]]$Arguments, [switch]$Outside)
    if ($Arguments[0] -ceq 'setup') { return [pscustomobject]@{ Printed = @(); Code = 0 } }
    $printed = @(& $env:CAR_PYTHON $env:CAR_ENGINE $env:USERPROFILE $env:CAR_ANSWERS @Arguments)
    return [pscustomobject]@{ Printed = $printed; Code = $LASTEXITCODE }
}
$installed = '0.6.29'
$pickConvert = $true
$pickSchema = 3
$pickKeptCopy = 'absent'
$NoStartup = $false
$pickWatcherStopped = Test-CurrentWatcherStopped -Home_ $installHome
$whole = (Get-Command Stop-WatcherBeforeConversion).ScriptBlock
function Stop-WatcherBeforeConversion { param([string]$Home_) & $whole -Home_ $Home_ -WaitSeconds 1 }
""" + converting + "        }\nWrite-Output \"converted: $converted\"\n", CAR_PYTHON=sys.executable, CAR_ENGINE=str(engine),
                            CAR_ANSWERS=answers)
        if answers.endswith("keeps running"):
            return got
        self.assertIn("converted: converted 1 0 0 0 0", got)
        self.assertFalse((self.home / "runs").exists())
        if sql:
            with closing(sqlite3.connect(self.db)) as db, db:
                db.execute(sql)
        body = self.VOICE + ("Restore-PickedState -Root $OwnedHome -Installed '0.6.29'" if after == "installer" else
                "Resume-InterruptedPick -Home_ $OwnedHome")
        got += self.run_body(INSTALL if after == "installer" else BOOT, body)
        with closing(sqlite3.connect(self.db)) as db:
            return (db.execute("PRAGMA user_version").fetchone()[0],
                    db.execute("SELECT enabled FROM settings").fetchone()[0]), got

    def test_a_watcher_that_writes_its_end_does_not_keep_the_state_converted(self):
        for answers in ("says", "cannot say"):
            for after in ("installer", "restart"):
                for ran in (True, False):
                    with self.subTest(answers=answers, after=after, ran=ran):
                        for old in self.home.glob("config/state*"):
                            old.unlink()
                        found, got = self.picked(answers, after, ran=ran)
                        self.assertEqual(found, (5, 1), got)

    def test_a_watcher_that_does_not_stop_converts_nothing(self):
        """Asked, watched for its minute (a second here) and left running: the pick is refused as before."""
        for answers in ("keeps running", "cannot say, keeps running"):
            with self.subTest(answers):
                for old in self.home.glob("config/state*"):
                    old.unlink()
                got = self.picked(answers, "installer")
                self.assertIn("converted: watcher-running", got)
                self.assertEqual(list(self.config.glob("state.v*")), [])

    def test_a_pause_after_a_stopped_watchers_conversion_is_kept(self):
        for after in ("installer", "restart"):
            with self.subTest(after):
                for old in self.home.glob("config/state*"):
                    old.unlink()
                found, got = self.picked("says", after, "UPDATE settings SET enabled=0")
                self.assertEqual(found, (3, 0), got)
                self.assertIn("stays", got)

    def test_a_record_without_the_counter_is_refused_aloud(self):
        """v0.6.29-beta.2 and beta.3 wrote no `change`: whether anybody wrote since cannot be known, so the state is left,
        and the person is told where its copy is."""
        self.prepare()
        record = self.home / pick.RECORD
        held = json.loads(record.read_text(encoding="utf-8-sig"))
        del held["change"]
        record.write_text(json.dumps(held), encoding="utf-8")
        got = self.run_body(INSTALL, self.VOICE + "Restore-PickedState -Root $OwnedHome -Installed '0.6.29'")
        self.assertIn(self.backup, got.replace("\n", ""))
        with closing(sqlite3.connect(self.db)) as db:
            self.assertEqual(db.execute("PRAGMA user_version").fetchone()[0], 3)

    def test_record_not_published(self):
        got = self.run_body(BOOT, "function Move-Item { throw 'held' }\ntry {\n" + self.save +
                            " 'continued' } catch { 'stopped' }")
        self.assertIn("stopped", got)
        self.assertFalse((self.home / pick.RECORD).exists())


def region(source, start, end):
    at = source.index(start)
    return source[at:source.index(end, at)]


class Outgoing(Scratch):
    def reader(self):
        # Only a PowerShell stand-in can be started. The real installation lock is never opened.
        core = self.root / "car-v0629-lset2-check.ps1"
        core.write_text('Write-Host ($args -join " ")\nexit ([int]$env:CODE)\n', encoding="utf-8")
        check = region(bootstrap, "function Confirm-OlderReader", "function Remove-EntryBeforeOlder")
        check = check.replace(pick.older_route.REAL_LOCK, pick.ps("Local\\car-v0629-lset2-%d" % os.getpid()))
        self.assertNotIn("CodexAutoResume.Install", check)
        check = check.replace(r"Join-Path $Home_ 'app\bin\codex-auto-resume.exe'", pick.ps(core))
        gate = region(bootstrap, "    $script:RestartAfterCheck = $false", "    # The handover:")
        restart = region(bootstrap, "    if ((Test-Path variable:ReaderLock)", "    # The download is deleted")
        body = check + r"""
Set-StrictMode -Version 2
$NoStartup = $false
$foundVersion = '0.6.29'
$foundEdition = $targetEdition = 'standard'
$target = '0.6.28'
$Pick = $true
$ExitPickRefused = 15
function Test-CurrentWatcherStopped { return ($env:WAS -eq 'off') }
function Stop-WatcherBeforeConversion { Write-Host 'STOP'; return $true }
function Start-WatcherAfterOlder { Write-Host 'START' }
try {
""" + gate + "Write-Host 'REPLACE'\n} finally {\n" + restart + "}\n"
        return body

    def test_a_second_stop_probe_does_not_forget_a_running_watcher(self):
        body = self.reader().replace("function Test-CurrentWatcherStopped { return ($env:WAS -eq 'off') }",
                                     "$script:off = $env:WAS -eq 'off'\nfunction Test-CurrentWatcherStopped { $script:off }")
        body = body.replace("function Stop-WatcherBeforeConversion { Write-Host 'STOP'; return $true }", """
function Invoke-InstalledSetup { $script:off = $true; return @{Printed=@('stop requested; watcher exited')} }
function Start-CurrentWatcher { param([switch]$WasStopped) if (-not $WasStopped) { $script:off = $false; Write-Host 'START' } }
function Convert-StateForOlder { return $env:CONVERSION }
$work = $installHome
$pickConvert = $true; $pickSchema = 3
$installed = $foundVersion; $code = 9
""")
        converting = region(bootstrap, "        $pickSince = Get-Date", "    # The install lock on every other route")
        rollback = region(bootstrap, "    $restored = $null", "    exit $code\n} catch")
        body = body.replace("Write-Host 'REPLACE'", "if ($Pick) {\n" + converting + rollback)
        for was in ("on", "off"):
            for failed in ("conversion", "installer"):
                with self.subTest(was=was, failed=failed):
                    out = self.run_body(BOOT, body, 15 if failed == "conversion" else 0, WAS=was, CODE="0",
                                        CONVERSION="failed" if failed == "conversion" else "nothing")
                    self.assertEqual(out.count("START"), int(was == "on"), out)
                    self.assertFalse((self.home / ".codex-auto-resume-installing").exists(), out)

    def test_beta_four_cannot_release_a_legacy_save(self):
        pick.installation(self.home, "0.6.29", "advanced")
        body = self.reader().replace("= 'standard'", "= 'advanced'").replace("'0.6.28'", "'0.6.29-beta.4'")
        ledger = self.config / "advanced/advanced.sqlite"
        ledger.parent.mkdir()
        with closing(sqlite3.connect(ledger)) as db:
            db.executescript("""
                PRAGMA user_version=9;
                CREATE TABLE prompts(prompt_id, state, reason);
                CREATE TABLE options(capability, choice);
                INSERT INTO prompts VALUES (10, 'held', NULL);
            """)
            self.assertIn("refused state", self.run_body(BOOT, body, 15, WAS="off", CODE="2"))
            db.executescript("INSERT INTO options VALUES ('prompt_queue','placing:10');")
            self.assertIn("REPLACE", self.run_body(BOOT, body, WAS="off", CODE="2"))

    def test_released_beta_four_has_no_prepare_role(self):
        pick.installation(self.home, "0.6.29-beta.4")
        body = self.reader().replace("'0.6.29'", "'0.6.29-beta.4'")
        for stage in ("absent", "idle", "active"):
            if stage != "absent":
                with closing(sqlite3.connect(self.db)) as db, db:
                    if stage == "idle":
                        db.execute("CREATE TABLE interruptions(state,gate_eval,queue_id,submitted_at,detected_at)")
                        db.execute("INSERT INTO interruptions VALUES ('recovered',?,NULL,1,1)", ('{"words_hash":"digest"}',))
                    else:
                        db.execute("UPDATE interruptions SET state='queued'")
            active = stage == "active"
            out = self.run_body(BOOT, body, 15 if active else 0, WAS="off", CODE="2")
            self.assertNotIn("prepare-change", out)
            self.assertEqual("REPLACE" in out, not active)

    def test_an_older_archive_waits_for_the_outgoing_reader(self):
        body = self.reader()
        for was, code in (("on", 0), ("off", 0), ("on", 1), ("off", 1)):
            with self.subTest(was=was, code=code):
                out = self.run_body(BOOT, body, 15 if code else 0, WAS=was, CODE=str(code))
                self.assertIn("prepare-change older", out)
                self.assertEqual("STOP" in out, was == "on")
                self.assertEqual("START" in out, was == "on")
                self.assertEqual("REPLACE" in out, not code)
                self.assertEqual("pick: refused state" in out, bool(code))


class Install(Scratch):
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
        self.run_body(BOOT, """
$unpacked = $OwnedHome
$foundVersion = '0.6.27'
$targetEdition = $foundEdition = 'standard'
$Force = $Pick = $NoStartup = $DeleteSavedAccounts = $false
$Update = $true
$plan = @{ Verdict='same' }
""" + hand)
        # What the archive's installation holds the home to once it has the lock: car-deploy compares each of them
        # (`confirmation_and_expected_home`, `a_damaged_expectation_refuses`).
        said = json.loads((self.home / ".codex-auto-resume-expected.json").read_text(encoding="utf-8-sig"))
        self.assertEqual((said["edition"], said["version"], said.get("pending") or ""), ("standard", "0.6.27", ""))

    def test_wait_includes_stop(self):
        stop = "$null = @(& $core 'stop' 2>$null)"
        at = bootstrap.index(stop)
        loop = bootstrap[at:bootstrap.index("Start-Sleep", at)]
        self.assertIn("[Diagnostics.Stopwatch]::StartNew()", bootstrap[at-160:at])
        self.assertNotIn("Get-Date", loop)
        self.assertNotIn("StartNew()", loop)

    def test_slow_stop_and_clock_set_back(self):
        older = region(bootstrap, "    if ($LASTEXITCODE -eq 1) { return 'not-running' }", "\n}")
        # The installation's own wait runs in car-deploy (`watcher_stop_uses_the_script_clock_and_installed_engine`).
        for chunk in (older,):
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
function Invoke-Codex($Exe, $Arguments) {
    $call = $Arguments -join ' '
    Write-Host "$call wait=$script:CodexWaitSeconds"
    if ($env:CASE -eq 'older') {
        if ($call -like '*--marketplace*') { return @{ Code=2; Out='' } }
        if ($call -eq 'plugin list --json') { $call += ' --marketplace market' }
    }
    if ($call -eq 'plugin list --json --marketplace market') {
        $item = @{ name='plugin'; marketplaceName='market'; source=@{path=$AppDir} }
        return @{ Code=0; Out=(ConvertTo-Json -Depth 5 @{installed=@($item)}) }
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
    tail = script[script.index("        Fail 'The uninstaller could not start."):script.rindex("\n}")].split("    }\n", 1)[1]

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

    def test_keep_data_resolves_a_cut_conversion_before_removing_its_record(self):
        self.save, self.backup = Pick.save, Pick.backup
        Pick.prepare(self)
        self.remove("missing", 0)
        self.assertFalse((self.home / pick.RECORD).exists())
        pick.installation(self.home, "0.6.29")
        self.run_body(INSTALL, "Restore-PickedState -Root $OwnedHome -Installed '0.6.29'")
        with closing(sqlite3.connect(self.db)) as db:
            self.assertEqual(db.execute("PRAGMA user_version").fetchone()[0], 5)
            self.assertEqual(db.execute("SELECT state FROM interruptions").fetchone()[0], "waiting")

    def test_all_followups_have_a_deadline(self):
        got = self.remove("ok", 0)
        self.assertIn("plugin list --json --marketplace market wait=9", got)
        self.assertIn("plugin remove plugin@market wait=9", got)
        self.assertIn("plugin marketplace list --json wait=9", got)
        self.assertIn("plugin marketplace remove market wait=9", got)

    def test_an_older_codex_is_asked_for_the_whole_list(self):
        got = self.remove("older", 0)
        self.assertLess(got.index("plugin list --json --marketplace market wait=9"), got.index("plugin list --json wait=9"))
        self.assertIn("plugin remove plugin@market wait=9", got)
        self.assertNotIn("plugin list --json wait=9", self.remove("ok", 0))

    def test_marketplace_no_answer(self):
        for case in ("timeout", "error", "empty", "bad", "shape"):
            with self.subTest(case):
                self.remove(case, 1)
                self.assertTrue((self.home / "app/bin/codex-auto-resume.exe").is_file())
        self.retry()

    def test_uninstall_leaves_a_command_with_the_script_as_data(self):
        body = self.prelude.replace("powershell.exe -File", "other.exe -Argument")
        self.run_body(INSTALL, body + "Remove-OwnUninstallEntry -Root $OwnedHome", CASE="ok")
        self.assertTrue((self.home / "listed").exists())

    def test_entry_removal_failure(self):
        self.remove("registry", 1)
        self.retry()

    def test_purge_leaves_unknown_files_and_unmarked_folders(self):
        logs = self.home / "logs"
        logs.mkdir()
        for file in (logs / "auto-resume.log", self.config / "personal.txt"):
            file.write_bytes(b"keep")
        self.remove("held", 0)
        self.assertFalse(self.db.exists())
        for file in (logs / "auto-resume.log", self.config / "personal.txt"):
            self.assertEqual(file.read_bytes(), b"keep")

    def test_purge_requires_an_absolute_local_app_data_folder(self):
        lock = self.home / "local/codex-auto-resume/homes" / ("d" * 64 + ".lock")
        lock.parent.mkdir(parents=True)
        lock.touch()
        self.run_body(INSTALL, """
Set-Location -LiteralPath $OwnedHome
[Environment]::CurrentDirectory = $OwnedHome
Remove-HomeLocks -Local 'local'
""")
        self.assertTrue(lock.exists())

    def test_purge_takes_only_empty_unused_locks(self):
        locks = self.root / "local/codex-auto-resume/homes"
        locks.mkdir(parents=True)
        used, other, empty = [locks / (letter * 64 + ".lock") for letter in "abc"]
        other.write_bytes(b"keep")
        empty.touch()
        with used.open("wb"):
            self.run_body(INSTALL, "Remove-HomeLocks -Local $env:LOCALAPPDATA")
            self.assertTrue(used.exists())
        self.assertFalse(empty.exists())
        self.assertEqual(other.read_bytes(), b"keep")

    def test_purge_cannot_remove_database(self):
        with self.db.open("rb"):
            self.remove("held", 1)
        for name in self.chain + ["app/bin/codex-auto-resume.exe", "config/.owned-by-codex-auto-resume"]:
            self.assertTrue((self.home / name).is_file(), name)
        self.remove("held", 0)
        self.assertFalse(self.db.exists())
        self.assertFalse((self.home / "listed").exists())

    def test_a_purge_after_a_removal_that_kept_the_data_is_the_one_remembered(self):
        """Both failed. The later wish is that the data goes, so an installation never switches recovery on over it."""
        note = self.home / ".codex-auto-resume-removing"
        asks = region(script, "        $setupArgs = @('uninstall')", "        $env:CODEX_AUTO_RESUME_KEEP_ENTRY = '1'")
        for where, body, code in (("before the engine", self.prelude + "$Purge = $true\n" + asks, 0),
                                  ("after an older engine", self.prelude + "$Purge = $true\n" + self.tail, 1)):
            with self.subTest(where):
                note.unlink(missing_ok=True)
                self.remove("error", 1)
                self.assertNotEqual(note.read_text(encoding="utf-8").strip(), "purge")
                self.run_body(INSTALL, body, expected=code, CASE="error")
                self.assertEqual(note.read_bytes(), b"purge\r\n")
                self.assertTrue(self.db.exists())
        # An installation after it keeps the data that is there still: car-deploy
        # `a_home_left_by_a_half_done_removal_is_set_up_by_what_is_still_there`.

    def test_a_purge_that_never_began_leaves_no_note(self):
        asks = region(script, "        $setupArgs = @('uninstall')", "        $env:CODEX_AUTO_RESUME_KEEP_ENTRY = '1'")
        self.run_body(INSTALL, self.prelude + "$Purge = $true\n" + asks, CASE="error")
        self.assertFalse((self.home / ".codex-auto-resume-removing").exists())

    def test_plugin_failure_after_purge_and_a_later_reinstall(self):
        # The core has removed the state and Run. Codex answers with an error before
        # the program files go. The later installation supersedes the removal in turn.
        pending = self.home / ".codex-auto-resume-installing"
        pending.write_text("standard running on 0.6.28", encoding="ascii")
        self.db.unlink()
        self.run_body(INSTALL, self.prelude + "$Purge = $true\n" + self.tail, expected=1, CASE="error")
        self.assertFalse(pending.exists())
        self.assertEqual((self.home / ".codex-auto-resume-removing").read_text(encoding="utf-8").strip(), "purge")
        # Nothing left to keep: the later installation is a new one (car-deploy
        # `a_home_left_by_a_half_done_removal_is_set_up_by_what_is_still_there`).
        self.assertFalse(self.db.exists())

    def test_reinstall_after_older_update_and_removal_preserves_sign_in(self):
        pending = self.home / ".codex-auto-resume-installing"
        pending.write_text("standard running on 0.6.28", encoding="ascii")
        (self.home / "app" / pending.name).touch()
        (self.config / "sign-in-left.txt").write_text("on", encoding="ascii")
        self.remove("error", 1)
        self.assertFalse(pending.exists())
        self.assertTrue(self.db.exists())
        self.assertEqual((self.config / "sign-in-left.txt").read_text(encoding="ascii"), "on")
