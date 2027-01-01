"""What a second reading of the installer found: folders that are somebody's, an edition entered
with features still armed, an uninstall that stops half way, and the start at sign-in a person switched off.

Every test runs install.ps1 whole on a scratch home, as tests/test_bughunt_install.py does, with its stand-ins. Nothing here
shows a window, touches the real install, its registry values or its watcher, or reaches the network.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import sqlite3
import sys
import tempfile
import unittest

_TESTS = str(Path(__file__).resolve().parent)
if _TESTS not in sys.path:
    sys.path.insert(0, _TESTS)

import test_bughunt_install as bughunt  # noqa: E402
import test_installer_signin_kept as signin  # noqa: E402
import test_rust_install as proofs  # noqa: E402

COPIED = "setup:before"  # every file is in place, and nothing of the new version has been set up


class Installs(bughunt.Installs):
    def ok(self, stage: Path, *switches: str, **env):
        done = self.scratch.install(stage, "-Silent", *switches, **env)
        self.assertEqual(done.returncode, 0, self.said(done))
        return done

    def words(self, name: str) -> list:
        return [words for words in self.scratch.calls("core") if words.split(" ")[0] == name]


class SomebodysFolder(Installs):
    """A home that holds a folder named as Windows would open ours is refused, and nothing in it goes."""

    def test_a_folder_the_installer_would_replace_or_delete_is_refused(self):
        stage = self.stage("standard")
        home = self.scratch.home
        for name in ("App", "runtimes"):
            with self.subTest(name):
                theirs = home / name / "notes.txt"
                theirs.parent.mkdir(parents=True)
                theirs.write_text("somebody's", encoding="ascii")
                done = self.scratch.install(stage, "-Silent")
                self.assertEqual(done.returncode, 1, self.said(done))
                self.assertIn("nothing was installed", done.stdout)
                self.assertEqual([str(path.relative_to(home)) for path in home.rglob("*") if path.is_file()],
                                 [os.path.join(name, "notes.txt")])
                self.assertIn("         " + name + "\n", done.stdout, "it names what it met")
                theirs.unlink()
                theirs.parent.rmdir()

    def test_a_marker_alone_does_not_make_the_folders_beside_it_ours(self):
        # The setup program claims a root before install.ps1 starts, and an installation that stopped early leaves the
        # marker: neither says that an `app` there is this program's.
        stage = self.stage("standard")
        home = self.scratch.home
        home.mkdir(parents=True)
        (home / ".owned-by-codex-auto-resume").write_text("Created by codex-auto-resume.", encoding="ascii")
        for name in ("App", "Runtime", "runtimes", "notes.old-2025"):
            with self.subTest(name):
                theirs = home / name / "deep" / "notes.txt"
                theirs.parent.mkdir(parents=True)
                theirs.write_text("somebody's", encoding="ascii")
                done = self.scratch.install(stage, "-Silent")
                self.assertEqual(done.returncode, 1, self.said(done))
                self.assertIn("         " + name + "\n", done.stdout)
                self.assertEqual(theirs.read_text(encoding="ascii"), "somebody's")
                self.assertEqual(sorted(path.name for path in home.iterdir()), [".owned-by-codex-auto-resume", name])
                theirs.unlink()
                theirs.parent.rmdir()
                theirs.parent.parent.rmdir()
        (home / "runtimes").mkdir()
        self.ok(stage)
        self.assertTrue((home / "runtimes").is_dir(), "a first installation deletes no runtimes folder")


class AdvancedEntered(Installs):
    """What an earlier advanced installation left armed is off before a file of the advanced
    edition is in place, so nothing that starts it - the next sign-in, an uninstall and a reinstall - finds it on."""

    def setUp(self):
        super().setUp()
        self.standard, self.advanced = self.stage("standard"), self.stage("advanced")
        self.armed = self.scratch.home / "config" / "advanced" / "armed"

    def arm(self):
        self.armed.parent.mkdir(parents=True, exist_ok=True)
        self.armed.write_text("on", encoding="ascii")

    def test_a_restart_between_the_copy_and_setup_finds_every_feature_off(self):
        self.ok(self.standard)
        self.arm()
        self.cut(self.advanced, COPIED, "-AllowEditionChange")
        self.assertTrue(self.scratch.registered()["run"], "the sign-in value starts what is in app\\bin now")
        self.assertFalse(self.armed.exists(), "the advanced watcher would run what was left armed")

    def test_an_uninstall_after_that_restart_does_not_bring_them_back(self):
        self.ok(self.standard)
        self.arm()
        self.cut(self.advanced, COPIED, "-AllowEditionChange")
        self.ok(self.advanced, "-Uninstall")
        self.assertEqual((self.scratch.home / "config/edition-left.txt").read_text(encoding="ascii").strip(), "advanced")
        self.ok(self.advanced)
        self.assertFalse(self.armed.exists())

    def test_over_kept_data_of_the_standard_edition_too(self):
        self.ok(self.standard)
        self.arm()
        self.ok(self.standard, "-Uninstall")
        self.cut(self.advanced, COPIED)
        self.assertFalse(self.armed.exists())

    def test_where_they_cannot_be_turned_off_nothing_is_installed(self):
        self.ok(self.standard)
        self.arm()
        before = self.scratch.snapshot()
        done = self.scratch.install(self.advanced, "-Silent", "-AllowEditionChange", CAR_DOUBLE_FAIL="core:enter-edition")
        self.assertEqual(done.returncode, 1, self.said(done))
        self.assertIn("nothing was installed", done.stdout)
        proofs.InstallerProofs.assert_rust_installed(self, "standard", self.standard)
        self.assertEqual(self.scratch.snapshot(), before)
        self.assertEqual(self.scratch.running_as(), "rust", "the watcher that was stopped runs again")
        self.ok(self.advanced, "-AllowEditionChange")
        self.assertFalse(self.armed.exists())

    def test_the_same_edition_keeps_its_choices(self):
        self.ok(self.advanced)
        self.arm()
        self.ok(self.advanced)
        self.assertTrue(self.armed.exists(), "a repair")
        self.ok(self.advanced, "-Uninstall")
        self.ok(self.advanced)
        self.assertTrue(self.armed.exists(), "the same edition coming back (K2)")
        self.assertEqual(self.words("enter-edition"), [])


class UninstallCutShort(Installs):
    """An uninstall that stops half way can always be run again to its end."""

    def kept(self, *switches: str):
        """The installation's own uninstaller, as Settings > Apps runs it: with no archive beside it."""
        kept = str(self.scratch.home / "uninstall" / "install.ps1").replace("'", "''")
        return self.scratch.powershell("& '%s' -Silent -Uninstall %s; exit $LASTEXITCODE" % (kept, " ".join(switches)))

    def left(self) -> list:
        home = self.scratch.home
        return sorted(str(path.relative_to(home)) for path in home.rglob("*")) if home.exists() else []

    def test_the_entry_in_settings_removes_what_a_cut_off_update_had_moved_aside(self):
        """The core that was installed stands in the folder the update moved it to, and no other one is there."""
        home = self.scratch.home
        for aside, half in ((("app", "runtime"), False), (("app",), False), (("app", "runtime"), True)):
            with self.subTest(aside=aside, half=half):
                self.ok(self.stage("standard"))
                self.scratch.stop()
                # An earlier update's own, which something held: not the one that was installed.
                (home / "app.old-20261221101500" / "bin").mkdir(parents=True)
                for name in aside:
                    (home / name).rename(home / (name + ".old-20261222101500"))
                if half:
                    (home / "app" / "assets").mkdir(parents=True)
                gone = self.kept("-Purge")
                self.assertEqual(gone.returncode, 0, self.said(gone))
                self.assertEqual(self.left(), [], self.said(gone))
                registry = self.scratch.registered()
                self.assertEqual((registry["entries"], registry.get("run"), registry.get("protocol")), ({}, None, None))

    def test_an_installation_with_no_core_anywhere_is_not_taken_away(self):
        self.ok(self.stage("standard"))
        self.scratch.stop()
        shutil.rmtree(self.scratch.home / "app")
        (self.scratch.home / "app.old-20261222101500").mkdir()
        before = self.left()
        refused = self.kept()
        self.assertEqual(refused.returncode, 1, self.said(refused))
        self.assertIn("nothing can be verified", refused.stdout)
        self.assertEqual(self.left(), before)

    def test_the_entry_in_settings_finishes_one_a_restart_ended_after_the_core_was_gone(self):
        stage = self.stage("standard")
        self.ok(stage)
        kept = self.scratch.home / "uninstall" / "install.ps1"
        whole = kept.read_bytes()
        anchor = b"            if ($stuck.Count -gt 0 -and $retryNeeds -contains $programEntry.Name) { continue }\r\n"
        self.assertEqual(whole.count(anchor), 1)
        # The power goes after the last entry of app\\ - its bin, the core - has gone.
        kept.write_bytes(whole.replace(
            anchor, b"            if ($programEntry.Name -eq 'bin') { $null = Remove-OwnedItem $programEntry.FullName; "
            b"[Environment]::Exit(86) }\r\n" + anchor))
        cut = self.kept("-Purge")
        self.assertEqual(cut.returncode, 86, self.said(cut))
        kept.write_bytes(whole)
        self.assertFalse((self.scratch.home / "app" / "bin").exists())
        self.assertTrue(self.scratch.registered()["entries"], "Settings > Apps still lists it")
        again = self.kept("-Purge")
        self.assertEqual(again.returncode, 0, self.said(again))
        self.assertEqual((self.scratch.registered()["entries"], self.left()), ({}, []), self.said(again))

    def test_a_missing_core_alone_is_not_an_uninstall_to_finish(self):
        # An antivirus took the core away: the watcher may run and the registrations are there, so nothing is removed.
        stage = self.stage("standard")
        self.ok(stage)
        core = self.scratch.home / "app" / "bin" / "codex-auto-resume.exe"
        core.unlink()
        before = self.left()
        done = self.kept()
        self.assertEqual(done.returncode, 1, self.said(done))
        self.assertIn("nothing can be verified or removed", done.stdout)
        self.assertEqual(self.left(), before)

    def test_a_purge_a_held_file_stopped_still_knows_an_old_home_as_its_own(self):
        stage = self.stage("standard")
        self.ok(stage)
        home = self.scratch.home
        (home / ".owned-by-codex-auto-resume").unlink()
        self.assertTrue((home / "config" / ".owned-by-codex-auto-resume").is_file(), "known by its config folder, as older ones")
        with open(home / "app" / "LICENSE", "rb"):
            stopped = self.scratch.install(stage, "-Silent", "-Uninstall", "-Purge",
                                           CODEX_AUTO_RESUME_TEST_CORE_SCRIPT=self.purging())
        self.assertEqual(stopped.returncode, 1, self.said(stopped))
        self.assertFalse((home / "config" / ".owned-by-codex-auto-resume").exists())
        again = self.scratch.install(stage, "-Silent", "-Uninstall", "-Purge")
        self.assertEqual((again.returncode, self.left()), (0, []), self.said(again))

    def purging(self) -> str:
        """The core's own purge takes config\\'s marker (car-config owned_state_files); the double's leaves it."""
        wrapper = self.scratch.folder / "purging_core.py"
        wrapper.write_text(
            "import sys\nsys.path.insert(0, %r)\nimport install_double\nargs = sys.argv[1:]\n"
            "code = install_double.main(args)\n"
            "if args[:1] == ['uninstall'] and '--purge' in args:\n"
            "    (install_double.home_path() / 'config/.owned-by-codex-auto-resume').unlink(missing_ok=True)\n"
            "sys.exit(code)\n" % _TESTS, encoding="utf-8")
        return str(wrapper)


