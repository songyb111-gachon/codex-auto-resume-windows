"""Packaged host detection, installation scripts and native window launches.

The Python and PowerShell walks use synthetic process tables. Native refusal, relaunch and
foreground cases run in car-window, car-installer and car-platform.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
from test_installer import VOICE, block, run_probe  # noqa: E402

CRATES = ROOT / "src" / "rust" / "crates"
CSC = Path(os.environ.get("WINDIR", r"C:\Windows")) / "Microsoft.NET" / "Framework64" / "v4.0.30319" / "csc.exe"
POWERSHELL = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32" / "WindowsPowerShell" / "v1.0" / "powershell.exe"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
INSTALL = (ROOT / "src" / "setup" / "python" / "install.ps1").read_text(encoding="utf-8")
LOCALES = ROOT / "src" / "codex_auto_resume" / "locales"
CODEX = "OpenAI.Codex_2p2nqsd0c76g0"

# Synthetic process tables for Diagnostics. Each row gives pid, parent, creation time and package.
PY_CASES = {
    "packaged ancestor": (100, [(100, 90, 50, None), (90, 80, 40, None), (80, 4, 30, CODEX)]),
    "own package": (100, [(100, 90, 50, "Claude_pzs8sxrjxfjjc"), (90, 4, 40, None)]),
    "no package": (100, [(100, 90, 50, None), (90, 80, 40, None), (80, 4, 30, None)]),
    "parent created after its child": (100, [(100, 90, 50, None), (90, 80, 60, CODEX)]),
    "parent cannot be opened": (100, [(100, 90, 50, None), (90, 80, 0, None), (80, 4, 0, CODEX)]),
    "cycle": (100, [(100, 90, 10, None), (90, 80, 10, None), (80, 90, 10, None)]),
    "self as its own parent": (100, [(100, 100, 10, None)]),
}


class _Counting(dict):
    """A process table that counts its lookups."""
    lookups = 0

    def get(self, key, default=None):
        self.lookups += 1
        return super().get(key, default)


def _table(rows) -> _Counting:
    table = _Counting()
    for pid, parent, created, package in rows:
        dict.__setitem__(table, pid, (parent, created, package))
    return table


def _chain(depth_of_package: int) -> _Counting:
    """A line of ancestors under pid 1000, each created before its child, the package `depth_of_package` parents up."""
    rows, pid = [], 1000
    for depth in range(60):
        rows.append((pid, pid - 1, 10_000 - depth, "Far.away_abcdefghijklm" if depth == depth_of_package else None))
        pid -= 1
    return _table(rows)


class PythonWalkTests(unittest.TestCase):
    """win/kernel.py's walk: HostApp.Decide's answers over HostApp.Decide's tables, guard by guard, with no live
    process asked - each guard taken out fails one of these."""

    def setUp(self):
        from codex_auto_resume.win import kernel
        self.kernel = kernel

    def decide(self, case):
        start, rows = PY_CASES[case]
        table = _table(rows)
        return self.kernel.decide_host(start, table), table.lookups

    def test_the_same_answers_as_hostapp_decide(self):
        """Expected answers for each synthetic ancestry."""
        expected = {"packaged ancestor": CODEX, "own package": "Claude_pzs8sxrjxfjjc", "no package": None,
                    "parent created after its child": None, "parent cannot be opened": None, "cycle": None,
                    "self as its own parent": None}
        for case, found in expected.items():
            with self.subTest(case):
                self.assertEqual(self.decide(case)[0], found)

    def test_a_parent_created_after_its_child_is_not_its_parent(self):
        self.assertIsNone(self.decide("parent created after its child")[0])

    def test_a_parent_that_cannot_be_opened_ends_the_walk(self):
        found, lookups = self.decide("parent cannot be opened")
        self.assertIsNone(found)
        self.assertLessEqual(lookups, 2, "the walk went past a parent it could not open")

    def test_a_cycle_stops_at_once(self):
        for case in ("cycle", "self as its own parent"):
            with self.subTest(case):
                found, lookups = self.decide(case)
                self.assertIsNone(found)
                self.assertLessEqual(lookups, 4, "the walk went round the cycle")

    def test_the_walk_goes_as_far_as_hostapp_and_no_further(self):
        steps = self.kernel.HOST_MAX_STEPS
        self.assertEqual(steps, 32, "HostApp.MaxSteps")
        self.assertEqual(self.kernel.decide_host(1000, _chain(steps)), "Far.away_abcdefghijklm")
        table = _chain(steps + 1)
        self.assertIsNone(self.kernel.decide_host(1000, table))
        self.assertLessEqual(table.lookups, steps + 2)

    def test_the_apps_name_drops_the_publisher_id(self):
        self.assertEqual(self.kernel.app_name(CODEX), "OpenAI.Codex")
        self.assertEqual(self.kernel.app_name("NoHash"), "NoHash")
        self.assertEqual(self.kernel.app_name(None), "")

    def test_the_verdict_says_inside_outside_or_unknown_and_never_more_than_the_family(self):
        verdict = self.kernel.host_verdict
        start, rows = PY_CASES["packaged ancestor"]
        self.assertEqual(verdict(start, _table(rows)), {"state": "inside", "family": CODEX, "app": "OpenAI.Codex"})
        start, rows = PY_CASES["no package"]
        self.assertEqual(verdict(start, _table(rows))["state"], "outside")
        self.assertEqual(verdict(4242, _table(rows))["state"], "unknown", "a process not in the table")
        self.assertEqual(verdict(100, _table([(100, 90, 0, None)]))["state"], "unknown", "one that cannot be opened")
        odd = verdict(100, _table([(100, 90, 50, "C:\\Users\\ExampleUser\\not a family")]))
        self.assertEqual(odd, {"state": "inside", "family": None, "app": None}, "what is not a family name is not said")

    def test_a_watcher_id_given_to_a_newer_process_is_unknown(self):
        """The heartbeat says when the watcher started; a process with its id created later is another one."""
        epoch = 116444736000000000
        started_at = 1_800_000_000.0
        created = epoch + int(started_at * 1e7)
        rows = [(4242, 90, created, None), (90, 4, created - 10, CODEX)]
        verdict = self.kernel.host_verdict
        self.assertEqual(verdict(4242, _table(rows), started_by=started_at)["state"], "inside")
        later = [(4242, 90, created + int(60 * 1e7), None), (90, 4, created - 10, CODEX)]
        self.assertEqual(verdict(4242, _table(later), started_by=started_at)["state"], "unknown")
        self.assertEqual(verdict(4242, _table(later))["state"], "inside", "without a start to hold it to")

    def test_the_live_table_is_gathered_as_hostapp_gathers_it(self):
        """Parent by Toolhelp, each process opened once, the gathering ended where one cannot be opened, on a
        cycle and after the steps - with Windows stood in for, so no live process is asked."""
        from unittest.mock import patch
        kernel = self.kernel
        parents = {100: 90, 90: 80, 80: 70, 70: 4}
        opened = {100: (50, None), 90: (40, None), 80: (0, None), 70: (30, CODEX)}
        asked = []

        def fake_open(_k, pid, own):
            asked.append((pid, own))
            return opened[pid]
        with patch.object(kernel, "_toolhelp_parents", return_value=parents), \
                patch.object(kernel, "_opened", side_effect=fake_open), \
                patch.object(kernel.os, "getpid", return_value=100):
            table = kernel._host_table(object(), 100)
        self.assertEqual(sorted(table), [80, 90, 100], "gathering stops at the one that cannot be opened")
        self.assertEqual(asked[0], (100, True), "this process's own package is asked as its own")
        self.assertTrue(all(not own for _pid, own in asked[1:]))
        with patch.object(kernel, "_toolhelp_parents", return_value={100: 90, 90: 100}), \
                patch.object(kernel, "_opened", return_value=(10, None)), \
                patch.object(kernel.os, "getpid", return_value=1):
            self.assertEqual(sorted(kernel._host_table(object(), 100)), [90, 100], "a cycle is gathered once")
        long_line = {pid: pid - 1 for pid in range(2, 200)}
        with patch.object(kernel, "_toolhelp_parents", return_value=long_line), \
                patch.object(kernel, "_opened", return_value=(10, None)), \
                patch.object(kernel.os, "getpid", return_value=1):
            self.assertEqual(len(kernel._host_table(object(), 199)), kernel.HOST_MAX_STEPS + 2)

    def test_it_never_raises(self):
        from unittest.mock import patch
        with patch.object(self.kernel, "_kernel", side_effect=OSError("boom")):
            self.assertEqual(self.kernel.host_app(), {"state": "unknown", "family": None, "app": None})


# ----------------------------------------------------------------------- install.ps1
GATE = block(INSTALL, "$script:HostAppSource = @'", "$outsideSwitches = @(")

# What a run outside is given (Get-OutsideVariables' CODEX_AUTO_RESUME_RELAY_* lines) written back as the call it
# makes, its chosen variables first: the stand-in launchers below print it, so a test reads what would run outside.
SHOW_CALL = r"""
function global:Show-OutsideCall {
    param([string[]]$Variables)
    $given = @{}
    foreach ($entry in $Variables) {
        $at = $entry.IndexOf('=')
        $given[$entry.Substring(24, $at - 24)] = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($entry.Substring($at + 1)))
    }
    $quote = { param($text) "'" + ([string]$text -replace "'", "''") + "'" }
    $call = '& ' + (& $quote $given['SCRIPT'])
    for ($i = 0; $i -lt [int]$given['SWITCHES']; $i++) { $call += ' -' + $given['SWITCH_' + $i] }
    for ($i = 0; $i -lt [int]$given['VALUES']; $i++) { $call += ' -' + $given['VALUE_NAME_' + $i] + ' ' + (& $quote $given['VALUE_' + $i]) }
    for ($i = 0; $i -lt [int]$given['ARGUMENTS']; $i++) { $call += ' ' + (& $quote $given['ARGUMENT_' + $i]) }
    for ($i = [int]$given['VARIABLES'] - 1; $i -ge 0; $i--) { $call = '$env:' + $given['VARIABLE_NAME_' + $i] + ' = ' + (& $quote $given['VARIABLE_' + $i]) + ' | ' + $call }
    return $call
}
"""

# A table builder and a launcher of the test's own, defined after the script's so they are the ones called.
STUBS = SHOW_CALL + r"""
$script:launched = 0
function Get-ProcessTable {
    param([int]$Self)
    $table = @{}
    $table[$Self] = @{ Parent = 41; Created = 50; Package = $null }
    $table[41] = @{ Parent = 40; Created = 40; Package = $null }
    $table[40] = @{ Parent = 4; Created = 30; Package = $env:CAR_PACKAGE }
    return $table
}
function Invoke-Outside {
    param([string]$Source, [string[]]$Variables, [string]$Log, [string]$CodeFile)
    $script:launched++
    Write-Host ('SOURCE ' + (Show-OutsideCall $Variables) + ' | ' + ($Source -replace "`r`n", ' | '))
    if ($env:CAR_LAUNCH -eq 'fail') { return $null }
    return 7
}
"""

DECIDE = r"""
Add-Type -TypeDefinition @'
public class CountingTable : System.Collections.Hashtable
{
    public int Lookups;
    public override object this[object key] { get { Lookups++; return base[key]; } set { base[key] = value; } }
}
'@
function Table($rows) {
    $table = New-Object CountingTable
    foreach ($row in $rows) { $table[[int]$row[0]] = @{ Parent = [int]$row[1]; Created = [long]$row[2]; Package = $row[3] } }
    return ,$table
}
$cases = [ordered]@{
    'packaged ancestor' = @(@(100, 90, 50, $null), @(90, 80, 40, $null), @(80, 4, 30, 'OpenAI.Codex_2p2nqsd0c76g0'))
    'own package' = @(@(100, 90, 50, 'Claude_pzs8sxrjxfjjc'), @(90, 4, 40, $null))
    'no package' = @(@(100, 90, 50, $null), @(90, 80, 40, $null), @(80, 4, 30, $null))
    'parent created after its child' = @(@(100, 90, 50, $null), @(90, 80, 60, 'OpenAI.Codex_2p2nqsd0c76g0'))
    'parent cannot be opened' = @(@(100, 90, 50, $null), @(90, 80, 0, $null), @(80, 4, 0, 'OpenAI.Codex_2p2nqsd0c76g0'))
    'cycle' = @(@(100, 90, 10, $null), @(90, 80, 10, $null), @(80, 90, 10, $null))
}
$answers = [ordered]@{}
foreach ($name in $cases.Keys) {
    $table = Table $cases[$name]
    $found = Find-PackagedAncestor -Table $table -Self 100
    $answers[$name] = @{ found = $found; lookups = $table.Lookups }
}
'JSON ' + ($answers | ConvertTo-Json -Compress)
"""


@unittest.skipUnless(POWERSHELL.is_file(), "the installer is PowerShell on Windows")
class InstallerGateTests(unittest.TestCase):
    """install.ps1's own functions, lifted out of it, with its process table and its launcher stubbed."""

    def run_gate(self, script: str, **environment) -> subprocess.CompletedProcess:
        saved = {name: os.environ.get(name) for name in ("CAR_PACKAGE", "CAR_LAUNCH", "CODEX_AUTO_RESUME_OUTSIDE")}
        try:
            for name in saved:
                os.environ.pop(name, None)
            os.environ.update(environment)
            done = run_probe(VOICE + GATE + STUBS, script)
        finally:
            for name, value in saved.items():
                if value is None:
                    os.environ.pop(name, None)
                else:
                    os.environ[name] = value
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        return done

    RESOLVE = ("$code = Resolve-OutsideRun -Script 'C:\\x\\install.ps1' -Switches @('Silent', 'SkipStartup') "
               "-Values @{ PluginName = 'codex-auto-resume'; MarketplaceName = 'it''s' }\n"
               "'CODE ' + $(if ($null -eq $code) { 'none' } else { $code })\n"
               "'LAUNCHED ' + $script:launched\n"
               "'MARK ' + [string]$env:CODEX_AUTO_RESUME_OUTSIDE + '.'\n")

    def lines(self, done, prefix):
        return [line[len(prefix):] for line in done.stdout.splitlines() if line.startswith(prefix)]

    def test_the_decision_over_tables_of_its_own(self):
        done = self.run_gate(DECIDE)
        answers = json.loads(self.lines(done, "JSON ")[0])
        self.assertEqual(answers["packaged ancestor"]["found"], CODEX)
        self.assertEqual(answers["own package"]["found"], "Claude_pzs8sxrjxfjjc")
        for case in ("no package", "parent created after its child", "parent cannot be opened", "cycle"):
            with self.subTest(case):
                self.assertIsNone(answers[case]["found"])
        self.assertLessEqual(answers["cycle"]["lookups"], 4, "the walk went round the cycle")

    def test_inside_it_runs_again_outside_with_its_parameters_and_ends_with_that_code(self):
        done = self.run_gate(self.RESOLVE, CAR_PACKAGE=CODEX)
        self.assertEqual(self.lines(done, "CODE "), ["7"])
        self.assertEqual(self.lines(done, "LAUNCHED "), ["1"])
        source = self.lines(done, "SOURCE ")[0]
        self.assertIn("& 'C:\\x\\install.ps1' -Silent -SkipStartup -MarketplaceName 'it''s' -PluginName 'codex-auto-resume'",
                      source)
        self.assertIn("*>&1", source)
        self.assertIn("exit $relayCode", source)
        self.assertNotIn("[!]", done.stdout, "a relaunch that worked says nothing of its own")

    def test_outside_it_carries_on_and_starts_nothing(self):
        done = self.run_gate(self.RESOLVE)
        self.assertEqual(self.lines(done, "CODE "), ["none"])
        self.assertEqual(self.lines(done, "LAUNCHED "), ["0"])

    def test_the_mark_stops_a_second_relaunch_and_goes_no_further(self):
        done = self.run_gate(self.RESOLVE, CAR_PACKAGE=CODEX, CODEX_AUTO_RESUME_OUTSIDE="1")
        self.assertEqual(self.lines(done, "CODE "), ["none"])
        self.assertEqual(self.lines(done, "LAUNCHED "), ["0"], "a run outside never relaunches")
        self.assertEqual(self.lines(done, "MARK "), ["."], "its children ask for themselves")

    def test_a_relaunch_that_fails_carries_on_and_says_once_what_stays_inside(self):
        done = self.run_gate(self.RESOLVE, CAR_PACKAGE=CODEX, CAR_LAUNCH="fail")
        self.assertEqual(self.lines(done, "CODE "), ["none"])
        warnings = [line for line in done.stdout.splitlines() if line.startswith("  [!]")]
        self.assertEqual(len(warnings), 1, done.stdout)
        self.assertIn("may be running inside OpenAI.Codex.", warnings[0])
        for named in ("Settings > Apps", "sign-in", "Start menu", "Repair installation"):
            self.assertIn(named, warnings[0])

    def test_every_word_of_it_allows_for_an_ancestor_that_keeps_no_private_view(self):
        """A packaged ancestor is not always an app with a private view - Windows Terminal is packaged, and a shell in
        one of its tabs counts as inside it. The relaunch is kept (it costs nothing there); what is said where it fails
        says what may be so: the scripts' warning, and the window's English, which is the catalog's."""
        catalog = json.loads((LOCALES / "en.json").read_text(encoding="utf-8"))
        self.assertTrue(catalog["diag.inside_app"].startswith("This Dashboard may have been opened from inside {app}."))
        self.assertTrue(catalog["installer.inside_app"].startswith("This may have been started from inside {app}."))
        native = json.loads((CRATES / "car-words" / "locales" / "en.json").read_text(encoding="utf-8"))
        for key in ("diag.inside_app", "installer.inside_app"):
            self.assertEqual(native[key], catalog[key])
        for script in (INSTALL, BOOTSTRAP_TEXT):
            self.assertIn("Warn ('This may be running inside ' + $name", outside_gate(script))
            self.assertNotIn("This runs inside", script)

    def test_the_gate_runs_before_anything_else_the_script_does(self):
        gate = INSTALL.index("$outsideCode = Resolve-OutsideRun -Script $PSCommandPath")
        self.assertLess(gate, INSTALL.index("New-Object System.Threading.Mutex($false, 'Local\\CodexAutoResume.Install')"))
        self.assertLess(gate, INSTALL.index("Write-Host 'Codex Auto Resume'"))
        self.assertIn("if ($null -ne $outsideCode) { exit $outsideCode }", INSTALL)
        for switch in ("SkipStartup", "Uninstall", "Purge", "AllowEditionChange", "Silent"):
            self.assertRegex(INSTALL, r"param\(\s[\s\S]*\[switch\]\$%s\b" % switch)
            self.assertIn("'%s'" % switch, INSTALL[INSTALL.index("$outsideSwitches = @("):gate])
        launch = block(INSTALL, "function Invoke-Outside", "function Resolve-OutsideRun")
        self.assertIn("ShowWindow = [uint16]0", launch, "no console window shows")
        self.assertIn("'CODEX_AUTO_RESUME_OUTSIDE=1'", launch)
        self.assertIn("[Environment]::GetEnvironmentVariables()", launch, "the run outside gets this run's environment")


