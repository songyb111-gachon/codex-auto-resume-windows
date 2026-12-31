"""The shortcut on the Desktop the setup window offers on its Finish page, off unless a person ticks it (the maintainer, 2026-11-02, 11-05 and 11-07).

The Desktop is the person's, not a singleton of ours, so what is held here is mostly what it may not do:

* WriterTests - the real shortcut.py against a Desktop of the test's own: the same thing as the Start Menu entry, and
  only a shortcut at the exact name with its target inside this installation is ever replaced or removed.
* WindowsDesktopTests - the folder is the one Windows names, not one under %USERPROFILE%. Reads only.
* EngineTests - the core's install leaves the Desktop alone, its uninstall takes ours whichever answer was given about
  the data, and the installer's setup command says what became of it by its exit code.
* ScriptTests - install.ps1 asks about the Desktop only when it was told to, and what fails there fails nothing.
* SourceTests - Finish page catalog keys. The native flow and window tests cover shortcut changes.

NOTHING HERE MAY REACH THE REAL DESKTOP. `[Environment]::GetFolderPath` and SHGetKnownFolderPath ignore a scratch
USERPROFILE, so every test that makes or removes a shortcut sets shortcut.DESKTOP_ENV, and setUp proves it took; the module
also compares the real Desktop's entry, read only, before and after.
"""
from __future__ import annotations

from scripts.build import ref26
import contextlib
import hashlib
import importlib.util
import io
import json
import logging
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
LOCALES = ROOT / "src" / "codex_auto_resume" / "locales"
_BUILD = str(ROOT / "scripts" / "build")
if _BUILD not in sys.path:
    sys.path.insert(0, _BUILD)

import languages  # noqa: E402
from test_add_remove import Launcher  # noqa: E402
from test_cli import FakeWinreg  # noqa: E402
from setup_native import source as native_source  # noqa: E402

from codex_auto_resume import cli, config, pwsh, shortcut, startup  # noqa: E402
from codex_auto_resume.commands.install import make_desktop_shortcut  # noqa: E402

WINDOWS = os.name == "nt"
POWERSHELL = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32" / "WindowsPowerShell" / "v1.0" / "powershell.exe"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
INSTALL_PS1 = (ROOT / "src" / "setup" / "python" / "install.ps1").read_text(encoding="utf-8")
BOOTSTRAP = (ROOT / "scripts" / "bootstrap.ps1").read_text(encoding="utf-8")
DESKTOP = native_source("shortcut", "platform")
ENGLISH = json.loads((ROOT / "src" / "codex_auto_resume" / "locales" / "en.json").read_text(encoding="utf-8"))
LABEL = ENGLISH["installer.done.desktop_shortcut"]
KEEP_LABEL = ENGLISH["installer.done.desktop_shortcut_keep"]

_real_before = None


def _the_real_entry():
    saved = os.environ.pop(shortcut.DESKTOP_ENV, None)
    try:
        link = shortcut.desktop_path()
    finally:
        if saved is not None:
            os.environ[shortcut.DESKTOP_ENV] = saved
    try:
        return None if link is None else (link.stat().st_mtime_ns, hashlib.sha256(link.read_bytes()).hexdigest())
    except OSError:
        return None


def setUpModule():
    global _real_before
    _real_before = _the_real_entry()


def tearDownModule():
    if _the_real_entry() != _real_before:
        raise AssertionError("these tests changed the shortcut on this PC's real Desktop")


def _plugin_setup():
    module = sys.modules.get("plugin_setup_desktop_test")
    if module is None:
        spec = importlib.util.spec_from_file_location("plugin_setup_desktop_test", ROOT / "scripts" / "plugin_setup.py")
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        sys.modules["plugin_setup_desktop_test"] = module
    return module


