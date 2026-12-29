"""The shipped installer's local registration and bootstrap's request limits, with no real CLI or network."""
from __future__ import annotations

import json
import os
import re
from pathlib import Path
import subprocess
import tempfile
import unittest

from test_standards_fk import document_languages
from test_bootstrap_bounded_download import BOUNDED, CALL, WANTED
from test_bootstrap_streamed_download import ARCHIVE, ASSETS, BOOTSTRAP, POWERSHELL, SIZE, STANDIN_PROBE, redirect

ROOT = Path(__file__).resolve().parents[1]
INSTALL = (ROOT / "src/setup/rust/install.ps1").read_text(encoding="utf-8")
SCRIPT = BOOTSTRAP.read_text(encoding="utf-8")


def run_ps(script, **values):
    with tempfile.TemporaryDirectory(prefix="car-v0629-sta-standards-") as folder:
        env = dict(os.environ, USERPROFILE=folder, LOCALAPPDATA=folder, CODEX_HOME=folder,
                   CODEX_AUTO_RESUME_PLUGIN_HOME=folder, PSModuleAnalysisCachePath=str(Path(folder) / "cache"),
                   **values)
        return subprocess.run([str(POWERSHELL), "-NoProfile", "-NonInteractive", "-Command", script],
                              env=env, capture_output=True, text=True, encoding="utf-8", errors="replace",
                              timeout=120, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))


class ProcessQueries(unittest.TestCase):
    def test_no_process_query_names_a_command_line(self):
        # Only Create takes our own arguments. Check WQL, projections and property reads alike.
        for name, source in (("installer", INSTALL), ("bootstrap", SCRIPT)):
            with self.subTest(script=name):
                without_create = re.sub(
                    r"(?im)Invoke-CimMethod -ClassName Win32_Process -MethodName Create[^\n]*-Arguments @\{\s*"
                    r"CommandLine\s*=\s*\$line;", "", source)
                self.assertIsNone(re.search(r"(?i)\bCommandLine\b", without_create))


