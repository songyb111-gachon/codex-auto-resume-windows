"""Exercise only the transaction steps, against inert temporary trees."""
from pathlib import Path
import re
import tempfile
import unittest

from test_standards_fk import ROOT, document_languages, isolated


INSTALL = (ROOT / "src/setup/rust/install.ps1").read_text(encoding="utf-8")


def definitions(*names, source=INSTALL):
    return "\n".join(re.search(r"(?ms)^function " + name + r" .*?^}", source).group()
                     for name in names) + "\n"


def part(start, end):
    return INSTALL[INSTALL.index(start):INSTALL.index(end, INSTALL.index(start))]


class Repair(unittest.TestCase):
    def test_replan_protects_the_original_after_interrupted_setup(self):
        code = definitions("Write-CopyJournal", "Restore-InterruptedCopy", "Resolve-MigratingCopies") + r"""
Set-StrictMode -Version 2
$ErrorActionPreference = 'Stop'
function Step {}
function Warn {}
function Ok {}
function Test-PathInside { $true }
function Resolve-Canonical($path) { [IO.Path]::GetFullPath($path) }
function Remove-OwnedItem($path) { throw $path }
$OwnedHome = $InstallHome = $PWD.Path
$AppDir = Join-Path $OwnedHome 'app'
$RunDir = Join-Path $OwnedHome 'runtime'
$Journal = Join-Path $OwnedHome 'journal'
$upgrade = $true
$pending = @{ From = 'standard'; Running = $true }
$watcherWasRunning = $true
$script:WatcherStoppedForUpdate = $false
$fromPython = $previousWatcherStillRunning = $false
$plan = @()
foreach ($tree in 'app','runtime') {
    $dst = Join-Path $OwnedHome $tree
    $plan += @{src=$tree; dst=$dst; aside=$dst+'.old-20260101123456'}
}
Write-CopyJournal -Path $Journal -Root $OwnedHome -Entries $plan -Copied
$claimedAside = Restore-InterruptedCopy -Path $Journal -Root $OwnedHome
""" + part("    # And the copies a migration cut short", "    # Hand over from") + part(
            "    # Replace only the program directories", "    $pairs = @(") + r"""
foreach ($target in $AppDir,$RunDir) { [IO.File]::ReadAllText((Join-Path $target 'version')) }
[IO.File]::ReadAllText((Join-Path $OwnedHome 'codex-auto-resume.ico'))
$script:WatcherStoppedForUpdate
"""
        with tempfile.TemporaryDirectory() as folder:
            base = Path(folder)
            for tree in ("app", "runtime"):
                for suffix, value in (("", "new"), (".old-20260101123456", "old")):
                    path = base / (tree + suffix)
                    path.mkdir()
                    (path / "version").write_text(value, encoding="ascii")
            for suffix, value in (("", "new"), (".migrating", "old")):
                (base / ("codex-auto-resume.ico" + suffix)).write_text(value, encoding="ascii")
            self.assertEqual(isolated(code, folder), ["old"] * 3 + ["True"])

    def test_one_original_tree_is_enough_and_a_failed_first_copy_is_fatal(self):
        code = r"""
$ErrorActionPreference = 'Stop'
$OwnedHome = $PWD.Path
$AppDir = Join-Path $OwnedHome 'app'
$RunDir = Join-Path $OwnedHome 'runtime'
$Journal = Join-Path $OwnedHome 'journal'
$upgrade = $true
$fromPython = $watcherWasRunning = $false
$moved = @(@{from=$AppDir+'.old'; to=$AppDir})
$script:MigrationAdded = @()
function Remove-OwnedItem { $true }
""" + part("    $script:SetupNeverRan = $true", "    # The settings window") + r"""
$canRestore
$script:MigrationAdded -contains $RunDir
"""
        with tempfile.TemporaryDirectory() as folder:
            self.assertEqual(isolated(code, folder), ["True", "True"])

    def test_first_copy_fails_if_the_window_cannot_be_installed(self):
        code = r"""
$InstallHome = $Payload = $PWD.Path
$rootFiles = @('dashboard')
$canRestore = $false
function Copy-Item { throw 'locked' }
function Move-Item {}
function Fail {}
& {
""" + part("    foreach ($name in $rootFiles) {\n        $source", "    foreach ($stale") + r"""
'continued'
}
"""
        with tempfile.TemporaryDirectory() as folder:
            self.assertNotIn("continued", isolated(code.replace("exit 1", "return"), folder))

    def test_root_backup_and_restoration_errors_cannot_report_success(self):
        code = definitions("Save-MigratedFile", "Resolve-MigratingCopies") + r"""
$ErrorActionPreference = 'Stop'
$OwnedHome = $PWD.Path
function Warn {}
function Ok {}
function Test-PathInside { $true }
function Copy-Item { throw 'locked' }
function Move-Item { throw 'locked' }
try { Save-MigratedFile (Join-Path $OwnedHome 'icon'); 'overwritten' } catch { 'stopped' }
try { Resolve-MigratingCopies -PythonInstalled $true; 'lost' } catch { 'kept' }
"""
        with tempfile.TemporaryDirectory() as folder:
            for name in ("icon", "codex-auto-resume.ico.migrating"):
                (Path(folder) / name).write_bytes(b"old")
            self.assertEqual(isolated(code, folder), ["stopped", "kept"])
        undo = definitions("Undo-Migration")
        self.assertIn("return 'partial'", undo[undo.index("foreach ($kept"):])

    def test_plugin_changes_follow_commit_on_repairs(self):
        register = INSTALL.index("Invoke-Codex $codex @('plugin', 'add'")
        commit = INSTALL.index("if ($canRestore) { Complete-Migration")
        if register < commit:
            self.assertIn("$registerPlugin = {", INSTALL[:register])
            self.assertNotIn("& $registerPlugin", INSTALL[:commit].replace(
                "if (-not $canRestore) { & $registerPlugin }", ""))
            self.assertIn("if ($canRestore) { & $registerPlugin }", INSTALL[commit:])

    def test_accounts_removal_follows_commit(self):
        self.assertLess(INSTALL.index("if ($canRestore) { Complete-Migration"),
                        INSTALL.index("$null = Remove-SavedAccounts"))

    def test_a_lost_app_keeps_its_decision_across_two_attempts(self):
        code = definitions("Save-PendingInstall", "Get-PendingInstall", "Set-InstallTag") + r"""
Set-StrictMode -Version 2
$ErrorActionPreference = 'Stop'
$OwnedHome = $PWD.Path
$pendingPath = Join-Path $OwnedHome '.codex-auto-resume-installing'
$AppDir = Join-Path $OwnedHome 'app'
$installTag = Join-Path $AppDir '.codex-auto-resume-installing'
$upgrade = $editionChange = $fromPython = $watcherWasRunning = $SkipStartup = $false
$script:SignInAnswered = $false
$edition = 'standard'
$installedVersion = ''
$origin = 'first'
function Get-SignInLeft {}
foreach ($pass in 1,2) {
    $pending = Get-PendingInstall $OwnedHome
""" + part("    # Remember a new database", "    # An uninstall that stopped") + part(
            "    $setupArgs = @('setup')", "    # 2 means everything was done") + r"""
    $setupArgs -join ' '
}
"""
        with tempfile.TemporaryDirectory() as folder:
            config = Path(folder) / "config"
            config.mkdir()
            (config / "state.sqlite").write_bytes(b"kept")
            self.assertEqual(isolated(code, folder), ["setup --keep-state --watcher-was-stopped"] * 2)

    def test_downgrade_version_is_separate_from_the_engine_handover(self):
        bootstrap = (ROOT / "scripts/bootstrap.ps1").read_text(encoding="utf-8")
        code = definitions("Get-InstalledVersion", source=bootstrap) + r"""
$installHome = $PWD.Path
$foundVersion = Get-InstalledVersion $installHome
$foundEdition = 'standard'
""" + bootstrap[bootstrap.index("            $expected = @{ version"):bootstrap.index(
            "            $gate = Join-Path $unpacked")] + r"""
$foundVersion
'gate=' + $expected.version
"""
        with tempfile.TemporaryDirectory() as folder:
            plugin = Path(folder) / "app/.codex-plugin"
            plugin.mkdir(parents=True)
            (plugin / "plugin.json").write_text('{"version":"1.2.3"}', encoding="ascii")
            self.assertEqual(isolated(code, folder), ["1.2.3", "gate="])