class Scratch(unittest.TestCase):
    """A Desktop, a Start Menu and an installation of the test's own."""

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        base = Path(self.temp.name).resolve()
        self.desktop = base / "Desktop"
        self.desktop.mkdir()
        self.home = base / "home"
        self.home.mkdir()
        self.window = self.home / "CodexAutoResumeSettings.exe"
        self.window.write_bytes(b"MZ this is not a real program")
        self.icon = self.home / "codex-auto-resume.ico"
        self.icon.write_bytes(b"\0\0\1\0")
        self.base = base
        guard = patch.dict(os.environ, {shortcut.DESKTOP_ENV: str(self.desktop), "APPDATA": str(base / "AppData")})
        guard.start()
        self.addCleanup(guard.stop)
        self.assertEqual(shortcut.desktop_path(), self.desktop / shortcut.SHORTCUT_NAME, "not on a scratch Desktop")
        self.link = self.desktop / shortcut.SHORTCUT_NAME

    def read(self, link: Path) -> dict:
        script = ("$l = (New-Object -ComObject WScript.Shell).CreateShortcut($env:CAR_LINK); "
                  "ConvertTo-Json @{ target = $l.TargetPath; icon = $l.IconLocation; arguments = $l.Arguments; "
                  "folder = $l.WorkingDirectory; description = $l.Description }")
        done = subprocess.run([str(POWERSHELL), "-NoProfile", "-NonInteractive", "-Command", script],
                              capture_output=True, env=dict(os.environ, CAR_LINK=str(link)),
                              creationflags=NO_WINDOW, timeout=120)
        self.assertEqual(done.returncode, 0, done.stderr[-500:])
        return json.loads(done.stdout.decode("utf-8", "replace"))

    def someone_elses(self, target: Path, name: str = shortcut.SHORTCUT_NAME) -> Path:
        """A shortcut a person made, at `name` on the Desktop."""
        link = self.desktop / name
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(b"MZ")
        script = ("$l = (New-Object -ComObject WScript.Shell).CreateShortcut($env:CAR_LINK); "
                  "$l.TargetPath = $env:CAR_TARGET; $l.Save()")
        done = subprocess.run([str(POWERSHELL), "-NoProfile", "-NonInteractive", "-Command", script], capture_output=True,
                              env=dict(os.environ, CAR_LINK=str(link), CAR_TARGET=str(target)),
                              creationflags=NO_WINDOW, timeout=120)
        self.assertEqual(done.returncode, 0, done.stderr[-500:])
        self.assertTrue(link.is_file())
        return link


