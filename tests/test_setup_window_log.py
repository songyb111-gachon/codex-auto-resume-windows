r"""The setup window keeps its run in %TEMP%\CodexAutoResume-Setup.log (v0.6.27-beta.6, seat setupfive; the beta.2 live
acceptance's second round, note 2: the Setup window's Repair, uninstall and reinstall wrote no such file - only the
setup program's handover did (src/rust/crates/car-bin SETUP_LOG) - and the log was only on the window's pages).

src/setup/window/Setup.cs Logged wraps the window's run (InstallFrom) in SetupLog: a fresh file each run, every line the window
hears but the installer's progress counts, and the code last. Compiled into a setup program around a TEST archive whose
Install.cmd prints a few lines and ends with 7, and called through reflection with TEMP pointed at a folder of the test's
own: no window is built, and nothing outside that folder is written. A console run (-Silent) keeps the temporary folder
as it found it (tests/test_setup.py, the tag's).
"""
from __future__ import annotations

import json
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

import csharp_setup  # noqa: E402
import test_setup  # noqa: E402
import make_setup  # noqa: E402  (on the path through test_setup)

ROOT = Path(__file__).resolve().parents[1]
POWERSHELL = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32" / "WindowsPowerShell" / "v1.0" / "powershell.exe"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
LOG = "CodexAutoResume-Setup.log"

SAYER = ("@echo off\r\n"
         "echo said by Install.cmd\r\n"
         "echo progress: files 1/2\r\n"
         "echo args=[%*]\r\n"
         "echo on its error stream 1>&2\r\n"
         "exit /b 7\r\n")
ENTRIES = dict(test_setup.TEST_ENTRIES, **{"Install.cmd": SAYER.encode("ascii")})

PROBE = r"""
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
$assembly = [Reflection.Assembly]::LoadFile($env:CAR_EXE)
$any = [Reflection.BindingFlags]'Static,Instance,NonPublic,Public'
$Program = $assembly.GetType('CodexAutoResumeSetup.Program', $true)
$archive = $assembly.GetType('CodexAutoResumeSetup.Carried', $true).GetMethod('Read', $any).Invoke($null, [object[]]@())
$out = @{ runs = @() }
foreach ($run in 1..2) {
    # Delegates of .NET methods, not script blocks: the installer's lines arrive on threads with no runspace.
    $heard = New-Object 'System.Collections.Concurrent.ConcurrentQueue[string]'
    $shares = New-Object 'System.Collections.Concurrent.ConcurrentQueue[double]'
    $toHeard = [Delegate]::CreateDelegate([Action[string]], $heard, 'Enqueue')
    $toShares = [Delegate]::CreateDelegate([Action[double]], $shares, 'Enqueue')
    $switches = [string[]]@('-SkipStartup', '-Silent')
    $code = $Program.GetMethod('Logged', $any).Invoke($null, [object[]]@($archive, $switches, $toHeard, $toShares))
    $log = Join-Path $env:TEMP 'CodexAutoResume-Setup.log'
    $text = if (Test-Path -LiteralPath $log) { [IO.File]::ReadAllText($log, (New-Object Text.UTF8Encoding $false)) } else { $null }
    $out.runs += ,@{ code = $code; heard = @($heard.ToArray()); log = $text }
}
$out.left = @(Get-ChildItem -LiteralPath $env:TEMP -Force | ForEach-Object { $_.Name })
$out | ConvertTo-Json -Depth 5 -Compress
"""


@unittest.skipUnless(test_setup.CSC.is_file() and POWERSHELL.is_file(), "needs the in-box compiler and PowerShell")
class WindowRunLogTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.work = Path(tempfile.mkdtemp(prefix="car-setup-log-"))
        cls.temp = cls.work / "temp"
        cls.temp.mkdir()
        # The C# window's own run, called into: the Rust one's log is car-installer's carrier tests'.
        (cls.work / "build").mkdir()
        archive = test_setup.write_zip(cls.work / "build" / "Test-v9.9.9-win-x64.zip", ENTRIES)
        exe = csharp_setup.build(archive, cls.work / "build" / "out", "standard", test_setup.VERSION)
        probe = cls.work / "probe.ps1"
        probe.write_text(PROBE, encoding="utf-8-sig")
        cls.result = subprocess.run([str(POWERSHELL), "-STA", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
                                     "-File", str(probe)], capture_output=True, text=True, encoding="utf-8", errors="replace",
                                    timeout=300, creationflags=NO_WINDOW,
                                    env=dict(os.environ, CAR_EXE=str(exe), TEMP=str(cls.temp), TMP=str(cls.temp)))
        cls.answer = json.loads(cls.result.stdout) if cls.result.returncode == 0 and cls.result.stdout.strip() else {}

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.work, ignore_errors=True)

    def setUp(self):
        if not self.answer:
            self.fail("the probe did not run: " + (self.result.stderr or self.result.stdout)[-3000:])

    def lines(self, run: int) -> list:
        text = self.answer["runs"][run]["log"]
        self.assertIsNotNone(text, "no %s in the temporary folder" % LOG)
        return text.splitlines()

    def test_the_window_s_run_is_kept_in_the_setup_log_with_its_code_last(self):
        lines = self.lines(0)
        self.assertEqual(self.answer["runs"][0]["code"], 7)
        self.assertTrue(lines[0].startswith("Codex Auto Resume setup: unpacking "), lines[:2])
        for said in ("said by Install.cmd", "args=[-SkipStartup -Silent]", "on its error stream"):
            with self.subTest(said):
                self.assertIn(said, [line.strip() for line in lines])
        self.assertEqual(lines[-1], "The installer ended with code 7.")

    def test_the_counts_move_the_bar_but_stay_out_of_the_log(self):
        self.assertIn("progress: files 1/2", [line.strip() for line in self.answer["runs"][0]["heard"]])
        self.assertNotIn("progress: files 1/2", [line.strip() for line in self.lines(0)])

    def test_each_run_makes_the_file_new(self):
        self.assertEqual(sum(line.strip() == "said by Install.cmd" for line in self.lines(1)), 1)

    def test_only_the_log_is_left_in_the_temporary_folder(self):
        self.assertEqual(self.answer["left"], [LOG])


class SourceTests(unittest.TestCase):
    def test_the_window_runs_through_the_log_and_the_name_is_the_handovers(self):
        source = (ROOT / make_setup.SOURCE).read_text(encoding="utf-8")
        windowed = test_setup.method("Windowed")
        self.assertIn("return Logged(archive, switches, heard, unpacked);", windowed)
        self.assertNotIn("InstallFrom(", windowed)
        self.assertIn('internal const string Name = "CodexAutoResume-Setup.log";', source)
        rust = (ROOT / "src" / "rust" / "crates" / "car-bin" / "src" / "lib.rs").read_text(encoding="utf-8")
        self.assertIn('pub const SETUP_LOG: &str = "CodexAutoResume-Setup.log";', rust)


if __name__ == "__main__":
    unittest.main()