# The run outside, for real but not through WMI: Win32_ProcessStartup and Win32_Process.Create stand in as functions,
# which are found before cmdlets. The startup object is written down; Create starts the very command line it is given
# as an ordinary hidden child of the probe, so the relay, the exit code and the source the run outside executes are the
# script's own. The stand-in for the work prints two lines, one of them Korean, adds a last line with no line end to
# the log by itself, and ends with 7.
RELAY = r"""
$script:startupSeen = $null
function New-CimInstance {
    [CmdletBinding()]
    param([string]$ClassName, [switch]$ClientOnly, [hashtable]$Property)
    $script:startupSeen = $Property
    return $Property
}
function Invoke-CimMethod {
    [CmdletBinding()]
    param([string]$ClassName, [string]$MethodName, [hashtable]$Arguments)
    $line = [string]$Arguments.CommandLine
    $close = $line.IndexOf('"', 1)
    $info = New-Object System.Diagnostics.ProcessStartInfo($line.Substring(1, $close - 1), $line.Substring($close + 2))
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.EnvironmentVariables.Clear()
    foreach ($entry in @($script:startupSeen.EnvironmentVariables)) {
        $at = $entry.IndexOf('=')
        if ($at -gt 0) { $info.EnvironmentVariables[$entry.Substring(0, $at)] = $entry.Substring($at + 1) }
    }
    $process = [System.Diagnostics.Process]::Start($info)
    return [pscustomobject]@{ ReturnValue = 0; ProcessId = $process.Id }
}
$folder = $env:CAR_FOLDER
$log = Join-Path $folder 'output.txt'
$codeFile = Join-Path $folder 'code.txt'
$env:CAR_LOG = $log
$env:CAR_PROBE_VAR = 'present'
$variables = Get-OutsideVariables -Script $env:CAR_STAND_IN -Switches @('Silent') -Log $log -CodeFile $codeFile
$code = Invoke-Outside -Source (Get-OutsideSource) -Variables $variables -Log $log -CodeFile $codeFile
'CODE ' + $code
'ENV ' + (@($script:startupSeen.EnvironmentVariables) -join '|')
'SHOW ' + $script:startupSeen.ShowWindow
"""