@unittest.skipUnless(WINDOWS and POWERSHELL.is_file(), "the shortcut is a Windows .lnk")
class WriterTests(Scratch):
    def test_it_opens_what_the_start_menu_entry_opens_with_the_same_name_and_icon(self):
        paths = config.Paths(self.home)
        make_desktop_shortcut(paths)
        self.assertEqual([item.name for item in self.desktop.iterdir()], ["Codex Auto Resume.lnk"])
        from codex_auto_resume.commands.install import _what_the_entry_opens
        shortcut.install(**_what_the_entry_opens(paths))
        self.assertEqual(shortcut.shortcut_path().name, self.link.name)
        self.assertEqual(self.read(self.link), self.read(shortcut.shortcut_path()))
        self.assertEqual(Path(self.read(self.link)["target"]).name, "CodexAutoResumeSettings.exe")
        self.assertIn("codex-auto-resume.ico", self.read(self.link)["icon"])
        self.assertIn(startup.AUMID.encode("utf-16-le"), self.link.read_bytes(), "the same identity as the Start Menu's")

    def test_ours_is_replaced_and_removed_and_removing_twice_is_nothing(self):
        make_desktop_shortcut(config.Paths(self.home))
        make_desktop_shortcut(config.Paths(self.home))
        self.assertTrue(self.link.is_file())
        self.assertTrue(shortcut.uninstall_desktop(self.home))
        self.assertFalse(self.link.exists())
        self.assertFalse(shortcut.uninstall_desktop(self.home))

    def test_a_shortcut_with_our_name_pointing_elsewhere_is_never_touched(self):
        link = self.someone_elses(self.base / "theirs" / "program.exe")
        before = link.read_bytes()
        with self.assertRaises(shortcut.DesktopTaken):
            make_desktop_shortcut(config.Paths(self.home))
        self.assertFalse(shortcut.uninstall_desktop(self.home))
        self.assertEqual(link.read_bytes(), before)

    def test_a_folder_that_only_begins_like_the_installation_is_not_inside_it(self):
        link = self.someone_elses(self.base / "home-other" / "CodexAutoResumeSettings.exe")
        before = link.read_bytes()
        self.assertFalse(shortcut.uninstall_desktop(self.home))
        self.assertEqual(link.read_bytes(), before)

    def test_another_name_is_never_touched_even_with_its_target_inside(self):
        link = self.someone_elses(self.window, "Codex Auto Resume - Copy.lnk")
        before = link.read_bytes()
        self.assertFalse(shortcut.uninstall_desktop(self.home))
        make_desktop_shortcut(config.Paths(self.home))
        self.assertTrue(shortcut.uninstall_desktop(self.home))
        self.assertEqual(link.read_bytes(), before)

    def test_a_file_the_shell_cannot_read_is_not_ours(self):
        self.link.write_bytes(b"not a shortcut")
        self.assertFalse(shortcut.uninstall_desktop(self.home))
        with self.assertRaises(shortcut.DesktopTaken):
            make_desktop_shortcut(config.Paths(self.home))
        self.assertEqual(self.link.read_bytes(), b"not a shortcut")

    def test_what_it_would_open_must_be_inside_the_installation(self):
        with self.assertRaises(shortcut.ShortcutError):
            shortcut.install_desktop(self.home, target=self.base / "elsewhere.exe")
        self.assertEqual(list(self.desktop.iterdir()), [])

    def test_a_desktop_that_is_not_there_is_said_and_writes_nothing(self):
        with patch.dict(os.environ, {shortcut.DESKTOP_ENV: str(self.base / "gone")}):
            with self.assertRaises(shortcut.ShortcutError):
                make_desktop_shortcut(config.Paths(self.home))
        self.assertFalse((self.base / "gone").exists())

    def test_its_values_travel_beside_a_constant_script(self):
        (self.home / "O\u2019Brien.exe").write_bytes(b"MZ")
        self.link.write_bytes(b"x")
        with patch.object(pwsh, "run", return_value=3) as run:
            self.assertFalse(shortcut.uninstall_desktop(self.home))
        script, values = run.call_args.args
        self.assertEqual(script, shortcut._READER)
        self.assertEqual(values["LNK"], self.link)
        self.assertNotIn("Save", shortcut._READER, "reading a shortcut saves nothing")


@unittest.skipUnless(WINDOWS and POWERSHELL.is_file(), "Windows' known folder")
class WindowsDesktopTests(unittest.TestCase):
    """Reads only, and the one place these tests look at the real Desktop."""

    def test_it_is_the_folder_windows_names_whatever_the_profile_variable_says(self):
        environment = {key: value for key, value in os.environ.items() if key != shortcut.DESKTOP_ENV}
        with tempfile.TemporaryDirectory() as scratch, patch.dict(os.environ, dict(environment, USERPROFILE=scratch), clear=True):
            found = shortcut.desktop_dir()
            self.assertIsNotNone(found)
            self.assertNotIn(os.path.normcase(scratch), os.path.normcase(str(found)))
        done = subprocess.run([str(POWERSHELL), "-NoProfile", "-NonInteractive", "-Command",
                               "[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false; "
                               "[Environment]::GetFolderPath('DesktopDirectory')"],
                              capture_output=True, creationflags=NO_WINDOW, timeout=120)
        self.assertEqual(os.path.normcase(done.stdout.decode("utf-8").strip()), os.path.normcase(str(found)))

    def test_nothing_builds_it_from_the_profile(self):
        source = (ref26.source("src/codex_auto_resume") / "shortcut.py").read_text(encoding="utf-8")
        body = source[source.index("def desktop_dir"):source.index("def desktop_path")]
        self.assertIn("SHGetKnownFolderPath", body)
        for word in ('"USERPROFILE"', "Path.home", '"Desktop"', "expanduser"):
            self.assertNotIn(word, body)
        self.assertIn("SHGetKnownFolderPath(&FOLDERID_Desktop", DESKTOP)
        self.assertNotIn("USERPROFILE", DESKTOP.split("fn desktop_dir(")[1].split("\n}")[0])

    def test_the_two_languages_say_one_name_and_one_variable(self):
        self.assertIn('pub const SHORTCUT_NAME: &str = "%s";' % shortcut.SHORTCUT_NAME, DESKTOP)
        self.assertIn('pub const DESKTOP_ENV: &str = "%s";' % shortcut.DESKTOP_ENV, DESKTOP)