class Evidence(unittest.TestCase):
    def test_labels_alone_cannot_verify_a_recovery(self):
        import json
        from unittest.mock import patch
        from test_standards_fk import make_release, rust_release

        source = ROOT / make_release.REQUIRED_APP_FILES[0]
        entry = json.loads(source.read_bytes())["engines"][0]
        claim = entry["capabilities"]["engine_present"]
        citation = claim["evidence"][0]
        original = json.loads((ROOT / citation).read_bytes())
        with tempfile.TemporaryDirectory() as folder, patch.object(rust_release, "ROOT", Path(folder)):
            baseline = Path(folder) / "data.json"
            baseline.write_text(json.dumps({"engines": [{"version": entry["version"],
                                "capabilities": {"engine_present": claim}}]}), encoding="utf-8")
            path = Path(folder) / citation
            path.parent.mkdir(parents=True)
            for change in ({"records": []}, {"format": "old"}, {"capabilities": {
                    "engine_present": {**original["capabilities"]["engine_present"], "confirmed": 0}}},
                    {"records": [dict(row, delivered_at=None) for row in original["records"]]}):
                with self.subTest(field=list(change)):
                    path.write_text(json.dumps({**original, **change}), encoding="utf-8")
                    with self.assertRaisesRegex(SystemExit, "invalid compatibility evidence"):
                        rust_release.check_evidence(baseline)


