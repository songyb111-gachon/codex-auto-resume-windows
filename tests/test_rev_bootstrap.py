"""What a second reading of the bootstrap found: a pick a restart ended is put right by the next run, and a run
that waited for its download looks at what is installed again before it replaces it.

The bootstrap's own functions and regions against scratch folders, with the installed version's setup and the install lock's
name stood in, as tests/test_bootstrap_older_route_review.py runs them. No installation, registry, watcher or network.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import sqlite3
import sys
import time
import unittest

_TESTS = str(Path(__file__).resolve().parent)
if _TESTS not in sys.path:
    sys.path.insert(0, _TESTS)

import test_bootstrap_older_route_review as older_route  # noqa: E402
import test_bootstrap_pick_restore as pick_restore  # noqa: E402
import test_installer_v0623_audit as audit  # noqa: E402

BOOTSTRAP_PS1 = older_route.BOOTSTRAP_PS1
ps = older_route.ps
RECORD, UNINSTALLER = ".codex-auto-resume-pick.json", ".codex-auto-resume-pick-uninstaller.ps1"


def installation(home: Path, version: str, edition: str = "standard") -> None:
    (home / "app" / ".codex-plugin").mkdir(parents=True, exist_ok=True)
    (home / "app" / ".codex-plugin" / "plugin.json").write_text(json.dumps({"version": version}), encoding="utf-8")
    (home / "runtime").mkdir(exist_ok=True)
    (home / "runtime" / "python.exe").write_text("synthetic runtime fixture", encoding="utf-8")
    if edition == "advanced":
        package = home / "app" / "src" / "codex_auto_resume_advanced"
        package.mkdir(parents=True, exist_ok=True)
        (package / "__init__.py").write_text("", encoding="utf-8")


def state(path: Path, schema: int, word: str) -> None:
    store = sqlite3.connect(path)
    try:
        store.execute("CREATE TABLE said (word TEXT)")
        store.execute("INSERT INTO said VALUES (?)", (word,))
        store.execute("PRAGMA user_version = %d" % schema)
        store.commit()
    finally:
        store.close()


def said_in(path: Path) -> str:
    store = sqlite3.connect(path)
    try:
        return store.execute("SELECT word FROM said").fetchone()[0]
    finally:
        store.close()


@unittest.skipUnless(older_route.ON_WINDOWS, "the bootstrap is PowerShell on Windows")
class InterruptedPick(older_route.Scratch):
    def setUp(self):
        super().setUp()
        self.home = self.root / "home"
        installation(self.home, "0.6.29")
        self.config = self.home / "config"
        self.config.mkdir()
        self.state = self.config / "state.sqlite"
        self.calls = self.root / "calls.txt"
        kept = self.root / "kept.ps1"
        kept.write_text("# the kept uninstaller", encoding="utf-8")
        self.prelude = (pick_restore.STAND_IN + "Set-StrictMode -Version 2.0\n$calls = %s\n$watcherCode = 1\n"
                        "$PickRecordName = '%s'\n$PickUninstallerName = '%s'\n" % (ps(self.calls), RECORD, UNINSTALLER))
        self.record = ("Save-PickRecord -Home_ %s -Installed '0.6.29' -WasStopped $false "
                       "-Before (Get-StateBackupKeys -Home_ %s) -KeptCopy %s\n" % (ps(self.home), ps(self.home), ps(kept)))

    def run_body(self, body: str) -> str:
        code, output = audit.run_ps(self.prelude + body, script=older_route.BOOTSTRAP, timeout=180)
        self.assertEqual(code, 0, output)
        return output

    def cut_off(self, schema: int = 3):
        """A pick that had converted the state and taken the entry and its uninstaller away, and then nothing more."""
        state(self.config / "state.v5-backup-20251208T120000Z.sqlite", 5, "an earlier pick's")
        state(self.state, 5, "as it was")
        self.run_body(self.record)
        state(self.config / "state.v5-backup-20261208T120000Z.sqlite", 5, "as it was")
        db = sqlite3.connect(self.state)
        try:
            db.executescript("BEGIN; UPDATE said SET word='converted'; PRAGMA user_version=%d; COMMIT;" % schema)
        finally:
            db.close()

    def resume(self) -> str:
        return self.run_body("Resume-InterruptedPick -Home_ %s\n" % ps(self.home))

    def made(self) -> list:
        return self.calls.read_text(encoding="utf-8-sig").splitlines() if self.calls.is_file() else []

    def assert_no_record(self):
        self.assertEqual([name for name in (RECORD, UNINSTALLER) if (self.home / name).exists()], [])

    def test_the_next_run_puts_the_state_the_uninstaller_and_the_entry_back(self):
        self.cut_off()
        output = self.resume()
        self.assertEqual(said_in(self.state), "as it was", output)
        self.assertEqual((self.home / "uninstall" / "install.ps1").read_text(encoding="utf-8"), "# the kept uninstaller")
        self.assertEqual(self.made()[-1], "setup --keep-state", "which writes the entry and starts the watcher")
        self.assert_no_record()

    def test_a_state_a_watcher_brought_up_since_is_left(self):
        self.cut_off(schema=5)
        output = self.resume()
        self.assertEqual(said_in(self.state), "converted", output)
        self.assertTrue((self.home / "uninstall" / "install.ps1").is_file(), output)
        self.assert_no_record()

    def test_where_another_version_is_installed_only_the_record_goes(self):
        self.cut_off()
        installation(self.home, "0.6.10")
        self.resume()
        self.assertEqual((said_in(self.state), self.made()), ("converted", []))
        self.assertFalse((self.home / "uninstall").exists())
        self.assert_no_record()

    def test_a_held_pick_record_is_retried_instead_of_retired(self):
        self.cut_off()
        output = self.run_body("""