@unittest.skipUnless(WINDOWS and POWERSHELL.is_file(), "the shortcut is a Windows .lnk")
class EngineTests(Scratch):
    def setUp(self):
        super().setUp()
        guards = [patch.object(startup, "_winreg", return_value=FakeWinreg()),
                  patch.object(startup, "register_aumid", return_value=True),
                  patch.object(startup, "unregister_aumid", return_value=False),
                  patch.object(shortcut, "install", return_value=True),
                  patch.object(shortcut, "uninstall", return_value=False),
                  patch.dict(os.environ, {"LOCALAPPDATA": str(self.base / "none"), "CODEX_HOME": str(self.base / "codex"),
                                          config.ENV_HOME: str(self.home)})]
        for guard in guards:
            guard.start()
            self.addCleanup(guard.stop)
        # Runs before the folder goes: an open log file holds it on Windows.
        self.addCleanup(self.close_the_logs)

    @staticmethod
    def close_the_logs():
        logger = logging.getLogger("codex_auto_resume")
        for handler in list(logger.handlers):
            logger.removeHandler(handler)
            handler.close()

    def run_cli(self, *arguments):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = cli.main(["--home", str(self.home), *arguments])
        return code, out.getvalue()

    def test_the_cores_install_leaves_the_desktop_as_it_is(self):
        self.assertEqual(self.run_cli("install")[0], 0)
        self.assertEqual(list(self.desktop.iterdir()), [], "none is made unasked")
        make_desktop_shortcut(config.Paths(self.home))
        before = (self.link.stat().st_mtime_ns, self.link.read_bytes())
        self.assertEqual(self.run_cli("install")[0], 0)
        self.assertEqual((self.link.stat().st_mtime_ns, self.link.read_bytes()), before, "one that is there stays")

    def test_uninstall_removes_ours_whichever_answer_about_the_data(self):
        for words in (["--keep-state", "--keep-logs"], []):
            with self.subTest(words):
                make_desktop_shortcut(config.Paths(self.home))
                code, out = self.run_cli("uninstall", *words)
                self.assertEqual(code, 0, out)
                self.assertFalse(self.link.exists(), out)
                self.assertIn("desktop shortcut", out)

    def test_uninstall_removes_ours_though_the_notification_identity_is_anothers(self):
        make_desktop_shortcut(config.Paths(self.home))
        with patch.object(startup, "notification_identity_owner", return_value=False):
            code, out = self.run_cli("uninstall", "--keep-state")
        self.assertEqual(code, 0, out)
        self.assertFalse(self.link.exists(), out)

    def test_uninstall_leaves_anothers_and_goes_on_past_one_it_cannot_read(self):
        link = self.someone_elses(self.base / "theirs" / "program.exe")
        before = link.read_bytes()
        code, out = self.run_cli("uninstall", "--keep-state")
        self.assertEqual((code, link.read_bytes()), (0, before), out)
        self.assertNotIn("desktop shortcut", out)
        # Amended for the Rust core (tests/tag_amendments.json, class W-d): pwsh.run is patched in this process, which the Rust core's PowerShell never is;
        # the Rust twin is src/rust/crates/car-bin/tests/twin_desktop_uninstall.rs.
        if os.environ.get("CODEX_AR_CORE") == "rust":
            self.skipTest("a check the Rust core cannot be asked; twin: src/rust/crates/car-bin/tests/twin_desktop_uninstall.rs")
        with patch.object(pwsh, "run", return_value=1):
            code, out = self.run_cli("uninstall", "--keep-state")
        self.assertEqual((code, link.read_bytes()), (0, before), out)
        self.assertIn("warning:", out)

    def test_the_setup_command_says_what_became_of_it_by_its_code(self):
        bridge = _plugin_setup()
        def run(*words):
            with patch.dict(os.environ, {bridge.ENV_RUNTIME_HOME: str(self.home)}), contextlib.redirect_stdout(io.StringIO()):
                return bridge.main(["desktop-shortcut", *words])
        self.assertEqual(run("remove"), 0, "nothing there to remove is no failure")
        self.assertEqual(run("make"), 0)
        self.assertTrue(self.link.is_file())
        self.assertEqual(run("remove"), 0)
        self.assertFalse(self.link.exists())
        self.someone_elses(self.base / "theirs" / "program.exe")
        self.assertEqual(run("make"), bridge.EXIT_DESKTOP_TAKEN)
        self.assertEqual(run("remove"), 0)
        self.assertTrue(self.link.is_file(), "someone else's stays")
        self.link.unlink()
        with patch.dict(os.environ, {shortcut.DESKTOP_ENV: str(self.base / "gone")}):
            self.assertEqual(run("make"), bridge.EXIT_ERROR)


