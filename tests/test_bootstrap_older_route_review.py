r"""The routes around an older version's installer (scripts/bootstrap.ps1), as a second review of the beta.2 line's
installer found them on 2026-12-08.

1. -ArchivePath / -Version with -Force stopped the Rust watcher before anything held install.ps1's lock
   (Local\CodexAutoResume.Install), so a Dashboard Repair or a start at sign-in could start it again before the older
   installer ran. The lock is taken first now, as the pick route takes it, and a busy lock refuses before any stop.
2. A failed pick put back the newest state copy written since it began: with the clock set back, an earlier pick's
   copy passed that test and sorted first by its later name. The copy is now the one this run's conversion made.
3. The minute a watcher asked to stop is watched for was a wall-clock deadline, which a clock set back stretched.
4. A start of the watcher after an install that succeeded could throw (a TEMP folder it cannot write to) and the run
   ended 1. It is caught now: the watcher is said not to run, with how to start it, and the code stays the installer's.
5. A home reached through a junction: a running host's image path names the junction's target, which the spelling
   comparison missed, so the older installer ran over a host nobody could stop. Both paths are canonical now.

Everything runs the bootstrap's own text against scratch folders, stand-ins and a mutex of the test's own name: no real
installation, no registry, no running watcher, and never the installer's real lock.
"""
from __future__ import annotations

import ctypes
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
import unittest

_HERE = str(Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)

import test_bootstrap_pick_restore as pick_restore  # noqa: E402
import test_installer_v0623_audit as audit  # noqa: E402
import test_older_installer_watcher as older_watcher  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
BOOTSTRAP = ROOT / "scripts" / "bootstrap.ps1"
BOOTSTRAP_PS1 = BOOTSTRAP.read_text(encoding="utf-8")
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
REAL_LOCK = r"'Local\CodexAutoResume.Install'"
ON_WINDOWS = audit.WINDOWS and audit.POWERSHELL.is_file()


def ps(value) -> str:
    return "'" + str(value).replace("'", "''") + "'"


def run_file(script: str, folder: Path, timeout: int = 120) -> subprocess.CompletedProcess:
    path = folder / "region.ps1"
    path.write_text(script, encoding="utf-8-sig")
    return subprocess.run([str(audit.POWERSHELL), "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
                           "-File", str(path)], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                          encoding="utf-8", errors="replace", timeout=timeout, creationflags=NO_WINDOW)


class Scratch(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="car-olderroute-"))
        self.addCleanup(shutil.rmtree, self.root, True)


@unittest.skipUnless(ON_WINDOWS, "the bootstrap is PowerShell on Windows")
class LostHomes(Scratch):
    def test_a_release_that_cannot_read_the_loss_marker_cannot_take_over(self):
        config = self.root / "config"
        config.mkdir()
        marker = config / "homes-lost.txt"
        marker.write_text("lost", encoding="utf-8")
        start = BOOTSTRAP_PS1.index("    # What is new, from the archive just verified")
        region = BOOTSTRAP_PS1[start:BOOTSTRAP_PS1.index("    # The handover: the setup program", start)]
        script = (pick_restore.VOICE + pick_restore.function_text("Get-VersionParts") + "\n"
                  + pick_restore.function_text("Compare-ProductVersion") + "\n"
                  + "$installHome = %s\n$Pick = $true\n$ExitPickRefused = 42\n" % ps(self.root))
        for target, code in [("0.6.28", 42), ("0.6.29-beta.3", 42), ("0.6.29-beta.4", 0)]:
            done = run_file(script + "$target = '%s'\n" % target + region + "exit 0\n", self.root)
            self.assertEqual(done.returncode, code, done.stdout)
            if code:
                self.assertIn("pick: refused state", done.stdout)
        marker.unlink()
        done = run_file(script + "$target = '0.6.28'\n" + region + "exit 0\n", self.root)
        self.assertEqual(done.returncode, 0, done.stdout)


