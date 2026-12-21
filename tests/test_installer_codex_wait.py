r"""The uninstall's wait on `codex plugin list --json` has a limit, and the setup window shows the wait (v0.6.27-beta.4, the
maintainer's decision 6 of 2026-12-10; the beta's live acceptance, finding 5: 135.7 s and about 150 s on one call, v0.6.26
waiting without a limit, the step list standing on its first step, done, with the bar still).

* build/rust_install/install.ps1 - Invoke-Codex under Get-InstalledPluginSource waits at most $CodexListSeconds (300):
  past it the codex.exe it started is ended and the uninstall says, rather than leaves unsaid, that the plugin stays
  registered at the folder it removes, and what to do. Lifted out of the script and run against a stand-in codex.exe
  compiled here that sleeps (never Codex), with the limit made short.
* src/gui/InstallerFlow.cs - the step list: an uninstall's first steps begin after a setup program's unpacking, and the wait
  on Codex is a step of its own (codex_wait); the Finish page says the plugin was left (installer.done.plugin_left).
  Compiled into a setup program around a TEST archive and called through reflection; the window is built, never shown.
"""
from __future__ import annotations

import json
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

import test_installer_window as window_tests  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
INSTALL = ROOT / "build" / "rust_install" / "install.ps1"
INSTALL_PS1 = INSTALL.read_text(encoding="utf-8").replace("\r\n", "\n")
FLOW = (ROOT / "src" / "gui" / "InstallerFlow.cs").read_text(encoding="utf-8")
POWERSHELL = window_tests.POWERSHELL
CSC = window_tests.CSC
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)

# A console program that stands in for codex.exe: sleeps CAR_SLEEP_MS, then prints CAR_SLEEP_OUT. Whatever its arguments.
SLEEPER = r"""
using System;
using System.Threading;
static class Sleeper
{
    static int Main(string[] args)
    {
        int ms;
        int.TryParse(Environment.GetEnvironmentVariable("CAR_SLEEP_MS") ?? "0", out ms);
        Thread.Sleep(ms);
        Console.Out.Write(Environment.GetEnvironmentVariable("CAR_SLEEP_OUT") ?? "");
        return 0;
    }
}
"""

LIFT = r"""
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
$errors = $null
$ast = [System.Management.Automation.Language.Parser]::ParseFile($env:CAR_SCRIPT, [ref]$null, [ref]$errors)
if ($errors -and $errors.Count) { throw 'the script does not parse' }
foreach ($node in $ast.FindAll({ param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst] }, $true)) {
    Invoke-Expression $node.Extent.Text
}
function Quote-Argument { param([string]$s) return $s }
if ($env:CAR_OLD_SHAPE) {
    # An answer without the TimedOut key, as the installer doubles (tests/test_rust_install.py) and v0.6.26 make it.
    function Invoke-Codex { param([string]$Exe, [string[]]$Arguments)
        return @{ Code = 0; Out = $env:CAR_SLEEP_OUT; Err = '' } }
}
# The bootstrap runs the installer under Set-StrictMode 2.0, where reading a property an object lacks throws.
if ($env:CAR_STRICT) { Set-StrictMode -Version 2.0 }
$CodexListSeconds = [int]$env:CAR_LIMIT
$script:CodexWaitSeconds = 0
$started = Get-Date
$source = Get-InstalledPluginSource $env:CAR_CODEX 'codex-auto-resume' 'codex-auto-resume-windows'
$seconds = ((Get-Date) - $started).TotalSeconds
$left = @(Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $env:CAR_CODEX }).Count
@{ source = $source; timed_out = [bool]$script:CodexTimedOut; seconds = $seconds; left = $left;
   wait_after = [int]$script:CodexWaitSeconds } | ConvertTo-Json -Compress
"""


LISTED = json.dumps({"installed": [{"name": "codex-auto-resume", "marketplaceName": "codex-auto-resume-windows",
                                     "source": {"path": "C:\\scratch\\app"}}]})


def last_json(output: str) -> dict:
    for line in reversed(output.strip().splitlines()):
        if line.startswith("{"):
            return json.loads(line)
    raise AssertionError("no JSON in: " + output[-2000:])