STAND_IN = """param([switch]$Silent)
Write-Host ('first line, silent ' + $Silent)
Write-Host 'Korean: 한국어'
Write-Host ('relay variables left ' + @(Get-ChildItem Env: | Where-Object { $_.Name -like 'CODEX_AUTO_RESUME_RELAY_*' }).Count)
[IO.File]::AppendAllText($env:CAR_LOG, 'last line without an end', (New-Object System.Text.UTF8Encoding $false))
exit 7
"""


@unittest.skipUnless(POWERSHELL.is_file(), "the installer is PowerShell on Windows")
class RelayTests(unittest.TestCase):
    """install.ps1's relay, exit code and environment, run for real against a stand-in for the process outside."""

    @classmethod
    def setUpClass(cls):
        cls.work = Path(tempfile.mkdtemp(prefix="host-app-relay-"))
        stand_in = cls.work / "stand-in.ps1"
        stand_in.write_text(STAND_IN, encoding="utf-8-sig")
        folder = cls.work / "outside"
        folder.mkdir()
        saved = {name: os.environ.get(name) for name in ("CAR_FOLDER", "CAR_STAND_IN")}
        os.environ.update(CAR_FOLDER=str(folder), CAR_STAND_IN=str(stand_in))
        try:
            cls.done = run_probe(VOICE + GATE, RELAY)
        finally:
            for name, value in saved.items():
                if value is None:
                    os.environ.pop(name, None)
                else:
                    os.environ[name] = value

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.work, ignore_errors=True)

    def lines(self, prefix):
        return [line[len(prefix):] for line in self.done.stdout.splitlines() if line.startswith(prefix)]

    def test_what_the_run_outside_prints_is_passed_on_line_by_line_with_the_last_unended_line(self):
        printed = self.done.stdout.splitlines()
        self.assertEqual(self.done.returncode, 0, self.done.stdout + self.done.stderr)
        for line in ("first line, silent True", "Korean: 한국어", "relay variables left 0", "last line without an end"):
            with self.subTest(line):
                self.assertIn(line, printed)
        self.assertLess(printed.index("first line, silent True"), printed.index("last line without an end"))

    def test_its_exit_code_is_the_run_s(self):
        self.assertEqual(self.lines("CODE "), ["7"], self.done.stdout + self.done.stderr)

    def test_the_run_outside_gets_this_run_s_environment_and_the_mark_with_no_window(self):
        environment = self.lines("ENV ")[0].split("|")
        self.assertIn("CAR_PROBE_VAR=present", environment)
        self.assertIn("CODEX_AUTO_RESUME_OUTSIDE=1", environment)
        self.assertEqual([entry for entry in environment if entry.startswith("CODEX_AUTO_RESUME_OUTSIDE=")],
                         ["CODEX_AUTO_RESUME_OUTSIDE=1"])
        self.assertEqual(self.lines("SHOW "), ["0"])
        self.assertIn("CODEX_AUTO_RESUME_RELAY_SWITCHES=MQ==", environment, "what it is to do travels in the block")