@unittest.skipUnless(ON_WINDOWS, "the bootstrap is PowerShell on Windows")
class LockBeforeTheStop(Scratch):
    """The region from the end of the handover to the stop, run with a lock name of the test's own."""

    def run_region(self, busy: bool) -> subprocess.CompletedProcess:
        start = BOOTSTRAP_PS1.index("        exit $ExitHandedOver\n    }\n") + len("        exit $ExitHandedOver\n    }\n")
        stop = "    $older = Stop-WatcherBeforeOlder -Home_ $installHome -Unpacked $unpacked\n"
        region = BOOTSTRAP_PS1[start:BOOTSTRAP_PS1.index(stop, start) + len(stop)]
        name = "Local\\car-olderroute-%d-%d" % (os.getpid(), time.monotonic_ns())
        self.assertIn(REAL_LOCK, region)
        region = region.replace(REAL_LOCK, ps(name))
        held = None
        if busy:
            kernel = ctypes.WinDLL("kernel32", use_last_error=True)
            kernel.CreateMutexW.restype = ctypes.c_void_p
            held = kernel.CreateMutexW(None, True, name)
            self.assertTrue(held)
            self.addCleanup(kernel.CloseHandle, ctypes.c_void_p(held))
            self.addCleanup(kernel.ReleaseMutex, ctypes.c_void_p(held))
        script = ("Set-StrictMode -Version 2.0\n$ErrorActionPreference = 'Stop'\n"
                  "function Ok { param([string]$m) Write-Host ('ok: ' + $m) }\n"
                  "function Step { param([string]$m) Write-Host ('step: ' + $m) }\n"
                  "function Fail { param([string]$m) Write-Host ('fail: ' + $m) }\n"
                  "function Stop-WatcherBeforeOlder { param($Home_, $Unpacked) Write-Host 'STOP-ASKED'; return 'stopped' }\n"
                  "$Pick = $false; $installHome = 'C:/scratch/home'; $unpacked = 'C:/scratch/unpacked'\n"
                  + pick_restore.function_text("Enter-InstallMutex") + "\n" + region + "Write-Host 'REACHED'\nexit 0\n")
        return run_file(script, self.root)

    def test_a_busy_lock_refuses_before_any_watcher_is_stopped(self):
        # Before the fix the stop was asked first, and the installer refused only after the watcher was down.
        done = self.run_region(busy=True)
        self.assertEqual(done.returncode, 1, done.stdout)
        self.assertNotIn("STOP-ASKED", done.stdout)
        self.assertIn("Another Codex Auto Resume installation is already running.", done.stdout)

    def test_a_free_lock_is_taken_and_the_stop_follows(self):
        done = self.run_region(busy=False)
        self.assertEqual(done.returncode, 0, done.stdout)
        self.assertIn("STOP-ASKED", done.stdout)
        self.assertIn("REACHED", done.stdout)

    def test_the_lock_is_let_go_only_where_the_installer_runs_outside(self):
        at = BOOTSTRAP_PS1.index("    & $installer @arguments")
        before = BOOTSTRAP_PS1[BOOTSTRAP_PS1.index("    $older = Stop-WatcherBeforeOlder"):at]
        self.assertIn("elseif (Test-Path variable:installLock) { $installHeld = Release-PickLockForRunOutside "
                      "-Lock $installLock -Held $installHeld }", before)


