"""Check the shipped watcher's file gates without invoking either installer or touching a real home."""

from pathlib import Path
import os
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]
INSTALLER = ROOT / "src" / "setup" / "rust" / "install.ps1"
BOOTSTRAP = ROOT / "scripts" / "bootstrap.ps1"


class WatcherPayloadTests(unittest.TestCase):
    def test_a_missing_host_cannot_be_reported_as_a_successful_install(self):
        script = INSTALLER.read_text(encoding="utf-8-sig")
        gates = [
            "Get-MissingWatcherFile -App (Join-Path $Payload 'app')",
            "& $PayloadCore 'claim-home'",
            "[IO.File]::Copy($payloadItem.From",
            "Get-MissingWatcherFile -App $AppDir",
            "-Entries $plan -Copied",
            "$code = Invoke-Setup $setupArgs",
            "Get-MissingWatcherFile -App $AppDir",
            "$watcherUnconfirmed = $code -eq $SETUP_UNCONFIRMED",
            "Invoke-Setup @('doctor')",
            "Get-MissingWatcherFile -App $AppDir",
            "if ($script:Failed)",
        ]
        start = 0
        for gate in gates:
            start = script.index(gate, start) + len(gate)

    @unittest.skipUnless(os.name == "nt", "Windows PowerShell")
    def test_only_an_incomplete_same_version_rust_install_blocks_registration_only_repair(self):
        # Parse the complete scripts in Windows PowerShell 5.1, then run ONLY the two read-only functions.
        checks = r"""
param($Installer, $Bootstrap, $Root)
Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'
foreach ($source in @($Installer, $Bootstrap)) {
    $errors = $null
    $tree = [Management.Automation.Language.Parser]::ParseFile($source, [ref]$null, [ref]$errors)
    if ($errors) { throw $errors[0] }
    $functions = $tree.FindAll({
        param($node)
        $node -is [Management.Automation.Language.FunctionDefinitionAst] -and
            $node.Name -in @('Get-MissingWatcherFile', 'Get-IncompleteWatcherFile')
    }, $false)
    if ($functions.Count -ne 1) { throw 'Expected one file check per script' }
    . ([scriptblock]::Create($functions[0].Extent.Text))
}
$app = Join-Path $Root 'app'
$bin = Join-Path $app 'bin'
[void][IO.Directory]::CreateDirectory($bin)
if (Get-IncompleteWatcherFile $Root 0) { throw 'Legacy Python install' }
[IO.File]::WriteAllText((Join-Path $bin 'codex-auto-resume.exe'), 'cli')
foreach ($standing in @(-1, 1, $null)) {
    if (Get-IncompleteWatcherFile $Root $standing) { throw 'Version gate bypassed' }
}
foreach ($file in @('CodexAutoResume.exe', 'car_core.dll')) {
    $target = Join-Path $bin $file
    foreach ($state in @('absent', 'empty')) {
        if ($state -eq 'empty') { [IO.File]::WriteAllText($target, '') }
        if ((Get-MissingWatcherFile $app) -ne ('bin\' + $file)) { throw "$file $state accepted" }
        if ((Get-IncompleteWatcherFile $Root 0) -ne $file) { throw "$file $state registration-only repair" }
    }
    [IO.File]::WriteAllText($target, 'stub')
}
if ((Get-MissingWatcherFile $app) -or (Get-IncompleteWatcherFile $Root 0)) { throw 'Complete install' }
"""
        with tempfile.TemporaryDirectory(prefix="car-watcher-payload-") as folder:
            path = Path(folder) / "checks.ps1"
            path.write_text(checks, encoding="utf-8-sig")
            result = subprocess.run(
                ["powershell.exe", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
                 "-File", str(path), str(INSTALLER), str(BOOTSTRAP), str(Path(folder) / "test [home]")],
                creationflags=subprocess.CREATE_NO_WINDOW, capture_output=True, timeout=60,
            )
            self.assertEqual(result.returncode, 0, result.stderr.decode(errors="replace"))
