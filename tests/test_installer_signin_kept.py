r"""A reinstall after an uninstall that kept the data keeps the "Run at Windows sign-in" choice (v0.6.27-beta.4:
the switch defaulted on although the
installation had not started at sign-in, for the choice lived only in the Run value the uninstall removes).

* src/setup/rust/install.ps1 Save-SignInLeft writes config\sign-in-left.txt (`on`/`off`) from the engine's
  `removed:` line after an uninstall that keeps the data - lifted out of the script and run against scratch folders (no
  registry, no engine, no Codex).
* The Rust carrier and the installation read that same sign-in record, and the installation takes it away once it is set
  up again (car-deploy `retained_answers_follow_the_installed_script`: every answer, and the record gone after it).
"""
from __future__ import annotations

import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

_HERE = str(Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)

from setup_native import source  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
INSTALL = ROOT / "src" / "setup" / "rust" / "install.ps1"
INSTALL_PS1 = INSTALL.read_text(encoding="utf-8")
SYSTEM = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32"
POWERSHELL = SYSTEM / "WindowsPowerShell" / "v1.0" / "powershell.exe"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
WINDOWS = os.name == "nt"

# Every function install.ps1 defines, lifted by the parser and defined, nothing of the script run.
LIFT = r"""
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
$errors = $null
$ast = [System.Management.Automation.Language.Parser]::ParseFile($env:CAR_SCRIPT, [ref]$null, [ref]$errors)
if ($errors -and $errors.Count) { throw 'the script does not parse' }
foreach ($node in $ast.FindAll({ param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] }, $true)) {
    Invoke-Expression $node.Extent.Text
}
$SignInLeftName = 'sign-in-left.txt'
$OwnedHome = $env:CAR_HOME
"""


def run_ps(body: str, home: Path, script: Path = INSTALL) -> tuple[int, str]:
    done = subprocess.run([str(POWERSHELL), "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command",
                           LIFT + body], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8",
                          errors="replace", timeout=180, creationflags=NO_WINDOW,
                          env=dict(os.environ, CAR_SCRIPT=str(script), CAR_HOME=str(home)))
    return done.returncode, done.stdout


@unittest.skipUnless(WINDOWS and POWERSHELL.is_file(), "install.ps1 is Windows PowerShell")
class InstallerRecordTests(unittest.TestCase):
    def setUp(self):
        self.home = Path(tempfile.mkdtemp(prefix="car-signin-"))
        (self.home / "config").mkdir()
        self.record = self.home / "config" / "sign-in-left.txt"

    def tearDown(self):
        shutil.rmtree(self.home, ignore_errors=True)

    def save(self, *said: str) -> tuple[int, str]:
        lines = ",".join("'%s'" % line.replace("'", "''") for line in said) or "@()"
        return run_ps("Save-SignInLeft -Said @(%s) -Config (Join-Path $OwnedHome 'config')\n" % lines, self.home)

    def test_a_removed_login_autostart_value_is_kept_as_on(self):
        code, output = self.save("stopped the watcher", "removed: login autostart value, start menu entry",
                                 "kept your settings and pending recoveries in X")
        self.assertEqual(code, 0, output)
        self.assertEqual(self.record.read_bytes(), b"on\r\n")

    def test_an_uninstall_that_removed_no_autostart_value_is_kept_as_off(self):
        code, output = self.save("removed: notification sender identity, start menu entry")
        self.assertEqual(code, 0, output)
        self.assertEqual(self.record.read_bytes(), b"off\r\n")

    def test_no_removed_line_leaves_no_record(self):
        code, output = self.save("a watcher is still running")
        self.assertEqual(code, 0, output)
        self.assertFalse(self.record.exists())

    def test_no_config_folder_leaves_no_record(self):
        shutil.rmtree(self.home / "config")
        code, output = self.save("removed: login autostart value")
        self.assertEqual(code, 0, output)
        self.assertFalse((self.home / "config").exists())


class InstallerSourceTests(unittest.TestCase):
    def test_the_uninstall_keeps_the_choice_only_where_it_keeps_the_data(self):
        start = INSTALL_PS1.index("if ($Uninstall) {")
        branch = INSTALL_PS1[start:INSTALL_PS1.index("$codex = Get-CodexCli", start)]
        self.assertIn("if (-not $Purge) { Save-SignInLeft -Said @($script:SetupLines) -Config (Join-Path $OwnedHome 'config') }",
                      branch)

    def test_the_record_is_taken_away_after_the_new_setup_has_run(self):
        setup = source("forward/setup", "deploy")
        self.assertGreater(setup.index("self.store.forget_notes();"),
                           setup.index("self.begin(Committing", setup.index("fn commit(")))
        self.assertIn("let _ = self.home.retire(SIGN_IN);", source("records/left", "deploy"))

    def test_the_window_and_the_installer_name_the_same_file(self):
        self.assertIn('small(&config.join("sign-in-left.txt")).as_deref()', source("look"))
        self.assertIn("$SignInLeftName = 'sign-in-left.txt'", INSTALL_PS1)
        self.assertIn(r'pub const SIGN_IN: &str = r"config\sign-in-left.txt";', source("records/left", "deploy"))
