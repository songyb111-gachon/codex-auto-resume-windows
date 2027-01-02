"""The installer's decisions after an interruption and the purge's additional names."""
import json
import os
from pathlib import Path
import subprocess

from rustdiff import core, diffs, intended, reference
from rustdiff.diffs_leaves_config import ENV

ROOT = Path(__file__).resolve().parents[2]
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
RECORD = []


class InstallRetryDiff(diffs.Base):
    def test_purge(self):
        home = self.profile("home")
        folder = home / "config"
        folder.mkdir()
        (folder / ".owned-by-codex-auto-resume").touch()
        names = ["compat-advanced.download.json", "compat-advanced.json", "reopen-after-update-42.txt",
                 "sign-in-left.txt", "state.v5-backup-20261222T101500Z.sqlite", "strings-cache.42.tmp",
                 "strings-cache.json", "update-unsaved-42.txt", "state.v6-backup-20261222T101500Z.sqlite"]
        for name in names:
            (folder / name).touch()
        ref = reference.run("""
import json, sys
from codex_auto_resume import config
print(json.dumps([p.name for p in config.Paths(sys.argv[1]).owned_state_files()]))
""", str(home), profile=self.profile("ref"))
        self.assertEqual(ref.returncode, 0, ref.stderr)
        with core.Harness(reference.scratch_environment(self.profile("rust"))) as harness:
            _, line = harness.call("leaves.batch", cases=[["paths.report", str(home), str(self.scratch),
                                   dict(ENV, USERPROFILE=str(self.scratch)), str(self.scratch), False, []]])
        files = json.loads(line)["reply"]["value"][0]["ok"]["state_files"]
        old, new = set(json.loads(ref.stdout)), {Path(p).name for p in files}
        for name in names:
            intended.held(self, name, name in old, name in new)

    def test_installer(self):
        tag = subprocess.check_output(["git", "show", reference.TAG + ":build/install/install.ps1"],
                                      cwd=ROOT, creationflags=NO_WINDOW).decode().replace("\r\n", "\n")
        # The setup program is compared with this script, in car-deploy and in tests/test_native_install.py.
        script = (ROOT / "tests/data/last_script_installer.ps1").read_text(encoding="utf-8")
        for code, origin, target, running in [
            ("first setup interrupted", "first", "standard", "stopped"),
            ("watcher stopped by update", "standard", "standard", "running"),
            ("edition switch interrupted", "standard", "advanced", "running"),
        ]:
            root = self.profile(origin + "-" + target)
            app = root / "app"
            (app / "src").mkdir(parents=True)
            if target == "advanced":
                package = app / "src/codex_auto_resume_advanced"
                package.mkdir()
                (package / "__init__.py").touch()
            marker = ".codex-auto-resume-installing"
            (app / marker).touch()
            (root / marker).write_text(f"{origin} {running} on 0.6.26", encoding="ascii")
            before = self.arguments(tag, root, target)
            after = self.arguments(script, root, target)
            intended.held(self, code, before["setup"], after["setup"])
            if origin == "first":
                for case in ("failed first copy", "missing installed runtime", "held program file", "bracket"):
                    intended.held(self, case, before[case], after[case])

    def arguments(self, source, root, target):
        # Lift the installer's own decision and setup argument blocks. No command is launched by them.
        def region(start, end):
            pos = source.index(start)
            return source[pos:source.index(end, pos)]

        decision = region("$upgrade = Test-Path -LiteralPath $AppDir", "    # A repair is")
        watcher = next(line for line in source.splitlines() if line.strip().startswith("$watcherWasRunning = "))
        setup = region("$setupArgs = @('setup')", "    # 2 means everything was done")
        script = root / "source.ps1"
        script.write_text(source, encoding="utf-8-sig")
        removal = region("    $blockers = Get-UninstallBlocker", "    $codex = Get-CodexCli")
        failed = region("        Warn ('Could not replace the installation:", "        foreach ($undo in $moved)")
        early = region("    $codex = Get-CodexCli\n    if ($codex)", "    Step 'Removing program files'")
        early = early[early.index("    if ($script:Failed)"):]
        body = r"""
$ErrorActionPreference = 'Stop'
$OwnedHome = $InstallHome = $env:RETRY_HOME
$AppDir = Join-Path $OwnedHome 'app'
$edition = $env:RETRY_EDITION
$errors = $null
$tree = [System.Management.Automation.Language.Parser]::ParseFile((Join-Path $OwnedHome 'source.ps1'), [ref]$null, [ref]$errors)
foreach ($node in $tree.FindAll({param($n) $n -is [System.Management.Automation.Language.FunctionDefinitionAst]}, $true)) {
    Invoke-Expression $node.Extent.Text
}
function Get-OwnedWatcherProcess { return ,@() }
$runningNow = $false
""" + decision + watcher + "\n" + setup + r"""
$answer = @{setup = ($setupArgs -join ' ')}
function Step {}
function Warn {}
function Get-UninstallBlocker { return ,@() }
function Save-SignInLeft {}
function Invoke-Setup { $script:called = $true; return 0 }
function Remove-OwnedItem { param($Path) $script:asked += $Path; return $true }
$script:asked = @()
$script:called = $false
$script:Failed = $false
$RemovalNote = '.codex-auto-resume-removing'
$OwnerMarker = '.owned-by-codex-auto-resume'
$verifier = Join-Path $OwnedHome 'source.ps1'
$Core = $Python = Join-Path $OwnedHome 'missing'
$pairs = @(@{dst=$AppDir})
$plan = @()
""" + removal + early + "\n$upgrade = $false\n" + failed + r"""
$answer['failed first copy'] = $script:asked -contains $AppDir
$answer['missing installed runtime'] = $script:called
$answer['held program file'] = $script:asked -contains (Join-Path $OwnedHome 'CodexAutoResumeSettings.exe')
Set-StrictMode -Version 2.0
$folder = Join-Path $OwnedHome 'inst[1]'
$null = [IO.Directory]::CreateDirectory($folder)
try { $answer['bracket'] = (Resolve-Canonical (Join-Path $folder 'absent')) -eq (Join-Path $folder 'absent') }
catch { $answer['bracket'] = $false }
[Console]::WriteLine(($answer | ConvertTo-Json -Compress))
"""
        (root / "CodexAutoResumeSettings.exe").touch()
        program = root / "decision.ps1"
        program.write_text(body, encoding="utf-8-sig")
        run = subprocess.run(["powershell.exe", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
                              "-File", str(program)], env=dict(os.environ, RETRY_HOME=str(root), RETRY_EDITION=target),
                             cwd=root, capture_output=True, timeout=120, creationflags=NO_WINDOW)
        self.assertEqual(run.returncode, 0, run.stderr)
        return json.loads(run.stdout)