# ----------------------------------------------------------------------- bootstrap.ps1's repair branch
BOOTSTRAP_TEXT = (ROOT / "scripts" / "bootstrap.ps1").read_text(encoding="utf-8")


def outside_gate(text: str) -> str:
    """The outside gate as a script carries it: from its first line to its end marker."""
    start = text.index("# Opens a process for limited query")
    return text[start:text.index("# <<< the outside gate", start)]


# The installation's runtime\python.exe, standing in: it says how it was run, and ends with 5.
FAKE_PYTHON = r"""
static class FakePython
{
    static int Main(string[] args)
    {
        System.Console.WriteLine("FAKE-PYTHON args=" + string.Join(" ", args) + " marker=" +
                                 System.Environment.GetEnvironmentVariable("CODEX_AUTO_RESUME_OUTSIDE"));
        string ran = System.Environment.GetEnvironmentVariable("CAR_RAN");
        if (!string.IsNullOrEmpty(ran)) System.IO.File.AppendAllText(ran, string.Join(" ", args) + "\n");
        // 5 unless a case says otherwise: CAR_PROBE_CODE for `watcher-running`, CAR_SETUP_CODE for anything else.
        // The script's command follows the interpreter's options (-X disable-remote-debug, v0.6.19-beta.3) and the script.
        int script = 0;
        while (script < args.Length && args[script].StartsWith("-")) script += args[script] == "-X" ? 2 : 1;
        string said = System.Environment.GetEnvironmentVariable(
            args.Length > script + 1 && args[script + 1] == "watcher-running" ? "CAR_PROBE_CODE" : "CAR_SETUP_CODE");
        int code;
        return int.TryParse(said, out code) ? code : 5;
    }
}
"""

