"""Check the shipped watcher's file gates without invoking an installer or touching a real home.

That an installation which loses one of the files on the way is never a success is run in car-deploy
(`disappearance_overrides_success`: after the copy, after setup and after the health check).
"""

from pathlib import Path
import os
import re
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]
DEPLOY = ROOT / "src" / "rust" / "crates" / "car-deploy" / "src"
BOOTSTRAP = ROOT / "scripts" / "bootstrap.ps1"


class WatcherPayloadTests(unittest.TestCase):
    def test_a_missing_host_cannot_be_reported_as_a_successful_install(self):
        files = re.search(r'const WATCHER: \[&str; 2\] = \[r"app\\([^"]+)", r"app\\([^"]+)"\];',
                          (DEPLOY / "home.rs").read_text(encoding="utf-8")).groups()
        self.assertEqual(files, (r"bin\CodexAutoResume.exe", r"bin\car_core.dll"))
        for name, gates in (
            ("inspect", ["home::missing_watcher(payload)?", "io.worker.claim(home)"]),
            ("replace", ["to.copy_member(", "home::missing_watcher(self.home)?"]),
            ("setup", ["worker.wait_setup(child, out)?", "home::missing_watcher(self.home)?", "SetupResult::try_from(",
                       "Role::Doctor,", "home::missing_watcher(self.home)?", "failed(io.out, F::Problems)"]),
        ):
            text = (DEPLOY / "forward" / (name + ".rs")).read_text(encoding="utf-8")
            start = 0
            for gate in gates:
                with self.subTest(file=name, gate=gate):
                    start = text.index(gate, start) + len(gate)

    @unittest.skipUnless(os.name == "nt", "Windows PowerShell")
    def test_only_an_incomplete_same_version_rust_install_blocks_registration_only_repair(self):
        # Parse the complete script in Windows PowerShell 5.1, then run ONLY the read-only function.
        checks = r"""
param($Bootstrap, $Root)
Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'
foreach ($source in @($Bootstrap)) {
    $errors = $null
    $tree = [Management.Automation.Language.Parser]::ParseFile($source, [ref]$null, [ref]$errors)
    if ($errors) { throw $errors[0] }
    $functions = $tree.FindAll({
        param($node)
        $node -is [Management.Automation.Language.FunctionDefinitionAst] -and
            $node.Name -eq 'Get-IncompleteWatcherFile'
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
        if ((Get-IncompleteWatcherFile $Root 0) -ne $file) { throw "$file $state registration-only repair" }
    }
    [IO.File]::WriteAllText($target, 'stub')
}
if (Get-IncompleteWatcherFile $Root 0) { throw 'Complete install' }
"""
        with tempfile.TemporaryDirectory(prefix="car-watcher-payload-") as folder:
            path = Path(folder) / "checks.ps1"
            path.write_text(checks, encoding="utf-8-sig")
            result = subprocess.run(
                ["powershell.exe", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
                 "-File", str(path), str(BOOTSTRAP), str(Path(folder) / "test [home]")],
                creationflags=subprocess.CREATE_NO_WINDOW, capture_output=True, timeout=60,
            )
            self.assertEqual(result.returncode, 0, result.stderr.decode(errors="replace"))
