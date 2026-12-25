r"""The setup program's progress window during a handover (v0.6.27-beta.4, the maintainer's decision 5 of 2026-12-10; the
beta's live acceptance, finding 2: while codex-auto-resume-setup.exe installed an update v0.6.26 handed over to it, no
window of its own showed, and the contract's `update: handover` line was never seen).

* src/gui/InstallerFlow.cs - InstallerHandover: the switch, the flow (the update's Progress page, closing by itself once it
  ended well), the relay of the setup program's lines up to its end line, and the handover line the log ends with.
* src/gui/InstallerWindow.cs - a flow that closes when done has the setup window's own size, for it takes the place of the
  Dashboard's window (v0.6.28; it was a smaller one beside it), and a run that ended well closes it rather than showing the Finish page; one that did not still ends on the Finish page.
* src/gui/SettingsApp.cs, src/gui/SetupHandover.cs - the window program answers `--setup-progress <mode>` with that window.
* src/rust/crates/car-bin (setup_main, run_handed) - the other half; its own tests are tests/setup_progress_window.rs. Here
  only the words the two halves share are held equal.

Compiled into a setup program around a TEST archive and called through reflection; the window is built, never shown.
"""
from __future__ import annotations

import json
from pathlib import Path
import re
import shutil
import sys
import tempfile
import unittest

_HERE = str(Path(__file__).resolve().parent)
if _HERE not in sys.path:
    sys.path.insert(0, _HERE)

import test_installer_window as window_tests  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
POWERSHELL = window_tests.POWERSHELL
CSC = window_tests.CSC


def _text(*parts: str) -> str:
    return ROOT.joinpath(*parts).read_text(encoding="utf-8").replace("\r\n", "\n")


PROBE = r"""
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
$assembly = [Reflection.Assembly]::LoadFile($env:CAR_EXE)
$any = [Reflection.BindingFlags]'Static,Instance,NonPublic,Public'
function T($name) { $assembly.GetType('CodexAutoResume.' + $name, $true) }
$Handover = T 'InstallerHandover'
# The flow's internal members, as fields or properties.
function F($object, $name) {
    $field = $object.GetType().GetField($name, $any)
    if ($null -ne $field) { return $field.GetValue($object) }
    $object.GetType().GetProperty($name, $any).GetValue($object, $null)
}
$FlowType = T 'InstallerFlow'
$WindowType = T 'InstallerWindow'
$out = @{}
$asked = $Handover.GetMethod('IsAsked', $any)
$out.asked = @(
    @(@('--setup-progress', 'update'), @('--setup-progress', 'another'), @('--setup-progress', 'install'),
      @('--setup-progress'), @('--setup-progress', 'other'), @('--uninstall', 'update'), @('--setup-progress', 'update', 'x')) |
    ForEach-Object { [bool]$asked.Invoke($null, [object[]]@(,[string[]]$_)) })
$where = 'C:\Users\ExampleUser\.codex-auto-resume'
$flowFor = $Handover.GetMethod('FlowFor', $any)
function Flow($mode) { $flowFor.Invoke($null, [object[]]@([string]$mode, $where, 'standard', 'standard', '9.9.9', '0.6.26')) }
$out.flows = @('update', 'another', 'install' | ForEach-Object {
    $flow = Flow $_
    @{ mode = (F $flow 'Mode'); another = (F $flow 'Another'); closes = (F $flow 'ClosesWhenDone'); from = (F $flow 'From');
       pages = @($FlowType.GetMethod('Pages', $any).Invoke($flow, [object[]]@())) } })
# The relay: every line until the end line, whose code it answers; NoEnd where the input ends first.
$relay = $Handover.GetMethod('Relay', $any)
function Relay($text) {
    $heard = New-Object 'System.Collections.Generic.List[string]'
    $action = [Action[string]]{ param($line) $heard.Add($line) }.GetNewClosure()
    $reader = [IO.TextReader](New-Object IO.StringReader ([string]$text))
    $code = $relay.Invoke($null, [object[]]@($reader.psobject.BaseObject, $action))
    @{ code = $code; heard = @($heard) }
}
$out.ended = Relay "Codex Auto Resume`n  progress: files 1/4`n  Copying the program files into place`ncodex-auto-resume-setup: ended 0`nafter the end`n"
$out.failed = Relay "  [!]  It did not finish`ncodex-auto-resume-setup: ended 9`n"
$out.cut = Relay "Codex Auto Resume`n  Copying the program files into place`n"
$out.line = $Handover.GetMethod('HandoverLine', $any).Invoke($null, [object[]]@('0.6.26', '0.6.27', 0))
$out.noend = [int]$Handover.GetField('NoEnd', $any).GetValue($null)
# The window: one size, the handover's and any other's; a run that ended well closes the handover's.
$WordsType = T 'InstallerWords'
$english = $WordsType.GetConstructors($any)[0].Invoke([object[]]@($null, 'en'))
$font = [System.Drawing.SystemFonts]::MessageBoxFont
$px = (T 'Soft').GetMethod('Px', $any)
function Window($flow) { $WindowType.GetConstructors($any)[0].Invoke([object[]]@($flow, $english, $null, $null, $null, $font)) }
function Ended($flow, $code) {
    $window = Window $flow
    $size = $window.ClientSize
    $null = $WindowType.GetMethod('Ended', $any).Invoke($window, [object[]]@([int]$code))
    @{ width = $size.Width; height = $size.Height; disposed = $window.IsDisposed;
       page = [string]$WindowType.GetField('page', $any).GetValue($window) }
}
$plain = $FlowType.GetConstructors($any)[0].Invoke([object[]]@('update', $where, 'standard', 'standard', '9.9.9'))
# Where the window begins, and what its list says as it opens, at the installer's first line and once it stops the watcher.
function Begun($flow, $lines) {
    $window = Window $flow
    $of = { param($name) $WindowType.GetField($name, $any).GetValue($window) }
    $states = @(@{ at = [double](& $of 'at'); shown = [double](F (& $of 'bar') 'Shown'); step = [string](& $of 'step'); listed = [string](& $of 'listed') })
    foreach ($line in $lines) {
        $null = $WindowType.GetMethod('Heard', $any).Invoke($window, [object[]]@([string]$line))
        $states += @{ at = [double](& $of 'at'); shown = [double](F (& $of 'bar') 'Shown'); step = [string](& $of 'step'); listed = [string](& $of 'listed') }
    }
    $window.Dispose()
    ,$states
}
$lines = @('  [ok] Found Codex: 0.1.0', '  Stopping the running watcher')
$out.begun = @{ update = (Begun (Flow 'update') $lines); another = (Begun (Flow 'another') $lines); install = (Begun (Flow 'install') $lines)
                plain = (Begun $plain @()) }
$out.handed = Ended (Flow 'update') 0
$out.handedFailed = Ended (Flow 'update') 9
$out.plain = Ended $plain 0
$out.px = @{ opening = [int]$px.Invoke($null, [object[]]@(600)) }
$out | ConvertTo-Json -Depth 6 -Compress
"""


