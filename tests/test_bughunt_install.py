"""Interrupted installs and removals (INST-1 to INST-11).

Every install test runs install.ps1 whole on a scratch home, as tests/test_rust_install.py does - its Scratch, its stages,
its stand-ins (the JSON registry, test-only mutex and lock names, the outside gate and Codex stood in). Nothing here shows
a window, touches the real install, its registry values or its watcher, or reaches the network.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[1]
_TESTS = str(ROOT / "tests")
if _TESTS not in sys.path:
    sys.path.insert(0, _TESTS)

import test_bootstrap_older_route_review as older_route  # noqa: E402
import test_installer_signin_kept as signin  # noqa: E402
import test_review9_install as review9  # noqa: E402
import test_rust_install as proofs  # noqa: E402


@unittest.skipUnless(older_route.ON_WINDOWS, "Windows PowerShell")
class InstallRecord(unittest.TestCase):
    @unittest.skipUnless(signin.window_tests.CSC.is_file(), "needs the in-box C# compiler")
    def test_setup_first_page_after_a_cut_and_on_a_healthy_installation(self):
        # Load only the decision method. No window or installer is started.
        with tempfile.TemporaryDirectory() as folder:
            work = Path(folder)
            exe = signin.window_tests._build(work)
            cases = []
            for name, record in (("first", "first stopped off "), ("change", "standard running on 9.9.8"),
                                 ("healthy", None)):
                home = work / name
                (home / "app").mkdir(parents=True)
                if record:
                    for root in (home, home / "app"):
                        (root / ".codex-auto-resume-installing").write_text(record, encoding="ascii")
                cases.append({"name": name, "home": str(home)})
            probe = r"""
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
# This is the test assembly built above. Only its flow logic is needed.
$assembly = [Reflection.Assembly]::Load([IO.File]::ReadAllBytes($env:CAR_EXE))
$any = [Reflection.BindingFlags]'Static,Instance,NonPublic,Public'
$FlowType = $assembly.GetType('CodexAutoResume.InstallerFlow', $true)
$SetupType = $assembly.GetType('CodexAutoResumeSetup.SetupWindow', $true)
$out = @{}
foreach ($case in (ConvertFrom-Json $env:CAR_CASES)) {
    $argsIn = [object[]]@([string[]]@(), [string]$case.home, 'advanced', 'advanced', '9.9.9', '9.9.9')
    $flow = $SetupType.GetMethod('FlowFor', $any).Invoke($null, $argsIn)
    $out[[string]$case.name] = @($FlowType.GetProperty('Upgrade', $any).GetValue($flow, $null),
        $FlowType.GetProperty('EditionChange', $any).GetValue($flow, $null),
        $FlowType.GetField('Maintaining', $any).GetValue($flow),
        $FlowType.GetField('StartAtSignIn', $any).GetValue($flow))
}
$out | ConvertTo-Json -Depth 4 -Compress
"""
            done = signin.window_tests._powershell(probe, work, 300, CAR_EXE=str(exe), CAR_CASES=json.dumps(cases))
            self.assertEqual(done.returncode, 0, done.stderr)
            self.assertEqual(json.loads(done.stdout), {"first": [False, False, False, False],
                                                       "change": [True, True, False, True],
                                                       "healthy": [True, False, True, True]})

    def test_an_old_installer_replacing_the_tree_supersedes_the_pending_record(self):
        # Run both readers. Earlier scripts carry no tag into the new app tree.
        bootstrap = proofs.function_text(older_route.BOOTSTRAP_PS1, "Get-PendingInstall")
        installer = proofs.function_text(signin.INSTALL_PS1, "Get-PendingInstall")
        self.assertEqual(bootstrap, installer)
        with tempfile.TemporaryDirectory() as folder:
            code, output = signin.run_ps(r"""