class SignInChoice(Installs):
    """An installation over kept data does not turn "Run at Windows sign-in" back
    on where a person had it off, unless they are asked again. A first installation still turns it on. A
    progress window is no answer."""

    ASKED = {"CODEX_AUTO_RESUME_SETUP_SIGN_IN_ANSWERED": "1"}

    def runs_at_sign_in(self) -> bool:
        return bool(self.scratch.registered().get("run"))

    def switch_off(self):
        """As the Dashboard's switch does: the Run value goes."""
        data = self.scratch.registered()
        data["run"] = None
        self.scratch.registry.write_text(json.dumps(data), encoding="utf-8")

    def uninstalled(self, stage: Path, on: bool):
        """An uninstall that keeps the data, and its note as the core's lines make it."""
        self.ok(stage)
        if not on:
            self.switch_off()
        self.ok(stage, "-Uninstall")
        self.assertFalse(self.runs_at_sign_in())
        self.assertEqual((self.scratch.home / "config/sign-in-left.txt").read_text(encoding="ascii").strip(),
                         "on" if on else "off")

    def test_a_reinstall_over_kept_data_keeps_it_off_in_both_editions(self):
        for edition in ("standard", "advanced"):
            with self.subTest(edition):
                stage = self.stage(edition)
                self.uninstalled(stage, on=False)
                done = self.ok(stage)
                self.assertFalse(self.runs_at_sign_in(), self.said(done))
                self.assertIn("Run at Windows sign-in stays off", done.stdout)
                self.assertEqual(self.scratch.running_as(), "rust", "the watcher itself runs, as after any installation")
                self.assertFalse((self.scratch.home / "config/sign-in-left.txt").exists(), "the note was read")
                self.ok(stage, "-Uninstall", "-Purge")

    def test_a_reinstall_keeps_it_on_where_it_was_on(self):
        stage = self.stage("standard")
        self.uninstalled(stage, on=True)
        done = self.ok(stage)
        self.assertTrue(self.runs_at_sign_in(), self.said(done))
        self.assertNotIn("stays off", done.stdout)

    def test_a_first_installation_and_one_after_a_purge_turn_it_on(self):
        stage = self.stage("standard")
        self.ok(stage)
        self.assertTrue(self.runs_at_sign_in())
        self.switch_off()
        self.ok(stage, "-Uninstall", "-Purge")
        self.ok(stage)
        self.assertTrue(self.runs_at_sign_in(), "nothing of the earlier choice was kept")

    def test_a_run_without_silent_asks_nobody_either(self):
        stage = self.stage("standard")
        self.uninstalled(stage, on=False)
        done = self.scratch.install(stage)
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assertFalse(self.runs_at_sign_in(), self.said(done))

    def test_an_update_and_a_repair_leave_it_as_it_is(self):
        stage = self.stage("standard")
        self.ok(stage)
        self.ok(stage)
        self.assertTrue(self.runs_at_sign_in())
        self.switch_off()
        self.ok(stage)
        self.assertFalse(self.runs_at_sign_in())

    def test_the_setup_windows_answer_is_taken_whatever_it_was_before(self):
        stage = self.stage("standard")
        self.uninstalled(stage, on=False)
        self.ok(stage, **self.ASKED)
        self.assertTrue(self.runs_at_sign_in(), "ticked")
        self.ok(stage, "-Uninstall")
        self.ok(stage, "-SkipStartup", **self.ASKED)
        self.assertFalse(self.runs_at_sign_in(), "unticked")

    def test_a_first_installation_run_again_keeps_the_answer_it_had(self):
        stage = self.stage("standard")
        for counted in ({}, {"CODEX_AUTO_RESUME_PROGRESS_LINES": "1"}):
            with self.subTest(**counted):
                self.cut(stage, COPIED, "-SkipStartup")
                done = self.ok(stage, **counted)
                self.assertFalse(self.runs_at_sign_in(), self.said(done))
                self.ok(stage, "-Uninstall", "-Purge")
        self.cut(stage, COPIED, "-SkipStartup")
        self.ok(stage, **self.ASKED)
        self.assertTrue(self.runs_at_sign_in(), "asked again, and ticked")


