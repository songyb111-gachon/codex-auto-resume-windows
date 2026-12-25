r"""A reinstall of the advanced edition over the data an advanced installation kept says its features come back as they
were left (v0.6.27-beta.6, seat setupfive; the beta.2 live acceptance's second round, note 4: the Options page said
"each feature starts off" while the reinstall rightly kept all 20 armed and kept-on choices).

install.ps1 (both installers) keeps the advanced choices of a home with no program in it where config\advanced is there
and the uninstall's note config\edition-left.txt says `advanced` (K2, amended 2026-10-18); otherwise every advanced
feature starts off. src/setup/window/SetupWindow.cs FlowFor reads the same rule (src/gui/InstallerFlow.cs AdvancedChoicesLeftAt),
and the Options page's "Advanced features" line follows it (InstallerWindow.WhatIsInstalled). Compiled into a setup
program around a TEST archive and called through reflection, as tests/test_installer_window.py does: the window is built
and never shown.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import sys
import tempfile
import unittest

_HERE = str(Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)

import test_installer_window as window_tests  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
POWERSHELL = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32" / "WindowsPowerShell" / "v1.0" / "powershell.exe"
KEPT = "A Dashboard page and a skill; each feature comes back as you left it"
OFF = "A Dashboard page and a skill; each feature starts off"

PROBE = r"""
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
$assembly = [Reflection.Assembly]::LoadFile($env:CAR_EXE)
$any = [Reflection.BindingFlags]'Static,Instance,NonPublic,Public'
$FlowType = $assembly.GetType('CodexAutoResume.InstallerFlow', $true)
$SetupType = $assembly.GetType('CodexAutoResumeSetup.SetupWindow', $true)
$WordsType = $assembly.GetType('CodexAutoResume.InstallerWords', $true)
$WindowType = $assembly.GetType('CodexAutoResume.InstallerWindow', $true)
$english = $WordsType.GetConstructors($any)[0].Invoke([object[]]@($null, 'en'))
$font = [System.Drawing.SystemFonts]::MessageBoxFont
$out = @{}
foreach ($case in (ConvertFrom-Json $env:CAR_CASES)) {
    $installed = if ($case.installed) { [string]$case.installed } else { $null }
    $flow = $SetupType.GetMethod('FlowFor', $any).Invoke($null, [object[]]@([string[]]@(), [string]$case.home, [string]$case.edition,
                                                                          $installed, '9.9.9', ''))
    $left = [bool]$FlowType.GetField('AdvancedChoicesLeft', $any).GetValue($flow)
    $back = [bool]$FlowType.GetProperty('ChoicesComeBack', $any).GetValue($flow, $null)
    $texts = @()
    if (-not $installed) {
        # The Options page, built and never shown: the texts of its rows.
        $window = $WindowType.GetConstructors($any)[0].Invoke([object[]]@($flow, $english, $null, $null, $null, $font))
        $null = $WindowType.GetMethod('Go', $any).Invoke($window, [object[]]@(1))
        $texts = @(@($WindowType.GetMethod('ShownRows', $any).Invoke($window, [object[]]@())) | ForEach-Object { [string]$_.Text })
        $window.Dispose()
    }
    $out[[string]$case.name] = @{ left = $left; back = $back; texts = $texts }
}
$out | ConvertTo-Json -Depth 4 -Compress
"""


def _home(base: Path, name: str, state: str | None, note: str | None, note_folder: bool = False) -> Path:
    home = base / "homes" / name
    config = home / "config"
    config.mkdir(parents=True)
    if state == "folder":
        (config / "advanced").mkdir()
    elif state == "file":
        (config / "advanced").write_text("{}", encoding="utf-8")
    if note_folder:
        (config / "edition-left.txt").mkdir()
    elif note is not None:
        (config / "edition-left.txt").write_bytes(note.encode("ascii"))
    return home


@unittest.skipUnless(window_tests.CSC.is_file() and POWERSHELL.is_file(), "needs the in-box compiler and PowerShell")
class KeptChoicesTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.work = Path(tempfile.mkdtemp(prefix="car-kept-choices-"))
        exe = window_tests._build(cls.work)
        cases = []
        for name, state, note, folder, edition, installed in (
                ("kept", "folder", "advanced\r\n", False, "advanced", None),
                ("kept_state_file", "file", "advanced\n", False, "advanced", None),
                ("left_by_standard", "folder", "standard\r\n", False, "advanced", None),
                ("no_note", "folder", None, False, "advanced", None),
                ("no_state", None, "advanced\r\n", False, "advanced", None),
                ("other_case", "folder", "Advanced\r\n", False, "advanced", None),
                ("note_is_a_folder", "folder", None, True, "advanced", None),
                ("standard_archive", "folder", "advanced\r\n", False, "standard", None),
                ("over_an_installation", "folder", "advanced\r\n", False, "advanced", "advanced")):
            home = _home(cls.work, name, state, note, folder)
            cases.append({"name": name, "home": str(home), "edition": edition, "installed": installed})
        cls.result = window_tests._powershell(PROBE, cls.work, 300, CAR_EXE=str(exe), CAR_CASES=json.dumps(cases))
        cls.answer = json.loads(cls.result.stdout) if cls.result.returncode == 0 and cls.result.stdout.strip() else {}

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.work, ignore_errors=True)

    def setUp(self):
        if not self.answer:
            self.fail("the probe did not run: " + (self.result.stderr or self.result.stdout)[-3000:])

    def test_kept_advanced_choices_are_said_to_come_back(self):
        for name in ("kept", "kept_state_file"):
            with self.subTest(name):
                answer = self.answer[name]
                self.assertTrue(answer["left"])
                self.assertTrue(answer["back"])
                self.assertIn(KEPT, answer["texts"])
                self.assertNotIn(OFF, answer["texts"])

    def test_without_both_records_each_feature_starts_off_as_before(self):
        for name in ("left_by_standard", "no_note", "no_state", "other_case", "note_is_a_folder"):
            with self.subTest(name):
                answer = self.answer[name]
                self.assertFalse(answer["left"])
                self.assertFalse(answer["back"])
                self.assertIn(OFF, answer["texts"])
                self.assertNotIn(KEPT, answer["texts"])

    def test_the_standard_edition_says_neither(self):
        answer = self.answer["standard_archive"]
        self.assertTrue(answer["left"], "the record is read whatever the archive")
        self.assertFalse(answer["back"])
        self.assertNotIn(KEPT, answer["texts"])
        self.assertNotIn(OFF, answer["texts"])

    def test_over_an_installation_nothing_comes_back_this_way(self):
        self.assertFalse(self.answer["over_an_installation"]["back"])


class SameRuleTests(unittest.TestCase):
    """The window's rule is install.ps1's: the same two records, the same word, compared with case."""

    def test_both_installers_keep_the_choices_on_the_same_two_records(self):
        for name in ("src/setup/python/install.ps1", "src/setup/rust/install.ps1"):
            with self.subTest(name):
                text = (ROOT / name).read_text(encoding="utf-8")
                self.assertIn("$advancedLeft = Test-Path -LiteralPath (Join-Path (Join-Path $InstallHome 'config') 'advanced')", text)
                self.assertIn("$leftFile = Join-Path (Join-Path $InstallHome 'config') 'edition-left.txt'", text)
                self.assertIn("-and $advancedLeft -and $leftBy -cne 'advanced'", text)

    def test_the_window_reads_the_same_file_and_word(self):
        flow = (ROOT / "src" / "gui" / "InstallerFlow.cs").read_text(encoding="utf-8")
        self.assertIn('internal const string EditionLeftFile = "edition-left.txt";', flow)
        self.assertIn("string.Equals(File.ReadAllText(note.FullName).Trim(), Advanced, StringComparison.Ordinal)", flow)
        setup = (ROOT / "src" / "setup" / "window" / "SetupWindow.cs").read_text(encoding="utf-8")
        self.assertIn("flow.AdvancedChoicesLeft = InstallerFlow.AdvancedChoicesLeftAt(home);", setup)


if __name__ == "__main__":
    unittest.main()