Set-StrictMode -Version 2.0
$pendingPath = Join-Path $OwnedHome '.codex-auto-resume-installing'
$AppDir = Join-Path $OwnedHome 'app'
$installTag = Join-Path $AppDir '.codex-auto-resume-installing'
$SkipStartup = $true
Save-PendingInstall -From $null -Running $false -Version ''
$first = Get-PendingInstall $OwnedHome
if ($first.From -cne 'first' -or -not $first.Skip) { throw 'first installation' }
$null = [IO.Directory]::CreateDirectory($AppDir)
Save-PendingInstall -From standard -Running $true -Version '0.6.28'
$null = [IO.Directory]::CreateDirectory((Join-Path $AppDir '.codex-plugin'))
[IO.File]::WriteAllText((Join-Path $AppDir '.codex-plugin\plugin.json'), '{}')
if (-not (Get-PendingInstall $OwnedHome).Running) { throw 'watcher forgotten' }
[IO.Directory]::Move($AppDir, ($AppDir + '.old'))
if ((Get-PendingInstall $OwnedHome).From -cne 'standard') { throw 'move lost the edition' }
$null = [IO.Directory]::CreateDirectory((Join-Path $AppDir '.codex-plugin'))
[IO.File]::WriteAllText((Join-Path $AppDir '.codex-plugin\plugin.json'), '{}')
if (Get-PendingInstall $OwnedHome) { throw 'stale record' }
""", Path(folder))
            self.assertEqual(code, 0, output)


class Installs(unittest.TestCase):
    said = proofs.InstallerProofs.said

    def setUp(self):
        if proofs.SKIP:
            self.skipTest(proofs.SKIP)
        self.work = tempfile.TemporaryDirectory(prefix="car-bughunt-install-")
        self.addCleanup(self.work.cleanup)
        self.scratch = proofs.Scratch(Path(self.work.name))
        self.addCleanup(self.scratch.stop)

    def stage(self, edition: str) -> Path:
        return proofs.rust_stage(self.scratch.folder, edition, self.scratch.lock)

    def setups(self) -> list:
        return [words for words in self.scratch.calls("core") if words.split(" ")[0] == "setup"]

    def install_with_a_held_file(self, stage: Path) -> subprocess.CompletedProcess:
        """The copy fails part way: one file of the archive is held open by another program."""
        held = stage / "payload" / "app" / "LICENSE"
        self.assertTrue(held.is_file(), sorted(path.name for path in held.parent.iterdir()))
        # Held open by another program (a virus scan): its copy fails, and with it the whole step.
        holder = subprocess.Popen(
            [str(proofs.POWERSHELL), "-NoProfile", "-NonInteractive", "-Command",
             "$f = [IO.File]::Open('%s', 'Open', 'Read', 'None'); [Console]::Out.WriteLine('held'); "
             "$null = [Console]::In.ReadLine(); $f.Close()" % str(held).replace("'", "''")],
            stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8",
            creationflags=proofs.NO_WINDOW)
        try:
            self.assertEqual(holder.stdout.readline().strip(), "held")
            first = self.scratch.install(stage, "-Silent")
        finally:
            holder.communicate("\n", timeout=60)
        self.assertEqual(first.returncode, 1, self.said(first))
        self.assertIn("Could not replace the installation", first.stdout, self.said(first))
        return first

    def cut_off_at_setup(self, stage: Path, *switches: str) -> None:
        """The installer ends while its `setup` runs: a restart of the PC, a closed console, a kill."""
        wrapper = self.scratch.folder / "bughunt_core.py"
        wrapper.write_text(review9.WRAPPER % {"tests": _TESTS}, encoding="utf-8")
        mark = self.scratch.folder / "at-setup"
        script = str(stage / "install" / "install.ps1").replace("'", "''")
        environment = self.scratch.env(CODEX_AUTO_RESUME_TEST_CORE_SCRIPT=str(wrapper),
                                       CAR_REVIEW9_MODE="kill-at-setup", CAR_REVIEW9_MARK=str(mark))
        installer = subprocess.Popen(
            [str(proofs.POWERSHELL), "-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command",
             "Set-StrictMode -Version 2.0; & '%s' %s; exit $LASTEXITCODE" % (script, " ".join(("-Silent",) + switches))],
            cwd=str(self.scratch.folder), env=environment, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
            stdin=subprocess.DEVNULL, creationflags=proofs.NO_WINDOW)
        try:
            deadline = time.monotonic() + 300
            while not mark.exists() and installer.poll() is None and time.monotonic() < deadline:
                time.sleep(0.2)
            self.assertTrue(mark.exists(), "the installer never reached its setup")
        finally:
            if installer.poll() is None:
                installer.kill()  # the PowerShell this test started, and nothing else
            installer.wait(30)
        time.sleep(21)  # the wrapper (the stub core's child) ends by itself


class BoundaryRetries(Installs):
    """Stop the scratch installer without running its finally block, then replay the unmodified installer."""

    boundaries = (
        ("record", "Save-PendingInstall -From"),
        ("handover", "if ($upgrade) { $script:WatcherStoppedForUpdate = $true }"),
        ("journal", "if ($plan.Count -gt 0) { Write-CopyJournal -Path $Journal -Root $OwnedHome -Entries $plan }"),
        ("move app", "$moved += @{ from = $aside; to = $pair.dst }"),
        ("move runtime", "if ($pair.src -eq 'app') { Set-InstallTag }"),
        ("copy", "$copied++"),
        ("trees", "if ($plan.Count -gt 0) { Write-CopyJournal -Path $Journal -Root $OwnedHome -Entries $plan -Copied }"),
        ("root", "Copy-Item -LiteralPath $source -Destination $target -Force -ErrorAction Stop"),
        ("plugin", "Progress 'plugin' 3 3"),
        ("uninstaller", "$null = Install-KeptUninstaller -Source $PSCommandPath"),
        ("setup", "Remove-SignInLeft"),
        ("shortcut", "Set-DesktopShortcut"),
        ("doctor", "$null = Invoke-Setup @('doctor')"),
    )

    def test_retry_at_each_boundary(self):
        self.maxDiff = 2000
        base = self.scratch.folder
        stages = {edition: self.stage(edition) for edition in ("standard", "advanced")}
        for route in ("first", "update", "change"):
            for label, anchor in self.boundaries:
                if route == "first" and label in ("handover", "journal", "move app"):
                    continue  # no previous watcher or trees
                with self.subTest(route=route, after=label):
                    with tempfile.TemporaryDirectory(dir=base) as folder:
                        self.scratch = proofs.Scratch(Path(folder))
                        try:
                            self.retry(stages, route, anchor)
                        finally:
                            self.scratch.stop()

    def retry(self, stages, route, anchor):
        scratch = self.scratch
        home = scratch.home
        if route != "first":
            installed = scratch.install(stages["standard"], "-Silent")
            self.assertEqual(installed.returncode, 0, self.said(installed))
            manifest = home / "app/.codex-plugin/plugin.json"
            version = json.loads(manifest.read_text(encoding="utf-8-sig"))
            version["version"] = "0.6.26"
            manifest.write_text(json.dumps(version), encoding="utf-8")
            proofs.add_state(scratch, "advanced" if route == "change" else "standard")
        before = scratch.snapshot()
        # install_double logs --edition-from but doesn't enter the edition. Stand
        # in for edition_entered on a tiny table with one previously armed row.
        wrapper = scratch.folder / "enter.py"
        wrapper.write_text(
            "import sqlite3, sys\n"
            "sys.path.insert(0, %r)\n" % _TESTS
            + "import install_double\n"
            "args = sys.argv[1:]\n"
            "if args[:1] == ['setup'] and '--edition-from' in args and args[args.index('--edition-from')+1] == 'standard':\n"
            "    with sqlite3.connect(install_double.home_path() / 'config/advanced/advanced.sqlite') as db:\n"
            "        db.execute('DELETE FROM armed')\n"
            "sys.exit(install_double.main(args))\n", encoding="utf-8")
        env = {"CODEX_AUTO_RESUME_TEST_CORE_SCRIPT": str(wrapper)}
        if route == "change":
            advanced = home / "config/advanced/advanced.sqlite"
            with sqlite3.connect(advanced) as db:
                db.execute("INSERT INTO armed VALUES ('example')")
            db.close()
            del before["config/advanced/advanced.sqlite"]
        edition = "advanced" if route == "change" else "standard"
        stage = stages[edition]
        script = stage / "install/install.ps1"
        whole = script.read_bytes()
        lines = whole.splitlines(keepends=True)
        hits = [k for k, line in enumerate(lines) if line.strip().startswith(anchor.encode())]
        self.assertEqual(len(hits), 1, anchor)
        lines.insert(hits[0] + 1, b"        [Environment]::Exit(86)\r\n")
        flags = ("-Silent", "-AllowEditionChange")
        try:
            script.write_bytes(b"".join(lines))
            cut = scratch.install(stage, *flags, **env)
        finally:
            script.write_bytes(whole)
        self.assertEqual(cut.returncode, 86, self.said(cut))
        marker = ".codex-auto-resume-installing"
        self.assertTrue((home / marker).is_file())
        done = scratch.install(stage, *flags, **env)
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assertFalse((home / marker).exists())
        self.assertFalse((home / "app" / marker).exists())
        proofs.InstallerProofs.assert_rust_installed(self, edition, stage)
        if route == "change":
            with sqlite3.connect(advanced) as db:
                self.assertEqual(db.execute("SELECT * FROM armed").fetchall(), [])
            db.close()
        after = scratch.snapshot()
        for name, data in before.items():
            self.assertEqual(after[name], data, name)
        words = self.setups()[-1]
        # After setup completed, even a first install is a repair. Never enable
        # again or re-enter an edition where the person can now make choices.
        completed = anchor in ("Remove-SignInLeft", "Set-DesktopShortcut", "$null = Invoke-Setup @('doctor')")
        self.assertEqual("--keep-state" in words, route != "first" or completed)
        self.assertNotIn("--watcher-was-stopped", words)
        self.assertEqual("--edition-from standard" in words, route == "change" and not completed)


class FirstInstallRunAgain(Installs):
    """INST-1: a first installation that did not finish, run again as the installer says to, is taken for an update of one
    that did: install.ps1 reads `$upgrade` from app\\ being there. Setup gets --keep-state --watcher-was-stopped, so the
    start at sign-in is never registered and the watcher is left stopped, under exit 0."""

    def assert_watched(self, done):
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assertTrue(self.scratch.registered().get("run"), "no start at sign-in: " + self.said(done))
        self.assertEqual(self.scratch.running_as(), "rust", self.said(done))

    def test_a_first_install_whose_setup_failed_run_again_ends_with_a_watcher(self):
        stage = self.stage("standard")
        first = self.scratch.install(stage, "-Silent", CAR_DOUBLE_FAIL="core:setup")
        self.assertEqual(first.returncode, 1, self.said(first))
        self.assertFalse(self.scratch.registered().get("run"))
        self.assert_watched(self.scratch.install(stage, "-Silent"))

    def test_a_first_install_cut_off_at_its_setup_and_run_again_ends_with_a_watcher(self):
        stage = self.stage("standard")
        self.cut_off_at_setup(stage)
        self.assert_watched(self.scratch.install(stage, "-Silent"))


class FirstInstallHalfCopied(Installs):
    """INST-2: a copy that fails part way on a first installation leaves the half-copied app\\ behind and says "The existing
    installation was put back; nothing was changed." An advanced archive's half copy then reads as the standard edition, and
    the same archive run again - what that line tells the person to do - is refused as an edition change (exit 14)."""

    def half_copy(self, edition: str):
        stage = self.stage(edition)
        return stage, self.install_with_a_held_file(stage)

    def test_a_failed_first_copy_leaves_no_half_program_and_does_not_say_one_was_put_back(self):
        _, first = self.half_copy("standard")
        self.assertNotIn("The existing installation was put back", first.stdout, "there was none")
        self.assertFalse((self.scratch.home / "app").exists(), "a half-copied app\\ was left as if it were installed")

    def test_an_advanced_archive_run_again_after_a_failed_first_copy_is_not_an_edition_change(self):
        stage, _ = self.half_copy("advanced")
        again = self.scratch.install(stage, "-Silent")
        self.assertNotEqual(again.returncode, 14, self.said(again))
        self.assertEqual(again.returncode, 0, self.said(again))


class UpdateRunAgain(Installs):
    """INST-3: an update whose setup failed after the running watcher was stopped, run again as its last lines say. The
    second run sees no watcher, so it says the person had it stopped and leaves it so - where the start at sign-in is off."""

    def test_a_watcher_stopped_by_a_failed_update_runs_after_the_update_is_run_again(self):
        stage = self.stage("standard")
        self.assertEqual(self.scratch.install(stage, "-Silent", "-SkipStartup").returncode, 0)
        self.assertEqual(self.scratch.running_as(), "rust")
        first = self.scratch.install(stage, "-Silent", CAR_DOUBLE_FAIL="core:setup")
        self.assertEqual(first.returncode, 1, self.said(first))
        self.assertIn("or run this again.", first.stdout)
        again = self.scratch.install(stage, "-Silent")
        self.assertEqual(again.returncode, 0, self.said(again))
        self.assertEqual(self.scratch.running_as(), "rust", self.said(again))


class UpdatePutBack(Installs):
    """An update whose copy fails puts the installation back whole. That one is finished: a record left there would have
    Install another version refuse on an installation nothing is wrong with."""

    def records(self) -> list:
        name = ".codex-auto-resume-installing"
        return [str(path) for path in (self.scratch.home / name, self.scratch.home / "app" / name) if path.exists()]

    def test_an_installation_put_back_whole_is_a_finished_one(self):
        stage = self.stage("standard")
        self.assertEqual(self.scratch.install(stage, "-Silent", "-SkipStartup").returncode, 0)
        failed = self.install_with_a_held_file(stage)
        self.assertIn("The existing installation was put back", failed.stdout, self.said(failed))
        self.assertEqual(self.scratch.running_as(), "rust", self.said(failed))
        self.assertEqual(self.records(), [], self.said(failed))

    def test_an_unfinished_one_put_back_stays_unfinished(self):
        stage = self.stage("standard")
        self.assertEqual(self.scratch.install(stage, "-Silent", "-SkipStartup").returncode, 0)
        self.assertEqual(self.scratch.install(stage, "-Silent", CAR_DOUBLE_FAIL="core:setup").returncode, 1)
        failed = self.install_with_a_held_file(stage)
        self.assertEqual(len(self.records()), 2, self.said(failed))
        again = self.scratch.install(stage, "-Silent")
        self.assertEqual(again.returncode, 0, self.said(again))
        self.assertEqual((self.scratch.running_as(), self.records()), ("rust", []), self.said(again))


class EditionChangeRunAgain(Installs):
    """INST-4: a change to the advanced edition whose setup did not complete, run again: the program files are the advanced
    ones already, so the run is no edition change and setup is never told --edition-from standard. Entering the advanced
    edition is what starts every advanced feature off; without it, what an earlier advanced installation left armed in
    config\\advanced comes back on."""

    def test_the_second_run_still_tells_setup_the_edition_it_came_from(self):
        standard, advanced = self.stage("standard"), self.stage("advanced")
        self.assertEqual(self.scratch.install(standard, "-Silent").returncode, 0)
        proofs.add_state(self.scratch, "advanced")  # what an earlier advanced installation left
        first = self.scratch.install(advanced, "-Silent", "-AllowEditionChange", CAR_DOUBLE_FAIL="core:setup")
        self.assertEqual(first.returncode, 1, self.said(first))
        self.assertIn("--edition-from standard", self.setups()[-1])
        again = self.scratch.install(advanced, "-Silent", "-AllowEditionChange")
        self.assertEqual(again.returncode, 0, self.said(again))
        self.assertIn("--edition-from standard", self.setups()[-1], self.said(again))

    def test_a_first_advanced_install_over_kept_data_run_again_still_enters_the_edition(self):
        standard, advanced = self.stage("standard"), self.stage("advanced")
        self.assertEqual(self.scratch.install(standard, "-Silent").returncode, 0)
        proofs.add_state(self.scratch, "advanced")
        gone = self.scratch.install(standard, "-Silent", "-Uninstall")
        self.assertEqual(gone.returncode, 0, self.said(gone))
        first = self.scratch.install(advanced, "-Silent", CAR_DOUBLE_FAIL="core:setup")
        self.assertEqual(first.returncode, 1, self.said(first))
        self.assertIn("--edition-from standard", self.setups()[-1])
        again = self.scratch.install(advanced, "-Silent")
        self.assertEqual(again.returncode, 0, self.said(again))
        self.assertIn("--edition-from standard", self.setups()[-1], self.said(again))

    def test_returning_advanced_choices_survive_setup_consuming_the_edition_note(self):
        stage = self.stage("advanced")
        home = self.scratch.home
        config = home / "config"
        (config / "advanced").mkdir(parents=True)
        (config / ".owned-by-codex-auto-resume").touch()
        note = config / "edition-left.txt"
        note.write_text("advanced", encoding="ascii")
        cut = self.scratch.install(stage, "-Silent", "-SkipStartup", CAR_DOUBLE_FAIL="core:setup")
        self.assertEqual(cut.returncode, 1, self.said(cut))
        note.unlink()  # real setup consumes the note before attempting startup registration
        done = self.scratch.install(stage, "-Silent")
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assertEqual(self.setups()[-1], "setup --no-startup")
        self.assertIsNone(self.scratch.registered().get("run"))
        self.assertEqual(self.scratch.running_as(), "rust")


class PurgeAfterACutOffMigration(Installs):
    """INST-5: a migration from v0.6.26 cut off at its setup, then removed with its data: the `.migrating` copies at the
    root of the home are on no removal list, so they and the folder stay after "Removed, including settings"."""

    v0626_installed = proofs.InstallerProofs.v0626_installed

    def test_nothing_of_the_installation_is_left(self):
        self.v0626_installed("standard")
        rust = self.stage("standard")
        self.cut_off_at_setup(rust)
        gone = self.scratch.install(rust, "-Silent", "-Uninstall", "-Purge")
        self.assertEqual(gone.returncode, 0, self.said(gone))
        self.assertIn("Removed, including settings and recovery history.", gone.stdout)
        home = self.scratch.home
        left = sorted(str(path.relative_to(home)) for path in home.rglob("*")) if home.exists() else []
        self.assertEqual(left, [], self.said(gone))


class UninstallStoppedByAHeldFile(Installs):
    """INST-9: an uninstall that finds a file of app\\ held stops, says "run this again", and keeps its entry in Settings >
    Apps for that. The entry starts CodexAutoResumeSettings.exe, which the uninstall removed before it looked at app\\, so
    Windows' Uninstall button starts nothing from then on."""

    def test_the_entry_kept_for_the_retry_still_starts_something(self):
        stage = self.stage("standard")
        done = self.scratch.install(stage, "-Silent")
        self.assertEqual(done.returncode, 0, self.said(done))
        # Open for reading and shared for reading and writing, as an editor or a virus scan holds it: not to be deleted.
        with open(self.scratch.home / "app" / "LICENSE", "rb"):
            stopped = self.scratch.install(stage, "-Silent", "-Uninstall")
        self.assertEqual(stopped.returncode, 1, self.said(stopped))
        self.assertIn("run this again", stopped.stdout, self.said(stopped))
        entries = self.scratch.registered()["entries"]
        self.assertEqual(list(entries), ["CodexAutoResume"], "the entry is kept for the retry")
        program = review9.program_of(entries["CodexAutoResume"]["UninstallString"])
        self.assertTrue(program.is_file(), "the entry starts %s, which is gone\n%s" % (program, self.said(stopped)))
        kept = self.scratch.home / "uninstall/install.ps1"
        self.assertTrue(kept.is_file())
        self.assertTrue((self.scratch.home / "app/bin/codex-auto-resume.exe").is_file())
        again = self.scratch.powershell(
            "& '%s' -Silent -Uninstall; exit $LASTEXITCODE" % str(kept).replace("'", "''"))
        self.assertEqual(again.returncode, 0, self.said(again))
        self.assertFalse(self.scratch.registered()["entries"])