@unittest.skipUnless(bughunt.older_route.ON_WINDOWS, "install.ps1 is Windows PowerShell")
class Records(unittest.TestCase):
    def setUp(self):
        self.home = Path(tempfile.mkdtemp(prefix="car-rev-records-"))
        self.addCleanup(shutil.rmtree, self.home, True)
        (self.home / "config").mkdir()

    def test_no_off_is_written_where_nothing_is_known(self):
        # An `off` keeps a later installation from starting at sign-in.
        note = self.home / "config" / "sign-in-left.txt"
        for said in ("warning: Cannot read the current user's Run key",
                     "kept the login autostart value: it starts a different installation, not this one"):
            code, output = signin.run_ps("Save-SignInLeft -Said @('%s','removed: start menu entry') "
                                         "-Config (Join-Path $OwnedHome 'config')\n" % said.replace("'", "''"), self.home)
            self.assertEqual(code, 0, output)
            self.assertFalse(note.exists(), said)

    def test_the_state_an_interrupted_pick_converted_goes_back_before_the_new_version_opens_it(self):
        # Where the bootstrap hands over to the setup program and holds no lock of its own.
        config = self.home / "config"
        state, copy = config / "state.sqlite", config / "state.v5-backup-20261208T120000Z.sqlite"
        record = self.home / ".codex-auto-resume-pick.json"

        def put(path: Path, schema: int, word: str) -> None:
            path.unlink(missing_ok=True)
            proofs.write_store(path, schema, "CREATE TABLE said (word TEXT)", "INSERT INTO said VALUES ('%s')" % word)

        def said() -> str:
            store = sqlite3.connect(state)
            try:
                return store.execute("SELECT word FROM said").fetchone()[0]
            finally:
                store.close()

        for name, schema, installed, known, wanted in (
                ("interrupted", 3, "0.6.29", False, "whole"), ("a watcher opened it since", 5, "0.6.29", False, "converted"),
                ("another version is installed", 3, "0.6.10", False, "converted"),
                ("an earlier pick's copy", 3, "0.6.29", True, "converted")):
            with self.subTest(name):
                put(state, schema, "converted")
                put(copy, 5, "whole")
                body = ("Set-StrictMode -Version 2.0\n$RemovalNote = 'x'\n$PickRecord = '.codex-auto-resume-pick.json'\n"
                        "$item = Get-Item -LiteralPath (Join-Path $OwnedHome 'config\\%s')\n"
                        "$known = @(); if ($%s) { $known = @($item.Name + '|' + $item.LastWriteTimeUtc.Ticks + '|' + $item.Length) }\n"
                        "[IO.File]::WriteAllText((Join-Path $OwnedHome $PickRecord), "
                        "(ConvertTo-Json @{ installed = '0.6.29'; stopped = $false; before = $known; change = (Get-StateForm (Join-Path $OwnedHome 'config/state.sqlite') -Change) }))\n"
                        "Restore-PickedState -Root $OwnedHome -Installed '%s'\n" % (copy.name, str(known).lower(), installed))
                code, output = signin.run_ps(body, self.home)
                self.assertEqual(code, 0, output)
                self.assertEqual(said(), wanted, output)
                self.assertTrue(record.is_file(), "until the installation is set up")
                self.assertFalse((config / "state.sqlite.restoring").exists())
        # When an installation asks for it: car-deploy, interrupted_pick_rechecks_counter_and_writers.

    def test_a_stale_record_never_comes_true_again(self):
        # A first installation's record, a complete tree an older installer put there since, and a new run that
        # ends between its two writes. What is installed is a finished installation, not that first one.
        code, output = signin.run_ps(r"""
Set-StrictMode -Version 2.0
$pendingPath = Join-Path $OwnedHome '.codex-auto-resume-installing'
$AppDir = Join-Path $OwnedHome 'app'
$installTag = Join-Path $AppDir '.codex-auto-resume-installing'
$SkipStartup = $true
Save-PendingInstall -From $null -Running $false -Version ''
$null = [IO.Directory]::CreateDirectory((Join-Path $AppDir '.codex-plugin'))
[IO.File]::WriteAllText((Join-Path $AppDir '.codex-plugin\plugin.json'), '{}')
if (Get-PendingInstall $OwnedHome) { throw 'the stale record counts before the run' }
$whole = (Get-Command Set-InstallTag).ScriptBlock
function Set-InstallTag { & $whole; throw 'cut' }
$held = [IO.File]::Open($pendingPath, 'Open', 'Read', 'None')
try { Save-PendingInstall -From standard -Running $true -Version '0.6.28' } catch { } finally { $held.Dispose() }
$now = Get-PendingInstall $OwnedHome
if ($now -and $now.From -ceq 'first') { throw 'the stale first installation is true again' }
""", self.home, bughunt.WRITER)
        self.assertEqual(code, 0, output)


if __name__ == "__main__":
    unittest.main()