@unittest.skipUnless(CSC.is_file() and POWERSHELL.is_file(), "needs the in-box compiler and PowerShell")
class CodexListLimitTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.work = Path(tempfile.mkdtemp(prefix="car-codexwait-"))
        (cls.work / "Sleeper.cs").write_text(SLEEPER, encoding="utf-8")
        cls.codex = cls.work / "codex.exe"
        built = subprocess.run([str(CSC), "/nologo", "/target:exe", "/out:" + str(cls.codex), str(cls.work / "Sleeper.cs")],
                               capture_output=True, text=True, encoding="utf-8", errors="replace",
                               creationflags=NO_WINDOW, timeout=120)
        if built.returncode != 0:
            raise AssertionError(built.stdout + built.stderr)

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.work, ignore_errors=True)

    def run_list(self, sleep_ms: int, out: str, limit: int, **extra: str) -> dict:
        done = subprocess.run([str(POWERSHELL), "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command",
                               LIFT], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding="utf-8",
                              errors="replace", timeout=180, creationflags=NO_WINDOW, cwd=str(self.work),
                              env=dict(os.environ, CAR_SCRIPT=str(INSTALL), CAR_CODEX=str(self.codex),
                                       CAR_LIMIT=str(limit), CAR_SLEEP_MS=str(sleep_ms), CAR_SLEEP_OUT=out, **extra))
        self.assertEqual(done.returncode, 0, done.stdout[-3000:])
        return last_json(done.stdout)

    def test_a_codex_that_does_not_answer_in_time_is_ended_and_the_answer_is_timed_out(self):
        started = time.monotonic()
        answer = self.run_list(120000, "", 3)
        self.assertLess(time.monotonic() - started, 90)
        self.assertTrue(answer["timed_out"])
        self.assertIsNone(answer["source"])
        self.assertLess(answer["seconds"], 60)
        self.assertEqual(answer["left"], 0, "the codex.exe the uninstall started is ended")
        self.assertEqual(answer["wait_after"], 0, "the limit is for that one call")

    def test_a_codex_that_answers_in_time_is_read_as_before(self):
        listed = json.dumps({"installed": [{"name": "codex-auto-resume", "marketplaceName": "codex-auto-resume-windows",
                                            "source": {"path": "C:\\scratch\\app"}}]})
        answer = self.run_list(200, listed, 60)
        self.assertFalse(answer["timed_out"])
        self.assertEqual(answer["source"], "C:\\scratch\\app")

    def test_under_the_bootstraps_strict_mode_an_answer_in_time_is_read(self):
        # dev CI 48574274906's package lane: the uninstall stopped right after its 'Asking Codex' line, as
        # `$result.TimedOut` threw on an answer that did not carry the key.
        answer = self.run_list(200, LISTED, 60, CAR_STRICT="1")
        self.assertFalse(answer["timed_out"])
        self.assertEqual(answer["source"], "C:\\scratch\\app")

    def test_an_answer_without_the_timed_out_key_is_read_under_strict_mode(self):
        answer = self.run_list(0, LISTED, 60, CAR_STRICT="1", CAR_OLD_SHAPE="1")
        self.assertFalse(answer["timed_out"])
        self.assertEqual(answer["source"], "C:\\scratch\\app")


class UninstallSourceTests(unittest.TestCase):
    def branch(self) -> str:
        start = INSTALL_PS1.index("    $codex = Get-CodexCli\n    if ($codex) {")
        return INSTALL_PS1[start:INSTALL_PS1.index("    if ($script:Failed) {", start)]

    def test_the_limit_is_five_minutes_and_the_window_says_the_same(self):
        self.assertIn("\n$CodexListSeconds = 300\n", INSTALL_PS1)
        self.assertIn("internal const int CodexListMinutes = 5;", FLOW)

    def test_a_step_line_is_said_before_codex_is_asked(self):
        branch = self.branch()
        said = branch.index("Step 'Asking Codex which plugins it has (this can take a few minutes)'")
        self.assertLess(said, branch.index("$pluginSource = Get-InstalledPluginSource"))
        self.assertIn('new Milestone("Asking Codex which plugins it has", 0.30, "codex_wait")', FLOW)

    def test_a_timed_out_list_is_said_with_what_to_do_and_codex_is_not_asked_again(self):
        branch = self.branch()
        self.assertIn("if ($script:CodexTimedOut) {\n            # What v0.6.26 would leave", branch)
        self.assertIn("Warn ('Codex did not answer within ' + [int]($CodexListSeconds / 60) + ' minutes,", branch)
        self.assertIn("'       codex plugin remove ' + $PluginName + '@' + $MarketplaceName", branch)
        self.assertIn("'       codex plugin marketplace remove ' + $MarketplaceName", branch)
        self.assertIn("if (-not $script:CodexTimedOut) { $marketplaceRoot = Get-MarketplaceRoot", branch)
        # The window reads the warning as Warn prints it, trimmed: '  [!]  ' and the sentence.
        self.assertIn('internal const string PluginLeftLine = "[!]  Codex did not answer within ";', FLOW)
        self.assertIn("function Warn { param([string]$m) Write-Host ('  [!]  ' + $m)", INSTALL_PS1)