@unittest.skipUnless(POWERSHELL.is_file(), "Windows PowerShell required")
class SetupBoundaries(unittest.TestCase):
    def test_an_interrupted_uninstall_still_checks_for_a_watcher(self):
        gate = INSTALL[INSTALL.index("    $OwnedHome = Resolve-Canonical (@($verify)[-1])"):
                       INSTALL.index("    $blockers = Get-UninstallBlocker")]
        probe = r"""
$ErrorActionPreference = 'Stop'
$finishing = $true
$verify = @('owned', $env:CODEX_HOME)
$AppDir = $env:CODEX_HOME
function Resolve-Canonical($p) { $p }
function Test-PathInside { $true }
function Fail {}
function Get-OwnedWatcherProcess {
    if ($env:CAR_STATE -eq 'unknown') { throw 'no process information' }
    if ($env:CAR_STATE -eq 'running') { return ,@(1) }
    return ,@()
}
"""
        for state in ("running", "unknown", "gone"):
            with self.subTest(state=state):
                result = run_ps(probe + gate + '\n"proceed"', CAR_STATE=state)
                self.assertEqual("proceed" in result.stdout, state == "gone", result.stderr)

    def test_the_watcher_search_never_reads_other_programs_arguments(self):
        search = INSTALL[INSTALL.index("function Get-OwnedWatcherProcess {"):
                         INSTALL.index("function Get-DashboardPage {")]
        probe = r"""
$ErrorActionPreference = 'Stop'
$RunDir = $ChosenRuntimes = $AppDir = $env:CODEX_HOME
function Test-PathInside { $false }
function Get-CimInstance {
    param($Class, $Filter, $Property)
    if (-not $Property -or $Property -contains 'CommandLine') { throw 'unrestricted process query' }
    [pscustomobject]@{ ProcessId=2; Name='python.exe'; ExecutablePath='D:\other\python.exe' }
}
"""
        result = run_ps(probe + search + '\n(Get-OwnedWatcherProcess).Count')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), "0")

    def test_incomplete_process_answer_blocks_removal(self):
        search = INSTALL[INSTALL.index("function Get-OwnedWatcherProcess {"):
                         INSTALL.index("function Get-DashboardPage {")]
        probe = r"""
$ErrorActionPreference = 'Stop'
function Get-CimInstance {
    [pscustomobject]@{ ProcessId=3; Name='CodexAutoResume.exe'; ExecutablePath=$null }
}
"""
        gate = "try { if ((Get-OwnedWatcherProcess -RequireAnswer).Count -eq 0) { 'proceed' } } catch { 'blocked' }"
        result = run_ps(probe + search + gate)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), "blocked")

    def test_every_process_search_is_content_free(self):
        for line in INSTALL.splitlines():
            if "Get-CimInstance Win32_Process " in line:
                self.assertIn("-Property ", line)
                self.assertNotIn("CommandLine", line)
        self.assertNotIn("$process.CommandLine", INSTALL)
        search = INSTALL[INSTALL.index("function Get-OwnedWatcherProcess {"):
                         INSTALL.index("function Get-DashboardPage {")]
        probe = r"""
$ErrorActionPreference = 'Stop'
$RunDir = $ChosenRuntimes = $AppDir = $env:CODEX_HOME
function Test-PathInside { $true }
function Get-CimInstance {
    param($Class, $Filter, $Property)
    if ($Property -contains 'CommandLine') { throw 'arguments requested' }
    [pscustomobject]@{ ProcessId=2; Name='python.exe'; ExecutablePath='D:\owned\python.exe' }
}
"""
        result = run_ps(probe + search + '\n(Get-OwnedWatcherProcess).Count')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), "1")

    def test_a_possible_legacy_watcher_is_checked_but_only_a_confirmed_one_is_restarted(self):
        start = INSTALL.index("    $candidates = Get-OwnedWatcherProcess")
        before = INSTALL[start:INSTALL.index("    $watcherWasRunning =", start)]
        stop = INSTALL[INSTALL.index("    $previousWatcherStillRunning = $false", start):
                       INSTALL.index("    # The Dashboard, as the watcher", start)]
        probe = r"""
$ErrorActionPreference = 'Stop'
$script:stopped = $script:WatcherStoppedForUpdate = $false
$upgrade = $true
function Get-OwnedWatcherProcess {
    if ($script:stopped) { return ,@() }
    return ,@([pscustomobject]@{Name='pythonw.exe'})
}
function Invoke-InstalledEngine {
    if ($args[0] -eq 'watcher-running') { return [int]$env:CAR_RESULT }
    if ($args[0] -ne 'stop') { throw 'unexpected' }
    $script:stopped = $true
    return 0
}
function Step {}
function Ok {}
"""
        for answer in (0, 1, 2):
            result = run_ps(probe + before + stop + '\n$stopped; $WatcherStoppedForUpdate', CAR_RESULT=str(answer))
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(result.stdout.splitlines(), ['True', str(answer == 0)])

    def test_another_marketplace_is_refused_before_setup(self):
        head = INSTALL[INSTALL.index("param("):INSTALL.index("$ErrorActionPreference = 'Stop'")]
        for name in ("another", "", "  ", "codex-auto-resume-windows"):
            with self.subTest(name=name):
                result = run_ps("$ErrorActionPreference='Stop'\n& {\n" + head +
                                "\n'accepted' } -MarketplaceName $env:CAR_NAME", CAR_NAME=name)
                self.assertEqual("accepted" in result.stdout, name == "codex-auto-resume-windows", result.stderr)

    def test_only_the_verified_local_registration_is_used(self):
        work = INSTALL[INSTALL.index("    $notRun =", INSTALL.index("Step 'Registering the Codex plugin'")):
                       INSTALL.index("    Progress 'plugin' 3 3")]
        probe = r"""
$ErrorActionPreference = 'Stop'
$MarketplaceName = 'codex-auto-resume-windows'
$PluginName = 'codex-auto-resume'
$AppDir = 'C:\fixture\app'
$codex = 'stand-in'
$editionChange = $false
function Warn {}
function Step {}
function Ok {}
function Progress {}
function Write-PluginNotUpdated {}
function Resolve-Canonical($path) { return $path }
function Get-MarketplaceRoot { return $env:CAR_ROOT }
function Invoke-Codex($exe, $words) {
    $line = $words -join ' '
    [Console]::WriteLine($line)
    if ($line -like 'plugin marketplace add *' -and $env:CAR_FAIL -eq '1') {
        return @{Code=1; Err='already added from a different source'; Out=''}
    }
    return @{Code=0; Err=''; Out=''}
}
"""
        for path, failed, expect in [(r"C:\fixture\app", "1", False), (r"C:\elsewhere", "0", False),
                                     ("", "0", False), (r"C:\fixture\app", "0", True)]:
            with self.subTest(path=path, failed=failed):
                result = run_ps(probe + work, CAR_ROOT=path, CAR_FAIL=failed)
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn("plugin marketplace add", result.stdout)
                self.assertEqual("plugin add " in result.stdout, expect, result.stdout)
                if not expect:
                    self.assertNotIn("plugin marketplace upgrade", result.stdout)

    def test_check_only_with_unreadable_local_metadata(self):
        start = SCRIPT.index("# Not $version:")
        region = SCRIPT[start:SCRIPT.index("$installHome = $env:", start)]
        readers = SCRIPT[SCRIPT.index("function Read-Json {"):SCRIPT.index("function Get-PinnedDigest {")]
        probe = r"""
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$ExitUnavailable = 12
$CheckOnly = $true
$PSScriptRoot = $PluginRoot = $env:CODEX_HOME
$folder = New-Item -ItemType Directory -Path (Join-Path $PluginRoot '.codex-plugin')
$plugin = Join-Path $folder.FullName 'plugin.json'
$releaseFile = Join-Path $PluginRoot 'release.json'
if ($env:CAR_BAD -ne 'missing-plugin') {
    $body = switch ($env:CAR_BAD) {
        'bad-plugin' { '{' }
        'no-version' { '{}' }
        default { '{"version":"1.0.0"}' }
    }
    [IO.File]::WriteAllText($plugin, $body)
}
if ($env:CAR_BAD -ne 'missing-release') {
    $body = if ($env:CAR_BAD -eq 'bad-release') { '{' } else { '{}' }
    [IO.File]::WriteAllText($releaseFile, $body)
}
"""
        for bad in ("missing-plugin", "bad-plugin", "no-version", "missing-release", "bad-release", "good"):
            with self.subTest(bad=bad):
                result = run_ps(probe + readers + region, CAR_BAD=bad)
                self.assertEqual(result.returncode, 0 if bad == "good" else 12, result.stderr)
                self.assertEqual("update: unavailable" in result.stdout, bad != "good")

    def test_bootstrap_retries_cleanup_and_warns_when_the_archive_is_still_held(self):
        start = SCRIPT.rindex("    Remove-Item -Recurse -Force -LiteralPath $work")
        # Simulate a sharing violation, then either a successful retry or a persistent holder.
        cleanup = SCRIPT[SCRIPT.rindex("    if ($dashboardFolder)", 0, start):SCRIPT.rindex("}")]
        probe = r"""
$ErrorActionPreference = 'Stop'
$work = $env:CODEX_HOME
$dashboardFolder = ''
$script:attempts = 0
function Remove-Item { $script:attempts++ }
function Start-Sleep {}
function Test-Path { $script:attempts -lt [int]$env:CAR_TRIES }
function Warn($m) { [Console]::WriteLine("warning $m") }
"""
        for unlock, count, warned in [(1, 1, False), (2, 2, False), (99, 3, True)]:
            with self.subTest(unlock=unlock):
                result = run_ps(probe + cleanup + '\n"tries=$script:attempts"', CAR_TRIES=str(unlock))
                self.assertEqual(result.returncode, 0, result.stderr)
                self.assertIn(f"tries={count}", result.stdout)
                self.assertEqual("warning" in result.stdout, warned)

    def test_redirects_across_resumes_and_compatibility_requests(self):
        cases = [
            {"name": "six", "uri": ARCHIVE, "answers": [redirect(ASSETS)] * 4 +
             [{"status": 200, "drop": 100000}, redirect(ASSETS), redirect(ASSETS),
              {"status": 206, "from": 100000, "range": "bytes 100000-299999/300000"}]},
            {"name": "compat", "uri": ARCHIVE, "max": 262144, "answers": [redirect(ARCHIVE), {"status": 200}]},
            {"name": "cannot", "uri": ARCHIVE, "max": 262144, "cannot": True, "answers": []},
        ]
        run = "if ($case.name -eq 'six') { " + CALL + " } else { " + BOUNDED + " }"
        probe = WANTED + STANDIN_PROBE.replace(CALL, run)
        # Neither the .NET request nor the fallback ever reaches the network.
        probe = probe.replace("$results = @()", "function Invoke-BoundedWebRequest { $global:OldPath++; "
                              "throw 'unbounded' }\n$results = @()")
        with tempfile.TemporaryDirectory(prefix="car-v0629-sta-standards-") as root:
            path = Path(root) / "cases.json"
            path.write_text(json.dumps(cases), encoding="utf-8")
            result = run_ps(probe, CAR_ROOT=root, CAR_CASES=str(path), CAR_BOOTSTRAP=str(BOOTSTRAP), CAR_SIZE=str(SIZE))
        self.assertEqual(result.returncode, 0, result.stderr)
        rows = json.loads(result.stdout.split("@@RESULTS@@")[-1])["cases"]
        self.assertEqual(len(rows), 3)
        for row, requests in zip(rows, (7, 1, 0)):
            with self.subTest(name=row["name"]):
                self.assertEqual(row["old"], 0)
                self.assertTrue(row["threw"])
                self.assertIsNone(row["file"])
                self.assertEqual(len(row["asked"] or []), requests)


