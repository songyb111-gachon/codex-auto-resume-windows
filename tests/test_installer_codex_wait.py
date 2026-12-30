r"""The uninstall's wait on `codex plugin list --json` has a limit, and the setup window shows the wait (v0.6.27-beta.4, the
maintainer's decision 6 of 2026-12-10; the beta's live acceptance, finding 5: 135.7 s and about 150 s on one call, v0.6.26
waiting without a limit, the step list standing on its first step, done, with the bar still).

* src/setup/rust/install.ps1 - Invoke-Codex under Get-InstalledPluginSource waits at most $CodexListSeconds (300):
  past it the codex.exe it started is ended and the uninstall explains how to check ownership before removal. Lifted out of the script and run against a stand-in codex.exe
  compiled here that sleeps (never Codex), with the limit made short.
* car-installer uses the same milestone, warning and time limit.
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

from setup_native import POWERSHELL, source  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
INSTALL = ROOT / "src" / "setup" / "rust" / "install.ps1"
INSTALL_PS1 = INSTALL.read_text(encoding="utf-8").replace("\r\n", "\n")
CSC = Path(os.environ.get("WINDIR", r"C:\Windows")) / "Microsoft.NET" / "Framework64" / "v4.0.30319" / "csc.exe"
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
        self.assertIn('w.fill("installer.done.plugin_left", &[("minutes", "5")])', source("pages"))

    def test_a_step_line_is_said_before_codex_is_asked(self):
        branch = self.branch()
        said = branch.index("Step 'Asking Codex which plugins it has (this can take a few minutes)'")
        self.assertLess(said, branch.index("$pluginSource = Get-InstalledPluginSource"))
        self.assertIn('("Asking Codex which plugins it has", 0.30, "codex_wait")', source("progress"))

    def test_a_timed_out_list_is_said_with_what_to_do_and_codex_is_not_asked_again(self):
        branch = self.branch()
        self.assertIn("if ($script:CodexTimedOut) {\n            # What v0.6.26 would leave", branch)
        self.assertIn("Warn ('Codex did not answer within ' + [int]($CodexListSeconds / 60) + ' minutes,", branch)
        self.assertIn("'       codex plugin remove ' + $PluginName + '@' + $MarketplaceName", branch)
        self.assertIn("'       codex plugin marketplace remove ' + $MarketplaceName", branch)
        self.assertIn("if (-not $script:CodexTimedOut) { $marketplaceRoot = Get-MarketplaceRoot", branch)
        timeout = branch.split("if ($script:CodexTimedOut) {", 1)[1].split("} elseif", 1)[0]
        self.assertNotIn("still lists", timeout)
        self.assertNotIn("left registered", timeout)
        self.assertLess(timeout.index("Only if the plugin shown belongs to this installation"),
                        timeout.index("codex plugin remove"))
        self.assertLess(timeout.index("codex plugin remove"), timeout.index("Only if the marketplace"))
        self.assertLess(timeout.index("Only if the marketplace also belongs to this installation"),
                        timeout.index("codex plugin marketplace remove"))
        # The window reads the warning as Warn prints it, trimmed: '  [!]  ' and the sentence.
        self.assertIn('self.plugin_left |= s.starts_with("[!]  Codex did not answer within ");', source("lines"))
        self.assertIn("function Warn { param([string]$m) Write-Host ('  [!]  ' + $m)", INSTALL_PS1)