@unittest.skipUnless(ON_WINDOWS, "the bootstrap is PowerShell on Windows")
class ThisRunsCopyIsPutBack(Scratch):
    """Restore-AfterFailedPick with an earlier pick's copy that a clock set back makes look newer."""

    def setUp(self):
        super().setUp()
        self.home = self.root / "home"
        (self.home / "app" / ".codex-plugin").mkdir(parents=True)
        (self.home / "app" / ".codex-plugin" / "plugin.json").write_text('{"version": "0.6.20"}', encoding="utf-8")
        (self.home / "runtime").mkdir()
        (self.home / "runtime" / "python.exe").write_text("synthetic runtime fixture", encoding="utf-8")
        self.config = self.home / "config"
        self.config.mkdir()
        self.state = self.config / "state.sqlite"
        self.state.write_text("the state as it was", encoding="utf-8")
        # An earlier pick's copy, stamped later than this run's clock now reads, and written after this run "began".
        (self.config / "state.v5-backup-20991231T235959Z.sqlite").write_text("an earlier pick's state", encoding="utf-8")

    def restore(self, converts: bool):
        convert = ""
        if converts:
            convert = ("Set-Content -LiteralPath (Join-Path $config 'state.v5-backup-20261208T120000Z.sqlite') "
                       "-Value 'the state as it was' -NoNewline\n")
        body = (pick_restore.STAND_IN +
                "$calls = %s\n$watcherCode = 1\n$config = %s\n"
                "$since = (Get-Date).AddSeconds(-5)\n"
                "$before = Get-StateBackupKeys -Home_ %s\n"
                "%s"
                "Set-Content -LiteralPath (Join-Path $config 'state.sqlite') -Value 'the state converted' -NoNewline\n"
                "$backup = Find-NewStateBackup -Home_ %s -Before $before\n"
                "$answer = Restore-AfterFailedPick -Home_ %s -Installed '0.6.20' -Converted 'converted 3 0 0 0 0' "
                "-Since $since -KeptCopy '' -Backup $backup\n"
                "Write-Output (ConvertTo-Json @{ answer = $answer; backup = $backup; said = @($script:Said) } -Compress)\n"
                % (ps(self.root / "calls.txt"), ps(self.config), ps(self.home), convert, ps(self.home), ps(self.home)))
        code, output = audit.run_ps(body, script=BOOTSTRAP, timeout=180)
        self.assertEqual(code, 0, output)
        return audit.last_json(output)

    def test_the_copy_this_run_made_is_put_back(self):
        # Before the fix the earlier pick's copy, newest by name and written since -Since, was put back.
        answer = self.restore(converts=True)
        self.assertEqual(answer["answer"], "restored")
        self.assertTrue(answer["backup"].endswith("state.v5-backup-20261208T120000Z.sqlite"), answer)
        self.assertEqual(self.state.read_text(encoding="utf-8"), "the state as it was", answer)

    def test_no_copy_of_this_run_puts_nothing_back(self):
        answer = self.restore(converts=False)
        self.assertEqual(answer["backup"], "")
        self.assertEqual(self.state.read_text(encoding="utf-8"), "the state converted", answer)
        self.assertTrue(any("copy taken before the conversion was not found" in line for line in answer["said"]), answer)

    def test_the_pick_route_names_its_copy(self):
        before = BOOTSTRAP_PS1.index("$pickBackupsBefore = Get-StateBackupKeys -Home_ $installHome")
        converted = BOOTSTRAP_PS1.index("$converted = Convert-StateForOlder -Home_ $installHome -To $pickSchema")
        found = BOOTSTRAP_PS1.index("$pickBackup = Find-NewStateBackup -Home_ $installHome -Before $pickBackupsBefore")
        self.assertLess(before, converted)
        self.assertLess(converted, found)
        self.assertIn("if (Test-Path variable:pickBackup) { $restoreFrom['Backup'] = $pickBackup }", BOOTSTRAP_PS1)
        self.assertIn("-WasStopped:($pickWatcherStopped -eq $true) @restoreFrom", BOOTSTRAP_PS1)


@unittest.skipUnless(ON_WINDOWS and older_watcher.CSC.is_file(),
                     "the bootstrap is PowerShell on Windows; the stand-in core needs the .NET Framework compiler")