class CodexSql(unittest.TestCase):
    def test_no_private_label_columns_even_in_dynamic_select_lists(self):
        sources = ROOT / "src/rust/crates/car-codex/src"
        for path in sources.rglob("*.rs"):
            code = re.sub(r"(?m)^\s*//.*$", "", path.read_text(encoding="utf-8"))
            self.assertNotRegex(code, r"(?i)\b(title|preview|first_user_message)\b", path.name)
            self.assertNotRegex(code, r"(?i)\bSELECT\s+(?:\w+\.)?\*\s+FROM\b", path.name)

    def test_message_bodies_are_only_selected_for_marker_matches(self):
        sources = ROOT / "src/rust/crates/car-codex/src"
        bodies = []
        for path in sources.rglob("*.rs"):
            code = path.read_text(encoding="utf-8")
            for query in re.findall(r'(?i)"(SELECT\b[^"]+)"', code):
                # Counts and marker booleans may also describe other rows.
                projection = re.split(r"(?i)\bFROM\b", query, maxsplit=1)[0].lower()
                projection = re.sub(r"instr\([^)]*\)", "", projection)
                for column in re.findall(r"\b(?:item_json|payload_json)\b", projection):
                    bodies.append(column)
                    self.assertRegex(query, rf"(?is)\bWHERE\b.*\binstr\((?:\w+\.)?{column},\?\)>0")
        self.assertCountEqual(bodies, ["item_json", "item_json", "payload_json"])