# Aliases are found before functions, so these stand in for the script's own Get-ProcessTable and Invoke-Outside
# while the whole script runs: a process table with or without a packaged parent, and a launcher that writes down
# what it would run outside and answers 7, or fails.
ALIASED = SHOW_CALL + r"""
function global:Fake-ProcessTable {
    param([int]$Self)
    $table = @{}
    $table[$Self] = @{ Parent = 41; Created = 50; Package = $null }
    $table[41] = @{ Parent = 4; Created = 40; Package = $env:CAR_PACKAGE }
    return $table
}
function global:Fake-Outside {
    param([string]$Source, [string[]]$Variables, [string]$Log, [string]$CodeFile)
    Write-Host ('SOURCE ' + (Show-OutsideCall $Variables) + ' | ' + ($Source -replace "`r`n", ' | '))
    if ($env:CAR_LAUNCH -eq 'fail') { return $null }
    if ($env:CAR_OUTSIDE_CODE) { return [int]$env:CAR_OUTSIDE_CODE }
    return 7
}
Set-Alias -Scope Global Get-ProcessTable Fake-ProcessTable
Set-Alias -Scope Global Invoke-Outside Fake-Outside
"""


@unittest.skipUnless(CSC.is_file() and POWERSHELL.is_file(), "needs the in-box compiler and PowerShell")
class BootstrapRepairTests(unittest.TestCase):
    """bootstrap.ps1 at the version already installed checks the installation over with its own setup, never
    through install.ps1: inside another app's view that setup runs outside, as install.ps1 does (v0.6.17). The whole
    script runs over a scratch plugin and a scratch home at the same version, with the network stubbed as
    tests/test_edition_bootstrap.py stubs it and the installation's python a stand-in."""

    @classmethod
    def setUpClass(cls):
        from test_edition_bootstrap import NOWHERE, RELEASE, RUN
        cls.run_script = ALIASED + RUN
        cls.work = Path(tempfile.mkdtemp(prefix="host-app-bootstrap-"))
        plugin = cls.work / "plugin"
        (plugin / "scripts").mkdir(parents=True)
        (plugin / ".codex-plugin").mkdir()
        shutil.copyfile(ROOT / "scripts" / "bootstrap.ps1", plugin / "scripts" / "bootstrap.ps1")
        manifest = json.loads((ROOT / ".codex-plugin" / "plugin.json").read_text(encoding="utf-8"))
        (plugin / ".codex-plugin" / "plugin.json").write_text(json.dumps(dict(manifest, version="9.9.9")),
                                                               encoding="utf-8")
        release = dict(RELEASE, download=NOWHERE + "/download/v{version}/", latest=NOWHERE + "/latest")
        (plugin / "scripts" / "release.json").write_text(json.dumps(release), encoding="utf-8")
        cls.script = plugin / "scripts" / "bootstrap.ps1"
        cls.home = cls.work / "home"
        (cls.home / "runtime").mkdir(parents=True)
        (cls.home / "app" / ".codex-plugin").mkdir(parents=True)
        (cls.home / "app" / ".codex-plugin" / "plugin.json").write_text(
            json.dumps({"name": "codex-auto-resume", "version": "9.9.9"}), encoding="utf-8")
        (cls.home / "app" / "scripts").mkdir()
        (cls.home / "app" / "src" / "codex_auto_resume").mkdir(parents=True)
        source = cls.work / "fake.cs"
        source.write_text(FAKE_PYTHON, encoding="utf-8")
        cls.python = cls.home / "runtime" / "python.exe"
        built = subprocess.run([str(CSC), "/nologo", "/target:exe", "/out:" + str(cls.python), str(source)],
                               capture_output=True, text=True, encoding="mbcs", errors="replace", timeout=300,
                               creationflags=NO_WINDOW)
        cls.built = built.returncode == 0
        cls.temp = cls.work / "temp"
        cls.temp.mkdir()

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.work, ignore_errors=True)

    def run_it(self, **environment):
        if not self.built:
            self.fail("the stand-in python did not build")
        values = dict(os.environ, CODEX_AUTO_RESUME_PLUGIN_HOME=str(self.home), TEMP=str(self.temp),
                      TMP=str(self.temp), CAR_SCRIPT=str(self.script), CAR_ARGUMENTS="{}",
                      CAR_REQUESTS=str(self.work / "requests.txt"), CAR_INSTALLED=str(self.work / "installed.json"),
                      CAR_LATEST="")
        for name in ("CAR_PACKAGE", "CAR_LAUNCH", "CODEX_AUTO_RESUME_OUTSIDE", "CAR_SETUP_CODE", "CAR_PROBE_CODE",
                     "CAR_OUTSIDE_CODE"):
            values.pop(name, None)
        values.update(environment)
        done = subprocess.run([str(POWERSHELL), "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
                               "-Command", self.run_script], stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                              text=True, encoding="utf-8", errors="replace", timeout=300, env=values,
                              creationflags=NO_WINDOW)
        self.assertIn("already installed", done.stdout, done.stdout[-2000:])
        return done.returncode, done.stdout

    def test_inside_the_check_over_runs_outside_and_ends_with_its_code(self):
        code, output = self.run_it(CAR_PACKAGE=CODEX)
        self.assertEqual(code, 7, output[-2000:])
        sources = [line for line in output.splitlines() if line.startswith("SOURCE ")]
        self.assertEqual(len(sources), 1, output[-2000:])
        setup = self.home / "app" / "scripts" / "plugin_setup.py"
        self.assertIn("& '%s' '-X' 'disable-remote-debug' '%s' 'setup' '--keep-state'" % (self.python, setup), sources[0])
        self.assertNotIn("FAKE-PYTHON", output, "the setup ran here as well")

    def test_a_relaunch_that_fails_runs_it_here_and_says_so_once(self):
        code, output = self.run_it(CAR_PACKAGE=CODEX, CAR_LAUNCH="fail")
        self.assertEqual(code, 5, output[-2000:])
        self.assertIn("FAKE-PYTHON args=", output)
        self.assertEqual(len([line for line in output.splitlines() if line.startswith("  [!]")]), 1, output[-2000:])

    def test_a_watcher_that_started_after_the_setup_s_wait_ends_the_check_over_with_0(self):
        """v0.6.17 live acceptance: setup's 2 - it could not confirm the watcher within its wait - is looked at once
        more (plugin_setup.py watcher-running), here and after a run outside alike, and a watcher holding its mutex
        by then is running: 0. One still not running stays 2."""
        setup = self.home / "app" / "scripts" / "plugin_setup.py"
        for environment, expected in (({"CAR_SETUP_CODE": "2", "CAR_PROBE_CODE": "0"}, 0),
                                      ({"CAR_SETUP_CODE": "2", "CAR_PROBE_CODE": "2"}, 2),
                                      ({"CAR_PACKAGE": CODEX, "CAR_OUTSIDE_CODE": "2", "CAR_PROBE_CODE": "0"}, 0),
                                      ({"CAR_PACKAGE": CODEX, "CAR_OUTSIDE_CODE": "2", "CAR_PROBE_CODE": "2"}, 2)):
            with self.subTest(environment):
                code, output = self.run_it(**environment)
                self.assertEqual(code, expected, output[-2000:])
                self.assertIn("FAKE-PYTHON args=-X disable-remote-debug %s watcher-running" % setup, output)

    def test_only_a_2_is_looked_at_again(self):
        code, output = self.run_it(CAR_SETUP_CODE="1", CAR_PROBE_CODE="0")
        self.assertEqual(code, 1, output[-2000:])
        self.assertNotIn("watcher-running", output)

    def test_the_mark_and_a_run_outside_any_app_run_it_here(self):
        for environment in ({"CAR_PACKAGE": CODEX, "CODEX_AUTO_RESUME_OUTSIDE": "1"}, {}):
            with self.subTest(environment):
                code, output = self.run_it(**environment)
                self.assertEqual(code, 5, output[-2000:])
                self.assertIn("FAKE-PYTHON args=", output)
                self.assertIn("setup --keep-state", output)
                self.assertNotIn("SOURCE ", output)
                self.assertNotIn("  [!]", output)

    # ------------------------------------------------------------------ the other two runs of the installed setup
    # The downgrade path's `remove-entry` (Remove-EntryBeforeOlder) and a failed conversion's `setup --keep-state`
    # (Start-CurrentWatcher) write the registry too, so they go through the gate as the repair branch does. Each is
    # lifted out of the script with the gate and run alone, with the process table and launcher stubbed and the
    # stand-in python writing down that it ran here.
    LIFTED = ("Find-PackagedAncestor", "Get-OutsideSource", "Get-OutsideVariables", "Resolve-OutsideRun", "Invoke-InstalledSetup",
              "Remove-EntryBeforeOlder", "Start-CurrentWatcher", "Get-VersionParts", "Compare-ProductVersion")
    CALLS = SHOW_CALL + r"""
$EntryFrom = '0.6.16'
$script:sources = @()
$script:warned = @()
function Get-ProcessTable {
    param([int]$Self)
    $table = @{}
    $table[$Self] = @{ Parent = 41; Created = 50; Package = $null }
    $table[41] = @{ Parent = 4; Created = 40; Package = $env:CAR_PACKAGE }
    return $table
}
function Invoke-Outside {
    param([string]$Source, [string[]]$Variables, [string]$Log, [string]$CodeFile)
    $script:sources += ,((Show-OutsideCall $Variables) + ' | ' + ($Source -replace "`r`n", ' | '))
    if ($env:CAR_LAUNCH -eq 'fail') { return $null }
    return 0
}
function Warn { param([string]$m) $script:warned += ,$m }
$answer = $null
if ($env:CAR_WHICH -eq 'entry') { $answer = Remove-EntryBeforeOlder -Home_ $env:CAR_HOME -Installed '0.6.16' -Target '0.6.15' }
else { Start-CurrentWatcher -Home_ $env:CAR_HOME }
@{ answer = $answer; sources = @($script:sources); warned = @($script:warned) } | ConvertTo-Json -Compress
"""

    def call(self, which, **environment):
        from test_edition_bootstrap import LIFT
        ran = self.work / "ran.txt"
        if ran.exists():
            ran.unlink()
        values = dict(os.environ, CAR_SCRIPT=str(ROOT / "scripts" / "bootstrap.ps1"), CAR_FUNCTIONS=",".join(self.LIFTED),
                      CAR_CASES="[]", CAR_HOME=str(self.home), CAR_WHICH=which, CAR_RAN=str(ran))
        for name in ("CAR_PACKAGE", "CAR_LAUNCH", "CODEX_AUTO_RESUME_OUTSIDE"):
            values.pop(name, None)
        values.update(environment)
        done = subprocess.run([str(POWERSHELL), "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
                               "-Command", LIFT + self.CALLS], capture_output=True, text=True, encoding="utf-8",
                              errors="replace", timeout=300, env=values, creationflags=NO_WINDOW)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        answer = json.loads(done.stdout.strip().splitlines()[-1])
        here = ran.read_text(encoding="utf-8").splitlines() if ran.exists() else []
        return answer, here

    def check_gated(self, which, command):
        answer, here = self.call(which, CAR_PACKAGE=CODEX)
        self.assertEqual(len(answer["sources"]), 1, answer)
        self.assertIn("'%s'" % (self.home / "app" / "scripts" / "plugin_setup.py"), answer["sources"][0])
        self.assertIn(command, answer["sources"][0])
        self.assertEqual(here, [], "it ran here as well")
        self.assertEqual(answer["warned"], [])
        if which == "entry":
            self.assertEqual(answer["answer"], "removed", "the code of the run outside decides")
        answer, here = self.call(which, CAR_PACKAGE=CODEX, CAR_LAUNCH="fail")
        self.assertEqual(len(answer["warned"]), 1, answer)
        self.assertEqual(len(here), 1, "a relaunch that fails runs it here")
        for environment in ({"CAR_PACKAGE": CODEX, "CODEX_AUTO_RESUME_OUTSIDE": "1"}, {}):
            with self.subTest(environment):
                answer, here = self.call(which, **environment)
                self.assertEqual(answer["sources"], [])
                self.assertEqual(len(here), 1)

    def test_the_downgrade_s_remove_entry_runs_outside_as_the_repair_does(self):
        self.check_gated("entry", "'remove-entry'")

    def test_a_failed_conversion_s_watcher_start_runs_outside_as_the_repair_does(self):
        self.check_gated("watcher", "'setup' '--keep-state'")

    def test_the_two_scripts_carry_one_gate(self):
        """Both scripts ship in every archive, but neither finds the other from everywhere it runs (the kept
        uninstaller, Codex's copy of the plugin), so each carries the gate; this holds the copies equal."""
        self.assertEqual(outside_gate(BOOTSTRAP_TEXT), outside_gate(INSTALL))
        branch = BOOTSTRAP_TEXT[BOOTSTRAP_TEXT.index("Step 'Checking it over'"):]
        gate = branch.index("$outsideCode = Resolve-OutsideRun -Script $python -Arguments $arguments")
        self.assertLess(branch.index("$held = $lock.WaitOne(0)"), gate, "the lock is held while it runs outside")
        self.assertLess(gate, branch.index("& $python @arguments"))