$handle = [IO.File]::Open(%s, 'Open', 'Read', 'Delete')
try { Resume-InterruptedPick -Home_ %s; Write-Host 'continued' }
catch { Write-Host 'retry' }
finally { $handle.Dispose() }
""" % (ps(self.home / RECORD), ps(self.home)))
        self.assertIn("retry", output)
        self.assertTrue((self.home / RECORD).exists())
        self.assertEqual(self.made(), [])
        self.resume()
        self.assertEqual(said_in(self.state), "as it was")
        self.assert_no_record()

    def test_beta_four_only_blocks_an_answer_to_the_same_request(self):
        import hashlib
        requests = self.config / "usage-checks"
        requests.mkdir()
        request = requests / ("a" * 64)
        request.write_bytes(b"123 retry")
        answer = self.config / "usage-answers.sqlite"
        db = sqlite3.connect(answer)
        try:
            db.execute("CREATE TABLE answers(id TEXT PRIMARY KEY, token TEXT)")
            db.execute("INSERT INTO answers VALUES (?,?)", (request.name, hashlib.sha256(request.read_bytes()).hexdigest()))
            db.commit()
        finally:
            db.close()
        before = answer.read_bytes()
        for text, allowed in ((b"123 retry", "False"), (b"124 retry", "True")):
            request.write_bytes(text)
            output = self.run_body("Test-BetaFourIdle %s older" % ps(self.home))
            self.assertEqual(output.strip(), allowed)
            self.assertEqual(request.read_bytes(), text)
            self.assertEqual(answer.read_bytes(), before)

    def test_a_record_that_cannot_be_read_changes_nothing(self):
        self.cut_off()
        (self.home / RECORD).write_text("{", encoding="utf-8")
        self.resume()
        self.assertEqual((said_in(self.state), self.made()), ("converted", []))
        self.assert_no_record()

    def test_the_pick_writes_it_before_it_changes_anything_and_takes_it_away_at_the_end(self):
        saved = BOOTSTRAP_PS1.index("        Save-PickRecord -Home_ $installHome")
        self.assertLess(BOOTSTRAP_PS1.index("try { $pickHeld = $pickLock.WaitOne(0) }"), saved)
        self.assertLess(saved, BOOTSTRAP_PS1.index("$converted = Convert-StateForOlder -Home_ $installHome"))
        ended = BOOTSTRAP_PS1.index("if ($Pick -and (Test-Path variable:PickRecordName)) { Remove-PickRecord")
        self.assertLess(BOOTSTRAP_PS1.index("$restored = Restore-AfterFailedPick"), ended)

    def test_it_is_put_right_under_each_lock_before_anything_else_is_done_there(self):
        call = "Resume-InterruptedPick -Home_ $installHome -NoStartup:$NoStartup"
        self.assertEqual(BOOTSTRAP_PS1.count(call), 3)
        repair, pick, other = (at for at in range(len(BOOTSTRAP_PS1)) if BOOTSTRAP_PS1.startswith(call, at))
        lock = "New-Object System.Threading.Mutex"
        first = BOOTSTRAP_PS1.index(lock)
        second = BOOTSTRAP_PS1.index(lock, first + 1)
        third = BOOTSTRAP_PS1.index(lock, second + 1)
        self.assertLess(first, repair)
        self.assertLess(repair, second)
        self.assertLess(second, pick)
        self.assertLess(pick, BOOTSTRAP_PS1.index("        Save-PickRecord -Home_ $installHome"))
        self.assertLess(third, other)
        self.assertLess(other, BOOTSTRAP_PS1.index("    $older = Stop-WatcherBeforeOlder"))


@unittest.skipUnless(older_route.ON_WINDOWS, "the bootstrap is PowerShell on Windows")
class ReplacedMeanwhile(older_route.Scratch):
    """Another run finished installing while this run downloaded: what is there is looked at again before it is replaced."""

    def route(self, now: str, target: str, *, force: bool = False, pick: bool = False, edition: str = "standard"):
        """The region after the handover to the stop of the watcher, with 0.6.27 found first and `now` there since."""
        home = self.root / "home"
        installation(home, now, edition)
        start = BOOTSTRAP_PS1.index("        exit $ExitHandedOver\n    }\n") + len("        exit $ExitHandedOver\n    }\n")
        stop = "    $older = Stop-WatcherBeforeOlder -Home_ $installHome -Unpacked $unpacked\n"
        region = BOOTSTRAP_PS1[start:BOOTSTRAP_PS1.index(stop, start)]
        region = region.replace(older_route.REAL_LOCK, ps("Local\\car-rev-meanwhile-%d-%d" % (os.getpid(), time.monotonic_ns())))
        functions = "\n".join(pick_restore.function_text(name) for name in (
            "Get-ReplacedMeanwhile", "Write-ReplacedMeanwhile", "Get-InstalledVersion", "Get-InstalledEdition",
            "Get-Edition", "Compare-ProductVersion", "Get-VersionParts", "Save-PickRecord", "Remove-PickRecord",
            "Get-StateBackupKeys", "Resume-InterruptedPick", "Enter-InstallMutex"))
        script = ("Set-StrictMode -Version 2.0\n$ErrorActionPreference = 'Stop'\n" + pick_restore.VOICE + functions +
                  "\n$PickRecordName = 'r'; $PickUninstallerName = 'u'; $ExitPickRefused = 15; $pickConvert = $false\n"
                  "function Test-CurrentWatcherStopped { return $true }\n"
                  "$Pick = $%s; $Force = $%s; $NoStartup = $false; $installHome = %s; $work = %s; $installed = '0.6.27'\n"
                  "$foundVersion = '0.6.27'; $foundEdition = 'standard'; $target = '%s'; $targetEdition = 'standard'\n"
                  % (str(pick).lower(), str(force).lower(), ps(home), ps(self.root), target)
                  + region + "Write-Host 'REACHED'\nexit 0\n")
        return older_route.run_file(script, self.root)

    def test_a_newer_version_installed_since_is_not_replaced(self):
        done = self.route("0.6.29", "0.6.28")
        self.assertEqual(done.returncode, 1, done.stdout)
        self.assertNotIn("REACHED", done.stdout)
        self.assertIn("v0.6.29 (standard) was installed while this run was preparing v0.6.28", done.stdout)

    def test_the_other_edition_installed_since_is_not_replaced(self):
        done = self.route("0.6.27", "0.6.28", edition="advanced")
        self.assertEqual(done.returncode, 1, done.stdout)
        self.assertNotIn("REACHED", done.stdout)

    def test_an_update_that_is_still_one_goes_on(self):
        for now, force in (("0.6.27", False), ("0.6.28", False), ("0.6.29", True)):
            with self.subTest(now=now, force=force):
                done = self.route(now, "0.6.28", force=force)
                self.assertEqual(done.returncode, 0, done.stdout)
                self.assertIn("REACHED", done.stdout)

    def test_a_pick_stops_at_any_other_version(self):
        done = self.route("0.6.28", "0.6.10", force=True, pick=True)
        self.assertEqual(done.returncode, 15, done.stdout)
        self.assertIn("pick: refused changed", done.stdout)
        self.assertNotIn("REACHED", done.stdout)
        done = self.route("0.6.27", "0.6.10", force=True, pick=True)
        self.assertEqual(done.returncode, 0, done.stdout)

    def test_the_handover_looks_before_it_starts_the_setup_program(self):
        looked = BOOTSTRAP_PS1.index("-Target $target -Edition $targetEdition -Any:([bool]$Pick)")
        self.assertLess(looked, BOOTSTRAP_PS1.index("$byDashboard = Request-DashboardStart"))
        self.assertLess(looked, BOOTSTRAP_PS1.index("$setupRun = Start-Process -FilePath $setupProgram"))


if __name__ == "__main__":
    unittest.main()