@unittest.skipUnless(CSC.is_file() and POWERSHELL.is_file(), "needs the in-box compiler and PowerShell")
class HandoverWindowTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.work = Path(tempfile.mkdtemp(prefix="car-setupprogress-"))
        exe = window_tests._build(cls.work)
        cls.result = window_tests._powershell(PROBE, cls.work, 300, CAR_EXE=str(exe))
        cls.answer = json.loads(cls.result.stdout) if cls.result.returncode == 0 and cls.result.stdout.strip() else {}

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.work, ignore_errors=True)

    def setUp(self):
        if not self.answer:
            self.fail("the probe did not run: " + (self.result.stderr or self.result.stdout)[-3000:])

    def test_the_switch_takes_the_three_handovers_and_nothing_else(self):
        self.assertEqual(self.answer["asked"], [True, True, True, False, False, False, False])

    def test_the_flow_is_the_updates_progress_closing_by_itself(self):
        flows = self.answer["flows"]
        self.assertEqual([flow["another"] for flow in flows], [False, True, True])
        for flow in flows:
            self.assertEqual(flow["mode"], "update")
            self.assertTrue(flow["closes"])
            self.assertEqual(flow["from"], "0.6.26")
            self.assertEqual(flow["pages"][0], "progress")
            self.assertEqual(flow["pages"][-1], "finish")

    def test_every_line_reaches_the_window_until_the_end_line_whose_code_it_answers(self):
        ended = self.answer["ended"]
        self.assertEqual(ended["code"], 0)
        self.assertEqual(ended["heard"], ["Codex Auto Resume", "  progress: files 1/4", "  Copying the program files into place"])
        self.assertEqual(self.answer["failed"]["code"], 9)
        self.assertEqual(self.answer["failed"]["heard"], ["  [!]  It did not finish"])

    def test_an_input_that_ends_without_the_end_line_is_a_run_that_did_not_finish(self):
        cut = self.answer["cut"]
        self.assertEqual(cut["code"], self.answer["noend"])
        self.assertNotEqual(cut["code"], 0)
        self.assertEqual(len(cut["heard"]), 2)

    def test_the_log_ends_with_the_contracts_handover_line(self):
        self.assertEqual(self.answer["line"], "update: handover 0.6.26 0.6.27 0")

    def test_the_handovers_window_has_the_dashboards_size_and_closes_once_it_ended_well(self):
        """The maintainer, 2026-12-22: one window takes the other's place, so the two have one size."""
        handed, plain, px = self.answer["handed"], self.answer["plain"], self.answer["px"]
        self.assertEqual((handed["width"], handed["height"]), (plain["width"], plain["height"]))
        self.assertEqual(plain["width"], px["opening"])
        self.assertGreaterEqual(plain["height"], px["opening"])
        self.assertTrue(handed["disposed"], handed)
        self.assertNotEqual(handed["page"], "finish")
        self.assertFalse(plain["disposed"])
        self.assertEqual(plain["page"], "finish")

    def test_the_handovers_window_opens_where_the_work_stands(self):
        """v0.6.28's live check (2026-12-21): it opened on an empty bar, every step to come, the download among them, over
        a window at about 30 %, and its list lost three steps at the installer's first ones."""
        begun = self.answer["begun"]
        before = ["ask=done", "download=done", "verify=done"]
        after = ["dashboard=todo", "files=todo", "plugin=todo", "setup=todo", "check=todo"]
        for mode in ("update", "another", "install"):
            with self.subTest(mode):
                opened, found, stopping = begun[mode]
                self.assertEqual((opened["at"], opened["shown"], opened["step"]), (0.3, 0.3, "prepare"))
                self.assertEqual(opened["listed"].strip(";").split(";"), before + ["prepare=now", "watcher=todo"] + after)
                self.assertEqual((found["at"], found["listed"]), (0.4, opened["listed"]))
                self.assertEqual(stopping["listed"].strip(";").split(";"), before + ["prepare=done", "watcher=now"] + after)
        # The Dashboard's own window, which asks and downloads itself, begins at the beginning.
        plain = begun["plain"][0] if isinstance(begun["plain"], list) else begun["plain"]
        self.assertEqual((plain["at"], plain["shown"]), (0, 0))
        self.assertNotIn("done", plain["listed"])

    def test_the_place_it_opens_at_is_the_bootstraps_last(self):
        flow = _text("src", "gui", "InstallerFlow.cs")
        updating = flow[flow.index("Milestone[] Updating ="):flow.index("Milestone[] Removing =")]
        rows = re.findall(r'new Milestone\("([^"]+)", ([0-9.]+), "(\w+)"\)', updating)
        first = [step for _, _, step in rows].index("prepare")
        self.assertEqual(rows[first - 1], ("[ok] Archive contents verified", "0.30", "verify"))
        # The bootstrap starts the setup program only after that line.
        script = _text("scripts", "bootstrap.ps1")
        self.assertLess(script.index("Ok ('Archive contents verified"), script.index("$byDashboard = Request-DashboardStart"))

    def test_a_handover_that_did_not_finish_stays_on_its_finish_page(self):
        failed = self.answer["handedFailed"]
        self.assertFalse(failed["disposed"])
        self.assertEqual(failed["page"], "finish")