class UninstallAfterACutOffCopy(Installs):
    """INST-10: an update cut off between its move-aside and its copy leaves app\\ and runtime\\ under their `.old-` names
    with the journal. An uninstall from the archive then finds "No installed runtime", skips the core's part though the
    archive carries a core that could do it, sweeps the set-aside trees and says "Removed." with exit 0: the start at
    sign-in and the link handler stay, naming programs that are gone."""

    def test_no_registration_outlives_the_program(self):
        stage = self.stage("standard")
        done = self.scratch.install(stage, "-Silent")
        self.assertEqual(done.returncode, 0, self.said(done))
        self.scratch.stop()  # the update stops the watcher first
        home = self.scratch.home
        moved = [{"name": name, "target": str(home / name), "movedAside": str(home / (name + ".old-20261222101500"))}
                 for name in ("app", "runtime")]
        (home / ".codex-auto-resume-install-journal.json").write_text(
            json.dumps({"version": 1, "written": "2026-12-22T10:15:00+09:00", "home": str(home), "copied": False,
                        "moved": moved}), encoding="utf-8")
        for entry in moved:
            os.rename(entry["target"], entry["movedAside"])
        gone = self.scratch.install(stage, "-Silent", "-Uninstall")
        self.assertEqual(gone.returncode, 0, self.said(gone))
        self.assertIn("Removed.", gone.stdout, self.said(gone))
        self.assertFalse((home / "app.old-20261222101500").exists())
        registry = self.scratch.registered()
        self.assertEqual({name: registry.get(name) for name in ("run", "protocol")}, {"run": None, "protocol": None},
                         self.said(gone))