class WatcherStartup(unittest.TestCase):
    def test_the_icon_handshake_never_blocks_startup(self):
        events = (ROOT / "src/rust/crates/car-watcher/src/events.rs").read_text(encoding="utf-8")
        start = events[events.index("pub fn start_surfaces("):events.index("    fn wait(")]
        self.assertIn('self.push(event(', start)
        self.assertNotIn("self.wait(", start)

    def test_automatic_baselines_do_not_wait_on_the_acknowledgement_lock(self):
        seen = (ROOT / "src/rust/crates/car-control/src/seen.rs").read_text(encoding="utf-8")
        write = seen[seen.index("    fn record_seen("):seen.index("        drop(lock)")]
        self.assertIn("let timeout = if baseline { 0.0 } else { 2.0 };", write)
        self.assertIn("self.host.lock(&path.to_string_lossy(), timeout)", write)

    def test_both_upgrade_waits_count_the_stop_request(self):
        for script, stop in ((INSTALL, "Invoke-InstalledEngine @('stop')"),
                             (SCRIPT, "@(& $core 'stop' 2>$null)")):
            at = script.index(stop, script.index("function Stop-WatcherBeforeOlder") if script == SCRIPT else
                              script.index("Step 'Stopping the running watcher"))
            self.assertIn("[Diagnostics.Stopwatch]::StartNew()", script[at - 150:at])
            self.assertIn("$clock.ElapsedMilliseconds", script[at:at + 550])


