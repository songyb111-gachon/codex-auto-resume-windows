"""The setup window is drawn at the scale of the monitor it opens on (decision 15, 2026-12-11; OPEN-ITEMS 2026-10-22).

src/setup/window/SetupWindow.cs drew the setup program's window at the scale Windows had at sign-in (GetDpiForSystem) on
every monitor. Its manifest says per-monitor v2, so Windows never stretches its pixels: on a 100% monitor beside a 200%
laptop it was twice too big, half size the other way, and too small on a screen whose scaling was raised without
signing out. It now adopts the opening monitor's scale as the uninstall window does (src/gui/SettingsRemove.cs Look): every
size at that scale, the fonts in points that much larger than Windows makes them (FontFactor).

What is held, on the setup program built and the window built and never shown (tests/test_gui_v0624_setup_600.py's
probe pattern), with the monitor's scale handed in at 100, 150 and 200 % - never this PC's screen:
* the window's scale is the monitor's, whatever the sign-in scale is, and its font that many points larger;
* the window is 600 x 600 logical pixels at each, every page of the first installation, an update and an uninstall
  inside its card;
* the program asks the monitor under the pointer (a picture's: the primary screen's middle), never the sign-in scale.
"""
from __future__ import annotations

import json
from pathlib import Path
import re
import shutil
import tempfile
import unittest

from test_installer_window import CSC, POWERSHELL, _build, _powershell
import guiscan

ROOT = Path(__file__).resolve().parents[1]
SETUP_WINDOW = (ROOT / "src" / "setup" / "window" / "SetupWindow.cs").read_text(encoding="utf-8")

PROBE = r"""
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
Add-Type -AssemblyName System.Windows.Forms
[System.Windows.Forms.Application]::SetUnhandledExceptionMode('ThrowException')
$assembly = [Reflection.Assembly]::LoadFile($env:CAR_EXE)
$any = [Reflection.BindingFlags]'Static,Instance,NonPublic,Public'
$FlowType = $assembly.GetType('CodexAutoResume.InstallerFlow', $true)
$WindowType = $assembly.GetType('CodexAutoResume.InstallerWindow', $true)
$WordsType = $assembly.GetType('CodexAutoResume.InstallerWords', $true)
$FormType = $assembly.GetType('CodexAutoResume.SettingsForm', $true)
$SoftType = $assembly.GetType('CodexAutoResume.Soft', $true)
$SetupType = $assembly.GetType('CodexAutoResumeSetup.SetupWindow', $true)
function Of($object, $name) { $object.GetType().GetProperty($name, $any).GetValue($object, $null) }
function Field($object, $name) { $object.GetType().GetField($name, $any).GetValue($object) }
function CallOn($object, $name, $arguments) { $object.GetType().GetMethod($name, $any).Invoke($object, [object[]]$arguments) }
function Static($name) { $FormType.GetProperty($name, $any).GetValue($null, $null) }
function NewFlow($mode, $installed, $from) {
    $flow = $FlowType.GetConstructors($any)[0].Invoke([object[]]@([string]$mode, 'C:\Users\ExampleUser\.codex-auto-resume',
                                                               'standard', $installed, '9.9.9'))
    $FlowType.GetField('From', $any).SetValue($flow, [string]$from)
    $flow
}
$words = $WordsType.GetConstructors($any)[0].Invoke([object[]]@($null, 'en'))
$system = [double]$FormType.GetField('SystemScale', $any).GetValue($null)
$box = [System.Drawing.SystemFonts]::MessageBoxFont
$WindowType.GetField('WorkHeightStandIn', $any).SetValue($null, 100000)
$out = @{ system = $system; box = [double]$box.SizeInPoints;
          here = [double]$FormType.GetMethod('ScaleOfMonitor', $any).Invoke($null, [object[]]@([System.Windows.Forms.Screen]::PrimaryScreen.Bounds)) }
$adopt = $SetupType.GetMethod('AdoptScale', $any)
foreach ($monitor in (ConvertFrom-Json $env:CAR_SCALES)) {
    $work = [System.Drawing.Size]::new(100000, 100000)
    $arguments = New-Object 'object[]' 3
    $arguments[0] = [double]$monitor; $arguments[1] = [double]1.0; $arguments[2] = $work
    $font = $adopt.Invoke($null, $arguments)
    $row = @{ dpi = [double](Static 'DpiScale'); display = [double](Static 'DisplayScale');
              factor = [double]$FormType.GetField('FontFactor', $any).GetValue($null); points = [double]$font.SizeInPoints;
              px600 = [int]$SoftType.GetMethod('Px', $any).Invoke($null, [object[]]@([int]600)); pages = @() }
    $ways = [ordered]@{ first = (NewFlow 'install' $null ''); update = (NewFlow 'install' 'standard' '9.9.8');
                        uninstall = (NewFlow 'uninstall' 'standard' '') }
    foreach ($way in $ways.Keys) {
        $window = $WindowType.GetConstructors($any)[0].Invoke([object[]]@($ways[$way], $words, $null, $null, $null, $font.PSObject.BaseObject))
        foreach ($page in @(CallOn $ways[$way] 'Pages' @())) {
            CallOn $window 'ShowPage' @([string]$page) | Out-Null
            $window.PerformLayout()
            $row.pages += ,@{ page = ($way + '/' + $page); client = @($window.ClientSize.Width, $window.ClientSize.Height);
                              used = [int](CallOn $window 'Arrange' @((Of $window 'Body').Width)); inner = [int]((Of $window 'Body').Height) }
        }
        $window.Dispose()
    }
    $out[('{0:F2}' -f [double]$monitor)] = $row
}
$FormType.GetMethod('AdoptDisplayScale', $any).Invoke($null, [object[]]@($system)) | Out-Null
$FormType.GetMethod('AdoptTextSize', $any).Invoke($null, [object[]]@([double]1.0)) | Out-Null
$WindowType.GetField('WorkHeightStandIn', $any).SetValue($null, 0)
[IO.File]::WriteAllText($env:CAR_RESULT, ($out | ConvertTo-Json -Depth 6 -Compress), (New-Object Text.UTF8Encoding $false))
"""