@unittest.skipUnless(older_route.ON_WINDOWS, "the bootstrap is PowerShell on Windows")
class PickRefusedAfterItsConversion(older_route.Scratch):
    """INST-7: "Install another version" converts the state for the older version, then looks at the watcher once more. Where
    that look answers that a watcher runs (one started since) or cannot be told, the pick ends 15 with "Nothing was
    installed." and leaves the state converted - every other failure after the conversion puts the state back
    (Restore-AfterFailedPick)."""

    def test_the_converted_state_is_put_back_or_said(self):
        text = older_route.BOOTSTRAP_PS1
        start = text.index("    $older = Stop-WatcherBeforeOlder -Home_ $installHome")
        region = text[start:text.index("    if ($older -ceq 'stopped') {", start)]
        done = older_route.run_file(
            "Set-StrictMode -Version 2.0\n$ExitPickRefused = 15\n$Pick = $true\n$installHome = 'x'\n$unpacked = 'x'\n"
            "$NoStartup = $false\n$installed = '0.6.28'\n$converted = 'converted 3 1 0 0 0'\n$pickBackup = 'x'\n"
            "$pickSince = Get-Date\n$pickKeptCopy = 'x'\n$pickWatcherStopped = $false\n"
            "function Fail { param([string]$T) Write-Host $T }\nfunction Step { param([string]$T) Write-Host $T }\n"
            "function Stop-WatcherBeforeOlder { param($Home_, $Unpacked) return 'watcher-running' }\n"
            "function Restore-AfterFailedPick { Write-Host 'PUT BACK'; return 'restored' }\n" + region, self.root)
        self.assertEqual(done.returncode, 15, done.stdout)
        self.assertTrue("PUT BACK" in done.stdout or "convert" in done.stdout, done.stdout)