class WrittenPromises(unittest.TestCase):
    def test_rust_home_paths_are_examples(self):
        from test_repo_hygiene import HOME_PATH, PLACEHOLDER_HOME, POSIX_HOME

        crates = ROOT / "src/rust/crates"
        files = list(crates.rglob("*.rs"))
        self.assertGreater(len(files), 100)
        for path in files:
            # Match both literal Windows paths and backslashes escaped for a string.
            code = path.read_text(encoding="utf-8").replace("\\\\", "\\")
            if path == crates / "car-control/tests/ownreport_bytes.rs":
                # Only the fixed privacy canary used by the report byte comparison.
                code = code.replace(r'const PRIVATE: &str = "C:\Users\Avery\private";', "", 1)
            for name in HOME_PATH.findall(code):
                if name == "RUNNER~1" and path.name in {"setup.rs", "ci83_project_root.rs", "setup_link_programs.rs"}:
                    continue  # CI short-name fixtures
                if name == "X" and path.name == "winpath.rs":
                    continue  # path parser example
                self.assertTrue(PLACEHOLDER_HOME.fullmatch(name), path.name)
            for name in POSIX_HOME.findall(code):
                self.assertTrue(PLACEHOLDER_HOME.fullmatch(name), path.name)

    def test_compatibility_only_requests_column_names(self):
        probes = (ROOT / "src/rust/crates/car-codex/src/compat/probes.rs").read_text(encoding="utf-8")
        lookup = probes[probes.index("fn columns("):probes.index("pub fn source_checks(")]
        self.assertIn("SELECT name FROM pragma_table_info(?)", lookup)
        self.assertNotIn("sql::columns(", lookup)

    def test_bootstrap_limits_the_host_query_to_executable_paths(self):
        found = [line for line in SCRIPT.splitlines() if "Get-CimInstance Win32_Process " in line
                 and "Name='CodexAutoResume.exe'" in line]
        self.assertEqual(len(found), 1)
        self.assertIn("-Property ExecutablePath ", found[0])

    def test_the_two_public_issue_warnings(self):
        for suffix, korean in document_languages():
            phrases = (("자격 증명이나 토큰", "비공개 대화 전문", "가리지 않은 로그") if korean else
                       ("credentials or tokens", "whole private conversations", "unredacted logs"))
            words = " ".join((ROOT / "docs" / ("SUPPORT" + suffix)).read_text(encoding="utf-8").split())
            for phrase in phrases:
                self.assertIn(phrase, words)
            readme = (ROOT / ("README" + suffix)).read_text(encoding="utf-8")
            self.assertIn(f"(docs/SUPPORT{suffix})", readme)

    def test_a_failed_download_ends_the_skills_instructions(self):
        words = " ".join((ROOT / "skills/codex-auto-resume/SKILL.md").read_text(encoding="utf-8").split())
        for phrase in ("could not download, say so and stop", "Do not look for another source",
                       "do not offer a different URL", "do not try to assemble an installation by hand"):
            self.assertIn(phrase, words)