@unittest.skipUnless(WINDOWS and POWERSHELL.is_file(), "install.ps1 is Windows PowerShell")
class ScriptTests(unittest.TestCase):
    VOICE = ("function Ok   { param([string]$m) Write-Host ('  [ok] ' + $m) }\n"
             "function Warn { param([string]$m) Write-Host ('  [!]  ' + $m) }\n"
             "function Fail { param([string]$m) Write-Host ('  [x]  ' + $m); $script:Failed = $true }\n")

    def run_function(self, make: bool, remove: bool, code: int):
        """Set-DesktopShortcut as install.ps1 has it, with the setup step stood in for."""
        start = INSTALL_PS1.index("function Set-DesktopShortcut")
        function = INSTALL_PS1[start:INSTALL_PS1.index("\n}", start) + 2]
        with tempfile.TemporaryDirectory() as folder:
            calls = Path(folder) / "calls.txt"
            source = ("Set-StrictMode -Version 2.0\n$ErrorActionPreference = 'Stop'\n" + self.VOICE +
                      "function Invoke-Setup { param([string[]]$Arguments)\n"
                      "    Add-Content -LiteralPath $env:CAR_CALLS -Value (@($Arguments) -join ' ')\n"
                      "    return [int]$env:CAR_CODE }\n"
                      "$script:Failed = $false\n$DesktopShortcut = $%s\n$NoDesktopShortcut = $%s\n"
                      % ("true" if make else "false", "true" if remove else "false") +
                      function + "\nSet-DesktopShortcut\nWrite-Host ('failed=' + $script:Failed)\nexit 0\n")
            script = Path(folder) / "probe.ps1"
            script.write_text(source, encoding="utf-8-sig")
            done = subprocess.run([str(POWERSHELL), "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", str(script)],
                                  capture_output=True, encoding="locale", errors="replace", timeout=120, creationflags=NO_WINDOW,
                                  env=dict(os.environ, CAR_CALLS=str(calls), CAR_CODE=str(code)))
            said = calls.read_text(encoding="utf-8").split("\n")[0].strip() if calls.is_file() else None
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn("failed=False", done.stdout, "what fails here fails nothing")
        return said, done.stdout

    def test_asked_about_nothing_it_never_goes_near_the_desktop(self):
        self.assertEqual(self.run_function(False, False, 0)[0], None)

    def test_each_switch_is_its_own_word(self):
        self.assertEqual(self.run_function(True, False, 0)[0], "desktop-shortcut make")
        self.assertEqual(self.run_function(False, True, 0)[0], "desktop-shortcut remove")

    def test_what_it_could_not_do_is_said_in_the_lines_the_finish_page_reads(self):
        lines = native_source("lines")
        taken_line = lines.split('pub const TAKEN: &str = "')[1].split('"')[0]
        failed_line = lines.split('pub const FAILED: &str = "')[1].split('"')[0]
        self.assertIn(taken_line, self.run_function(True, False, 3)[1])
        self.assertIn(failed_line, self.run_function(True, False, 1)[1])
        self.assertIn(failed_line, self.run_function(False, True, 1)[1])
        self.assertNotIn("[!]", self.run_function(True, False, 0)[1])

    def test_it_runs_after_setup_succeeded_and_never_in_the_uninstall(self):
        self.assertEqual(INSTALL_PS1.count("\n    Set-DesktopShortcut"), 1)
        at = INSTALL_PS1.index("\n    Set-DesktopShortcut")
        self.assertLess(INSTALL_PS1.index("Fail 'Setup did not complete."), at)
        self.assertLess(at, INSTALL_PS1.index("Step 'Checking the installation'"))

    def test_the_switches_are_install_ps1s_and_reach_a_run_outside_another_app(self):
        gate = INSTALL_PS1.index("$outsideCode = Resolve-OutsideRun")
        words = INSTALL_PS1[INSTALL_PS1.index("$outsideSwitches = @("):gate]
        for switch in ("DesktopShortcut", "NoDesktopShortcut"):
            self.assertRegex(INSTALL_PS1, r"param\(\s[\s\S]*\[switch\]\$%s\b" % switch)
            self.assertIn("'%s'" % switch, words)
        self.assertLess(INSTALL_PS1.index("if ($DesktopShortcut -and $NoDesktopShortcut)"), gate,
                        "asking for both stops before anything has happened")

    def test_install_cmd_passes_it_on_and_with_silent_asks_nothing(self):
        code, _, runs = Launcher(self, "Install.cmd").run("-Silent", "-DesktopShortcut", code=0)
        self.assertEqual((code, runs), (0, ["ran: -Silent -DesktopShortcut"]))

    def test_no_update_and_no_pick_passes_it(self):
        for word in ("DesktopShortcut", "desktop-shortcut"):
            self.assertNotIn(word, BOOTSTRAP, "an update with no setup window creates nothing and removes nothing")

    @unittest.skipIf(languages.generated_ko_branch(), "the generated ko branch's GUIDE.md is the Korean guide")
    def test_it_is_documented_beside_silent(self):
        guide = (ROOT / "docs" / "GUIDE.md").read_text(encoding="utf-8")
        silent = guide.index("`-Silent` installs without a question")
        self.assertLess(silent, guide.index("`-DesktopShortcut`"))
        self.assertLess(guide.index("`-DesktopShortcut`"), guide.index("From v0.6.16 an installation also appears"))
        self.assertIn("`-NoDesktopShortcut`", guide)


class SourceTests(unittest.TestCase):
    def test_the_word_is_a_finish_key_in_every_language_and_not_an_options_key(self):
        locales = sorted(LOCALES.glob("*.json"))
        self.assertEqual(len(locales), 22)
        for path in locales:
            with self.subTest(path.stem):
                catalog = json.loads(path.read_text(encoding="utf-8"))
                self.assertIn("installer.done.desktop_shortcut", catalog)
                self.assertIn("installer.done.desktop_shortcut_keep", catalog, "v0.6.23: the Keep words")
                self.assertNotIn("installer.options.desktop_shortcut", catalog)
                if path.stem != "en":
                    self.assertNotEqual(catalog["installer.done.desktop_shortcut_keep"], KEEP_LABEL, "translated")
                    self.assertNotEqual(catalog["installer.done.desktop_shortcut_keep"],
                                        catalog["installer.done.desktop_shortcut"], "and not the Add words")
        self.assertEqual(LABEL, "Add a shortcut to the desktop")
        self.assertEqual(KEEP_LABEL, "Keep the shortcut on the desktop")