@unittest.skipUnless(older_route.ON_WINDOWS, "install.ps1 is Windows PowerShell")
class UninstallRunAgain(unittest.TestCase):
    """INST-8: an uninstall that keeps the data and stops after the core's part - Codex would not let go of the plugin, a
    file was held - says "run this again". The core already took the start at sign-in away in the first run, so the second
    run's line does not name it and Save-SignInLeft writes `off` over the `on` of the first: the reinstall's window then
    starts "Run at Windows sign-in" off for a person who had it on."""

    def test_the_second_run_keeps_the_choice_the_first_one_read(self):
        home = Path(tempfile.mkdtemp(prefix="car-bughunt-signin-"))
        self.addCleanup(shutil.rmtree, home, True)
        (home / "config").mkdir()
        save = "Save-SignInLeft -Said @('%s') -Config (Join-Path $OwnedHome 'config')\n"
        code, output = signin.run_ps(
            save % "removed: login autostart value, notification sender identity, start menu entry"
            + "[Console]::WriteLine([IO.File]::ReadAllText((Join-Path $OwnedHome 'config\\sign-in-left.txt')).Trim())\n"
            + save % "removed: nothing (already clean)", home)  # car-bin cli.rs cmd_uninstall, with nothing left to remove
        self.assertEqual((code, output.strip()), (0, "on"), output)
        self.assertEqual((home / "config" / "sign-in-left.txt").read_bytes(), b"on\r\n")


@unittest.skipUnless(older_route.ON_WINDOWS, "install.ps1 is Windows PowerShell")
class HomeWithABracket(unittest.TestCase):
    """INST-11: Windows PowerShell's Get-Item -LiteralPath of a path that is not there, below a folder whose name holds
    `[1]`, gives nothing instead of an error. Resolve-Canonical goes on with that nothing and throws, so an installation
    root there (CODEX_AUTO_RESUME_PLUGIN_HOME) cannot be installed into - tests/test_installer_literal_paths.py says a
    `[` is a character."""

    def test_a_path_not_there_yet_below_a_bracket_is_resolved(self):
        folder = Path(tempfile.mkdtemp(prefix="car-bughunt-bracket-"))
        self.addCleanup(shutil.rmtree, folder, True)
        home = folder / "inst[1]"
        home.mkdir()
        code, output = signin.run_ps("[Console]::WriteLine((Resolve-Canonical (Join-Path $OwnedHome 'app')))\n", home)
        self.assertEqual((code, output.strip().lower().endswith("inst[1]\\app")), (0, True), output)


if __name__ == "__main__":
    unittest.main()