SCALES = (1.0, 1.5, 2.0)


@unittest.skipUnless(CSC.is_file() and POWERSHELL.is_file(), "needs the in-box compiler and PowerShell")
class SetupWindowMonitorScaleTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.work = Path(tempfile.mkdtemp(prefix="setup-monitor-scale-"))
        exe = _build(cls.work)
        result = cls.work / "result.json"
        cls.probe = _powershell(PROBE, cls.work, 600, CAR_EXE=str(exe), CAR_SCALES=json.dumps(SCALES),
                                CAR_RESULT=str(result))
        cls.answer = (json.loads(result.read_text(encoding="utf-8-sig"))
                      if cls.probe.returncode == 0 and result.is_file() else {})

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.work, ignore_errors=True)

    def setUp(self):
        if not self.answer:
            self.fail("the probe did not run: " + (self.probe.stderr or self.probe.stdout)[-3000:])

    def test_the_window_takes_the_monitors_scale_and_not_the_sign_in_one(self):
        system = self.answer["system"]
        self.assertGreater(self.answer["here"], 0, "the monitor under a point is read")
        for scale in SCALES:
            row = self.answer["%.2f" % scale]
            with self.subTest(monitor=scale, sign_in=system):
                self.assertAlmostEqual(row["display"], scale)
                self.assertAlmostEqual(row["dpi"], scale, msg="every size at the monitor's scale")
                self.assertAlmostEqual(row["factor"], scale / system, places=5)
                self.assertAlmostEqual(row["points"], self.answer["box"] * scale / system, places=2,
                                       msg="the font that many points larger than Windows makes it at the sign-in scale")

    def test_the_window_is_600_logical_pixels_and_every_page_fits_at_100_150_and_200_percent(self):
        for scale in SCALES:
            row = self.answer["%.2f" % scale]
            size = int(round(600 * scale))
            self.assertEqual(row["px600"], size)
            self.assertGreater(len(row["pages"]), 3)
            for page in row["pages"]:
                with self.subTest(monitor=scale, page=page["page"]):
                    self.assertEqual(page["client"][0], size)
                    self.assertGreaterEqual(page["client"][1], size)
                    self.assertLessEqual(page["used"], page["inner"], "the page's rows end inside the card")


def member(source: str, name: str) -> str:
    """One method of `source` by its braces: the first declaration of `name` (guiscan's block reader)."""
    found = re.search(r"(?m)^[ \t]*(?:(?:%s)[ \t]+)*[\w<>,\[\]\.\?]+[ \t]+%s[ \t]*\("
                      % ("|".join(guiscan.MODIFIERS), re.escape(name)), source)
    if found is None:
        raise AssertionError("no member named " + name)
    return guiscan._block(source, found.start())


class SourceTests(unittest.TestCase):
    def test_the_program_asks_the_monitor_it_opens_on(self):
        setup = guiscan.type_body("SetupWindow", SETUP_WINDOW)
        run = member(setup, "Run")
        self.assertIn("AdoptScale(SettingsForm.ScaleOfMonitor(pointer), TextScale.Read(),", run)
        self.assertIn("Screen.FromRectangle(pointer).WorkingArea.Size", run)
        self.assertIn("Soft.StillReady == null ? Cursor.Position", run)
        self.assertNotIn("SystemScale", run, "never the scale Windows had at sign-in")
        adopt = member(setup, "AdoptScale")
        self.assertLess(adopt.index("SettingsForm.AdoptDisplayScale(monitor);"), adopt.index("SettingsForm.AdoptTextSize("))
        self.assertIn("SettingsForm.AtDisplayScale(", adopt)
        stand_in = guiscan.type_body("SettingsForm", SETUP_WINDOW)
        self.assertIn("scale = displayScale * TextSize;", member(stand_in, "AdoptTextSize"))
        self.assertIn("FontFactor = (float)(displayScale / SystemScale);", member(stand_in, "AdoptDisplayScale"))

if __name__ == "__main__":
    unittest.main()