class HalvesTests(unittest.TestCase):
    """The two halves name the same switch, end line and count variable, and the window program answers the switch."""

    def test_the_setup_program_and_the_window_say_the_same_switch_and_end_line(self):
        rust = _text("src", "rust", "crates", "car-bin", "src", "handed.rs")
        flow = _text("src", "gui", "InstallerFlow.cs")
        for rust_name, csharp_name in (("PROGRESS_SWITCH", "Switch"), ("PROGRESS_END", "EndLine")):
            said = re.search(r'pub const %s: &str = "([^"]+)";' % rust_name, rust)
            meant = re.search(r'internal const string %s = "([^"]+)";' % csharp_name, flow)
            self.assertIsNotNone(said, rust_name)
            self.assertIsNotNone(meant, csharp_name)
            self.assertEqual(said.group(1), meant.group(1))
        lines = re.search(r'pub const PROGRESS_LINES: &str = "([^"]+)";', rust)
        self.assertIsNotNone(lines)
        self.assertIn('internal const string Variable = "%s";' % lines.group(1), flow)
        self.assertIn("$env:" + lines.group(1), _text("build", "rust_install", "install.ps1"))

    def test_the_window_program_answers_the_switch_with_the_progress_window(self):
        main = _text("src", "gui", "SettingsApp.cs")
        self.assertIn("if (InstallerHandover.IsAsked(argv)) return SetupHandover.Run(argv);", main)
        self.assertIn("src/gui/SetupHandover.cs", _text("src", "gui", "window.sources").split("\n"))
        handover = _text("src", "gui", "SetupHandover.cs")
        self.assertIn("InstallerHandover.Relay(input, heard)", handover)
        self.assertIn("new UTF8Encoding(false)", handover)
        self.assertIn("heard(InstallerHandover.HandoverLine(from, version, ended));", handover)

    def test_the_setup_program_shows_the_window_while_it_installs(self):
        rust = _text("src", "rust", "crates", "car-bin", "src", "lib.rs")
        self.assertIn("let window = progress_argv(&root, &handover);", rust)
        # v0.6.28-beta.2: the setup program asks the new core first (car-bin's answers), then hands over as before.
        self.assertRegex(rust, r"run_handed_after\(\s*\|\| answers::ask\(&root, install_home\(\)\.as_deref\(\)\)\.handed\(\),"
                               r"\s*installer_argv\(&powershell, &installer, &handover\),")


if __name__ == "__main__":
    unittest.main()