class StopWatchesByAStopwatchAndCanonicalPaths(Scratch):
    """Fixes 3 and 5: Stop-WatcherBeforeOlder against a stand-in core and a stand-in process table."""

    @classmethod
    def setUpClass(cls):
        cls.built = Path(tempfile.mkdtemp(prefix="car-olderroute-core-"))
        source = cls.built / "core.cs"
        source.write_text(older_watcher.STAND_IN, encoding="utf-8")
        cls.core = cls.built / "codex-auto-resume.exe"
        subprocess.run([str(older_watcher.CSC), "/nologo", "/target:exe", "/out:" + str(cls.core), str(source)],
                       check=True, capture_output=True, timeout=300, creationflags=NO_WINDOW)

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.built, ignore_errors=True)

    def setUp(self):
        super().setUp()
        self.unpacked = self.root / "unpacked"
        (self.unpacked / "payload" / "app").mkdir(parents=True)

    def stop(self, home: Path, prelude: str = "", wait: int = 60, timeout: int = 180) -> str:
        body = (prelude + "$result = Stop-WatcherBeforeOlder -Home_ %s -Unpacked %s -WaitSeconds %d\n"
                "Write-Output (ConvertTo-Json @{ result = $result } -Compress)\n" % (ps(home), ps(self.unpacked), wait))
        code, output = audit.run_ps(body, script=BOOTSTRAP, timeout=timeout)
        self.assertEqual(code, 0, output)
        return audit.last_json(output)["result"]

    def test_a_clock_set_back_does_not_stretch_the_wait(self):
        # Before the fix every look at the clock, set back an hour more each time, was before the deadline: the wait
        # never ended while the watcher ran.
        home = self.root / "home"
        bin_ = home / "app" / "bin"
        bin_.mkdir(parents=True)
        shutil.copy2(self.core, bin_ / "codex-auto-resume.exe")
        (bin_ / "answers.txt").write_text("0\n" * 400, encoding="ascii")
        prelude = ("$script:setBack = 0\n"
                   "function Get-Date { $script:setBack++; return [datetime]::Now.AddHours(-$script:setBack) }\n")
        try:
            result = self.stop(home, prelude, wait=2, timeout=60)
        except subprocess.TimeoutExpired:
            self.fail("the wait for the watcher to stop followed the clock that was set back")
        self.assertEqual(result, "watcher-running")

    def host_table(self, image: Path) -> str:
        return ("function Get-CimInstance {\n"
                "    [CmdletBinding()] param([Parameter(Position = 0)] $ClassName, $Filter, $Property)\n"
                "    if ($Property -cne 'ExecutablePath') { throw 'unexpected process query' }\n"
                "    return @([pscustomobject]@{ Name = 'CodexAutoResume.exe'; ExecutablePath = %s })\n"
                "}\n" % ps(image))

    def junction(self, link: Path, target: Path):
        done = subprocess.run(["cmd", "/c", "mklink", "/J", str(link), str(target)], capture_output=True,
                              timeout=60, creationflags=NO_WINDOW)
        if done.returncode != 0:
            self.skipTest("no junction could be made here")

    def test_a_host_of_a_home_reached_through_a_junction_is_found(self):
        # Before the fix the image path, which names the junction's target, did not start with the home's spelling:
        # 'not-needed', and the older installer ran over a host nobody could ask to stop.
        target = self.root / "real-home"
        (target / "app" / "bin").mkdir(parents=True)
        home = self.root / "home"
        self.junction(home, target)
        image = target / "app" / "bin" / "CodexAutoResume.exe"
        self.assertEqual(self.stop(home, self.host_table(image)), "no-core")

    def test_a_host_of_the_home_by_its_own_spelling_is_found(self):
        home = self.root / "home"
        (home / "app" / "bin").mkdir(parents=True)
        image = home / "APP" / "bin" / "CodexAutoResume.exe"
        self.assertEqual(self.stop(home, self.host_table(image)), "no-core")

    def test_a_host_of_another_home_is_not_this_ones(self):
        home = self.root / "home"
        (home / "app" / "bin").mkdir(parents=True)
        other = self.root / "home-other"
        (other / "app" / "bin").mkdir(parents=True)
        self.assertEqual(self.stop(home, self.host_table(other / "app" / "bin" / "CodexAutoResume.exe")), "not-needed")


@unittest.skipUnless(ON_WINDOWS, "the bootstrap is PowerShell on Windows")
class AStartThatThrowsKeepsTheInstallersCode(Scratch):
    """The region after the installer, with a start of the watcher that throws."""

    def run_region(self, code: int) -> subprocess.CompletedProcess:
        start = BOOTSTRAP_PS1.index("    # The Rust watcher stopped for the older installer runs again")
        region = BOOTSTRAP_PS1[start:BOOTSTRAP_PS1.index("    exit $code", start) + len("    exit $code")]
        script = ("Set-StrictMode -Version 2.0\n$ErrorActionPreference = 'Stop'\n"
                  "function Ok { param([string]$m) Write-Host ('ok: ' + $m) }\n"
                  "function Warn { param([string]$m) Write-Host ('warn: ' + $m) }\n"
                  "function Start-WatcherAfterOlder { param($Home_, [switch]$NoStartup) throw 'TEMP is not writable' }\n"
                  "$installHome = 'C:/scratch'; $NoStartup = $false; $code = %d; $older = 'stopped'; $restored = $null\n"
                  % code + region + "\n")
        return run_file(script, self.root)

    def test_the_install_that_succeeded_still_ends_zero(self):
        # Before the fix the throw ended the run with 1 after an install that had succeeded.
        done = self.run_region(0)
        self.assertEqual(done.returncode, 0, done.stdout)
        self.assertIn("The watcher could not be started: TEMP is not writable", done.stdout)
        self.assertIn("use Start watcher", done.stdout)

    def test_an_installers_own_code_is_kept(self):
        done = self.run_region(7)
        self.assertEqual(done.returncode, 7, done.stdout)


class NoWallClockDeadline(unittest.TestCase):
    def test_no_wait_in_the_bootstrap_reads_the_wall_clock(self):
        # The one Get-Date left marks when a pick began, for a caller that gives no -Backup.
        lines = [line.strip() for line in BOOTSTRAP_PS1.splitlines() if "Get-Date" in line and not line.strip().startswith("#")]
        self.assertEqual(lines, ["$pickSince = Get-Date"])


if __name__ == "__main__":
    unittest.main()