def native(crate, source):
    return (CRATES / crate / "src" / source).read_text(encoding="utf-8")


class WiringTests(unittest.TestCase):
    def test_the_native_walk_stops_on_cycles_reuse_and_missing_creation_times(self):
        walk = native("car-platform", "kernel.rs").split("fn nearest<", 1)[1].split("\n}", 1)[0]
        self.assertLess(walk.index("return row.2.clone()"), walk.index("for _ in 0..HOST_MAX_STEPS"))
        self.assertIn("let mut seen = vec![start]", walk)
        self.assertIn("parent.1 == 0 || seen.contains(&row.0) || parent.1 > row.1", walk)
        self.assertIn("seen.push(row.0)", walk)

    def test_the_setup_asks_before_opening_and_the_dashboard_preserves_the_marker(self):
        setup = native("car-installer", "live.rs")
        launch = setup.index("if relaunch(host.family.is_some(), outside, &args, desktop::outside)")
        self.assertLess(launch, setup.index("let result = present("))
        self.assertIn("dashboard::open(&root, None)", setup)
        reopen = native("car-window", "app/replacement.rs")
        self.assertIn("next.arguments(&edition(&next), data.stuck.is_some(), false)", reopen)

    def test_every_language_says_both_with_the_app_named(self):
        catalogs = sorted(LOCALES.glob("*.json"))
        self.assertEqual(len(catalogs), 22)
        for catalog in catalogs:
            words = json.loads(catalog.read_text(encoding="utf-8"))
            copy = json.loads((CRATES / "car-words" / "locales" / catalog.name).read_text(encoding="utf-8"))
            for key in ("diag.inside_app", "installer.inside_app"):
                with self.subTest(catalog=catalog.name, key=key):
                    self.assertIn("{app}", words.get(key, ""))
                    self.assertEqual(copy[key], words[key])