class Guides(unittest.TestCase):
    def test_codex_keeps_saved_messages(self):
        for suffix, korean in document_languages():
            phrase = ("Codex에서는 직접 입력과 대화별 메시지를 유지합니다" if korean else
                      "Codex keeps Custom and per-conversation messages")
            with self.subTest(name="GUIDE" + suffix):
                guide = (ROOT / "docs" / ("GUIDE" + suffix)).read_text(encoding="utf-8")
                self.assertGreaterEqual(guide.count(phrase), 2)

    def test_all_actions_need_a_known_single_session(self):
        for suffix, korean in document_languages():
            for title, en, ko in (("GUIDE", "for Shut down, nobody else", "시스템 종료라면 이 PC에 다른 사람"),
                                  ("FEATURE_MATRIX", "nobody else is signed in (shut down)", "(시스템 종료라면) 다른 사람")):
                with self.subTest(name=title + suffix):
                    text = (ROOT / "docs" / (title + suffix)).read_text(encoding="utf-8")
                    self.assertNotIn(ko if korean else en, text)


class Revalidation(unittest.TestCase):
    def setUp(self):
        from codex_auto_resume.control import actions
        from rustdiff.coreproxy import control

        # The published implementation predates these notes. Ask car-control with
        # the same store, home, clock and wake signal as the reference fixture.
        self.native = control.Mixin.__coreproxy_install__(actions.ActionsMixin)

    def test_restoring_attempts_with_recovery_on_or_off_keeps_the_checks(self):
        import test_control as fixture
        for enabled in (True, False):
            with self.subTest(enabled=enabled):
                case = fixture.BudgetTests()
                case.setUp()
                try:
                    case.exhaust()
                    with fixture.Store(case.paths.state_dir) as store:
                        store.set_thread_enabled(fixture.THREAD, enabled)
                    answer = self.native.reset_recovery_budget(case.control, fixture.KEY)
                    self.assertIn("every safety check still applies", answer["note"] or "")
                    self.assertEqual("switch it on" in answer["note"], not enabled)
                finally:
                    case.tearDown()

    def test_no_usage_read_keeps_the_checks(self):
        import test_control as fixture
        from unittest.mock import patch
        from codex_auto_resume.control import actions
        for why in (None, *actions._NOT_CHECKED_NOTES):
            with self.subTest(why=why):
                case = fixture.ControlTestCase()
                case.setUp()
                try:
                    case.register()
                    with fixture.Store(case.paths.state_dir) as store:
                        store.update(fixture.KEY, reset_at=4102444800.)
                        store.set_enabled(why != "paused", 100.)
                        store.set_thread_enabled(fixture.THREAD, why != "conversation_off")
                        store.set_observe_only(why == "observe_only")
                    if why == "quiet_hours":
                        case.control.update_settings({"quiet_hours_start": "00:00", "quiet_hours_end": "23:00"})
                    if why == "offline":
                        case.control.update_settings({"wait_for_network": True})
                    from rustdiff.coreproxy import control
                    world = dict(control._world(case.control), now=946728000., internet=False)
                    with patch.object(control, "_world", return_value=world), patch.object(
                            actions.WakeEvent, "signal", return_value=False):
                        answer = self.native.request_retry_now(case.control, fixture.KEY)
                    self.assertEqual(answer["usage_check"], why or "not_running")
                    self.assertIn("every safety check still applies", answer["note"])
                finally:
                    case.tearDown()


class MotionRedraw(unittest.TestCase):
    def test_only_the_language_that_differs_gets_one_fresh_render(self):
        import sys
        from unittest.mock import MagicMock, patch
        with patch.object(sys, "path", [str(ROOT / "scripts/build"), *sys.path]):
            import motion_fidelity as check
        shots, window = MagicMock(), MagicMock()
        shots.MANIFEST.read_text.return_value = "{}"
        shots.ROOT = ROOT
        shots.read_png.return_value = (10, 10, b"")
        window.render.return_value = {"client": [10, 10]}
        window.pictures.return_value = [(0, None, None)]
        for recovered in (True, False):
            window.render.reset_mock()
            with self.subTest(recovered=recovered), patch.dict(sys.modules, {
                    "motion_window": window, "make_screenshots": shots
            }), patch.object(check, "still_path", return_value=ROOT / "example.png"), patch.object(
                    check, "compare", return_value={"passed": True}), patch.object(
                    check, "compare_dialog", side_effect=[{"passed": x} for x in (True, False, recovered)]):
                result = check.check(Path("unused"), Path("work"))
                self.assertEqual([list(call.args[1]["forms"]) for call in window.render.call_args_list],
                                 [["en"], ["ko"], ["ko"]])
                self.assertEqual(result["ko/dialog"]["passed"], recovered)