PROBE = r"""
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
$assembly = [Reflection.Assembly]::LoadFile($env:CAR_EXE)
$any = [Reflection.BindingFlags]'Static,Instance,NonPublic,Public'
function T($name) { $assembly.GetType('CodexAutoResume.' + $name, $true) }
$FlowType = T 'InstallerFlow'
$Progress = T 'InstallerProgress'
$out = @{}
# The bar and the step from a setup program's unpacking on, line by line, as the window reads them (place = reached).
$advance = $Progress.GetMethod('Advance', $any)
$listed = $Progress.GetMethod('Listed', $any)
$at = [double](($Progress.GetField('UnpackedAt', $any)).GetValue($null)); $step = 'unpack'
$under = New-Object 'System.Collections.Generic.List[string]'
$under.Add('unpack')
$seen = @()
foreach ($line in (ConvertFrom-Json $env:CAR_LINES)) {
    $arguments = [object[]]@('uninstall', [string]$line, $at, $step)
    $moved = $advance.Invoke($null, $arguments)
    $at = [double]$arguments[2]; $step = [string]$arguments[3]
    if (-not $under.Contains($step)) { $under.Add($step) }
    $list = @($listed.Invoke($null, [object[]]@('uninstall', $true, $true, $step, [string[]]$under.ToArray())) | ForEach-Object { $_[0] + '=' + $_[1] })
    $seen += ,@($moved, $at, $step, ($list -join ' '))
}
$out.unpacked = $seen
# The Finish page of an uninstall whose list did not answer: the callout, in English's words.
$WordsType = T 'InstallerWords'
$english = $WordsType.GetConstructors($any)[0].Invoke([object[]]@($null, 'en'))
$WindowType = T 'InstallerWindow'
$font = [System.Drawing.SystemFonts]::MessageBoxFont
function NewFlow($mode) {
    $FlowType.GetConstructors($any)[0].Invoke([object[]]@([string]$mode, 'C:\Users\ExampleUser\.codex-auto-resume', 'standard', 'standard', '9.9.9'))
}
function Callouts($lines, $mode) {
    $window = $WindowType.GetConstructors($any)[0].Invoke([object[]]@((NewFlow $mode), $english, $null, $null, $null, $font))
    $null = $window.GetType().GetMethod('Finished', $any).Invoke($window, [object[]]@(0, [string]$lines))
    $rows = @($window.GetType().GetMethod('ShownRows', $any).Invoke($window, [object[]]@()))
    @($rows | Where-Object { $_.GetType().Name -eq 'SoftCallout' } | ForEach-Object { [string]$_.GetType().GetField('notice', $any).GetValue($_) })
}
$left = "  Asking Codex which plugins it has (this can take a few minutes)`n  [!]  Codex did not answer within 5 minutes, so its plugin was left registered.`nRemoved. Settings and pending recoveries were kept."
$out.left = @(Callouts $left 'uninstall')
$out.answered = @(Callouts "  Removing the Codex plugin`nRemoved. Settings and pending recoveries were kept." 'uninstall')
$out | ConvertTo-Json -Depth 5 -Compress
"""

REMOVING = ["Codex Auto Resume", "  Closing the Dashboard so its files can be removed", "  [ok] The Dashboard closed",
            "  Removing the watcher, autostart, notification identity and Start Menu entry",
            "  Asking Codex which plugins it has (this can take a few minutes)",
            "  Removing the Codex plugin", "  Removing program files", "Removed. Settings and pending recoveries were kept."]


@unittest.skipUnless(CSC.is_file() and POWERSHELL.is_file(), "needs the in-box compiler and PowerShell")
class StepListTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.work = Path(tempfile.mkdtemp(prefix="car-codexwait-window-"))
        exe = window_tests._build(cls.work)
        cls.result = window_tests._powershell(PROBE, cls.work, 300, CAR_EXE=str(exe), CAR_LINES=json.dumps(REMOVING))
        cls.answer = json.loads(cls.result.stdout) if cls.result.returncode == 0 and cls.result.stdout.strip() else {}

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.work, ignore_errors=True)

    def setUp(self):
        if not self.answer:
            self.fail("the probe did not run: " + (self.result.stderr or self.result.stdout)[-3000:])

    def test_after_unpacking_each_uninstall_step_begins_in_turn(self):
        steps = [each[2] for each in self.answer["unpacked"]]
        self.assertEqual(steps, ["unpack", "dashboard", "dashboard", "unregister", "codex_wait", "remove_plugin",
                                 "remove_files", "finishing"])

    def test_the_bar_never_goes_back_and_stands_still_inside_the_unpacking_share(self):
        places = [each[1] for each in self.answer["unpacked"]]
        self.assertEqual(places, sorted(places))
        self.assertEqual(places[:4], [0.25, 0.25, 0.25, 0.25])
        self.assertEqual(places[4], 0.30)

    def test_while_codex_is_asked_the_list_shows_that_wait_under_way_and_the_step_before_it_done(self):
        listed = self.answer["unpacked"][4][3].split()
        self.assertIn("codex_wait=now", listed)
        self.assertIn("unregister=done", listed)
        self.assertIn("unpack=done", listed)

    def test_the_finish_page_says_the_plugin_was_left_and_what_to_do(self):
        self.assertEqual(len(self.answer["left"]), 1, self.answer)
        said = self.answer["left"][0]
        self.assertTrue(said.startswith("Codex did not answer within 5 minutes, so its plugin is still registered"), said)
        self.assertIn("run the two commands in the log below", said)
        self.assertEqual(self.answer["answered"], [])


if __name__ == "__main__":
    unittest.main()