class FrontTests(unittest.TestCase):
    def test_a_window_opened_by_the_user_comes_forward(self):
        self.assertIn("show(&window, &request, behind);", native("car-window", "app.rs"))
        show = native("car-window", "app/opening.rs").split("pub(super) fn show(", 1)[1].split("pub(super) fn motion(", 1)[0]
        self.assertRegex(show, r"else if request\.front\(false\) \{\s*window\.come_forward\(\)")
        self.assertIn("live.native.handle.come_forward()", native("car-installer", "live.rs"))
        peer = native("car-platform", "ui/peer.rs").split("fn come_forward(", 1)[1].split("fn forward(", 1)[0]
        self.assertRegex(peer, r"native::minimised\(window\),\s*\|\| native::show\(window, SW_RESTORE\),\s*"
                               r"\|\| native::activate\(window\),\s*\|\| raise\(window\),")
        calls = native("car-platform", "win.rs").split("mod window {", 1)[1].split("\n}", 1)[0]
        for name, asked in {"minimised": "IsIconic(window)", "show": "ShowWindow(window, command)",
                            "activate": "SetForegroundWindow(window) }.as_bool()"}.items():
            with self.subTest(name=name):
                self.assertIn(asked, calls.split("fn %s(" % name, 1)[1].split("\n    }", 1)[0])

    def test_the_relaunch_lets_the_new_window_take_the_foreground(self):
        desktop = native("car-platform", "ui/desktop.rs")
        self.assertLess(desktop.index("AllowSetForegroundWindow(ASFW_ANY)"), desktop.index(".ShellExecute("))


if __name__ == "__main__":
    unittest.main()
