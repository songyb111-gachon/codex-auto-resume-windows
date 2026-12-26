r"""The installer says so when a security program took one of our programs away, or Windows would not start it (issue #80,
v0.6.28).

Avast removed payload\app\bin\codex-auto-resume.exe between the installer's look at it and its start: PowerShell printed its
raw error, $LASTEXITCODE kept the 0 of the call before and the run ended with a reason that was not the reason. Held here:

* WordsTests - Get-StartRefusal, lifted out of src/setup/rust/install.ps1: the sentence for each way a program does not
  start, sure only where Windows names a virus, and nothing for any other error.
* InstallerTests - the whole installer on a scratch PC (tests/test_rust_install.py's stages, stand-ins and double): the
  program vanishes between the look and the start (a line added to the staged script removes it there), or its start is
  refused (execution denied by its ACL), at each place it is started. What is said, that no raw error is, what is left.
* WindowTests - the setup window's Finish page, built and never shown: the callout with the file's name.
* BootstrapTests - scripts/bootstrap.ps1's own start of the archive's setup program.

Nothing real is touched, and nothing here looks like malware: a stand-in program is removed or denied, never detected.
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

import test_installer_window as window_tests  # noqa: E402
import test_rust_install as proofs  # noqa: E402
import test_setup_handover as handover_tests  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
INSTALL_PS1 = (ROOT / "src" / "setup" / "rust" / "install.ps1").read_text(encoding="utf-8").replace("\r\n", "\n")
POWERSHELL, NO_WINDOW = window_tests.POWERSHELL, window_tests.NO_WINDOW
MAY = "[x]  A security program on this PC may have stopped or removed codex-auto-resume.exe: "
GONE = MAY + "the file was there and is gone."
DENIED = MAY + "Windows did not allow it to start (access denied)."
MORE = "docs/VERIFY.md#code-signing"
RAW = ("CommandNotFoundException", "ApplicationFailedException", "NativeCommandFailed", "FullyQualifiedErrorId")

WORDS = r"""
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2.0
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
""" + "%s" + r"""
function Say($exception) {
    try { throw $exception } catch { $said = Get-StartRefusal -Caught $_ -Program 'C:\scratch\app\bin\codex-auto-resume.exe' }
    return $said
}
$out = [ordered]@{}
foreach ($code in 225, 226, 1260, 4551, 5, 2, 193) {
    $inner = New-Object System.ComponentModel.Win32Exception $code
    $out["$code"] = Say (New-Object System.Management.Automation.ApplicationFailedException 'Program failed to run', $inner)
}
$out['unknown'] = Say (New-Object System.Management.Automation.ApplicationFailedException 'Program failed to run')
$out['gone'] = Say (New-Object System.Management.Automation.CommandNotFoundException 'not found')
$out['other'] = Say (New-Object System.InvalidOperationException 'something else')
$out['win32 alone'] = Say (New-Object System.ComponentModel.Win32Exception 5)
$out | ConvertTo-Json -Compress
"""


@unittest.skipUnless(POWERSHELL.is_file(), "needs Windows PowerShell")
class WordsTests(unittest.TestCase):
    def test_each_way_a_program_does_not_start_has_its_own_honest_words(self):
        done = subprocess.run([str(POWERSHELL), "-NoProfile", "-NonInteractive", "-Command",
                               WORDS % proofs.function_text(INSTALL_PS1, "Get-StartRefusal")],
                              capture_output=True, text=True, encoding="utf-8", timeout=120, creationflags=NO_WINDOW)
        self.assertEqual(done.returncode, 0, done.stderr)
        said = json.loads(done.stdout)
        for code in ("225", "226"):
            self.assertEqual(said[code], "A security program on this PC stopped or removed codex-auto-resume.exe "
                                         "(Windows error %s)." % code)
        for code in ("1260", "4551"):
            self.assertEqual(said[code], "A security program on this PC, or a policy set on it, stopped or removed "
                                         "codex-auto-resume.exe (Windows error %s)." % code)
        may = MAY[len("[x]  "):]
        self.assertEqual(said["5"], may + "Windows did not allow it to start (access denied).")
        self.assertEqual(said["193"], may + "Windows could not start it (error 193).")
        self.assertEqual(said["unknown"], may + "Windows could not start it.")
        self.assertEqual((said["gone"], said["2"]), (may + "the file was there and is gone.",) * 2)
        self.assertIsNone(said["other"], "any other error is the caller's to throw on")
        self.assertIsNone(said["win32 alone"])

    def test_no_word_asks_for_an_exclusion_or_for_protection_to_be_turned_off(self):
        for name in ("Get-StartRefusal", "Write-StartRefusal", "Get-NoAnswer"):
            text = proofs.function_text(INSTALL_PS1, name)
            spoken = "\n".join(line for line in text.splitlines() if "'" in line).lower()
            for word in ("exclusion", "exception list", "turn off", "disable", "allow list"):
                self.assertNotIn(word, spoken)


class LaneTests(unittest.TestCase):
    def test_the_job_that_builds_every_program_runs_these_proofs(self):
        # The split parts have no probe program, so InstallerTests skip there, as test_rust_install's do.
        workflow = (ROOT / ".github" / "workflows" / "rust.yml").read_text(encoding="utf-8")
        self.assertIn("run: python -m unittest test_rust_release test_rust_install test_installer_blocked_program", workflow)


# Where each line is added to the staged script: text both the script before issue #80's change and this one have.
BEFORE_CLAIM = "# 'Continue' for this call, as for verify-home above: the exit code decides, never a stderr line (M1).\n"
AFTER_COPY = "    foreach ($stale in (Get-ChildItem -LiteralPath $OwnedHome -File -Filter '*.old-*' -ErrorAction SilentlyContinue)) {\n"
BEFORE_SETUP = "    Step 'Setting up the watcher'\n"
BEFORE_DOCTOR = "    Step 'Checking the installation'\n"
# The call before left a 0, as Codex's answer did on the reporter's PC.
TAKE = "$global:LASTEXITCODE = 0; Remove-Item -LiteralPath %s -Force\n"


@unittest.skipIf(proofs.SKIP, proofs.SKIP or "")
class InstallerTests(proofs.InstallerProofs):
    def stage(self, anchor: str | None = None, line: str = "") -> Path:
        stage = proofs.rust_stage(self.scratch.folder, "standard", self.scratch.lock)
        if anchor:
            script = stage / "install" / "install.ps1"
            text = script.read_bytes().decode("utf-8").replace("\r\n", "\n")
            self.assertEqual(text.count(anchor), 1, anchor)
            script.write_bytes(text.replace(anchor, line + anchor).replace("\n", "\r\n").encode("utf-8"))
        return stage

    def deny(self, program: Path) -> None:
        done = subprocess.run(["icacls", str(program), "/deny", "*S-1-1-0:(X)"], capture_output=True, creationflags=NO_WINDOW)
        self.assertEqual(done.returncode, 0, done.stderr)

    def assert_said(self, done, *lines: str) -> None:
        self.assertEqual(done.returncode, 1, self.said(done))
        for line in lines + (MORE,):
            self.assertIn(line, done.stdout, self.said(done))
        for raw in RAW:
            self.assertNotIn(raw, done.stdout + done.stderr)
        self.assertEqual(done.stdout.count("[x]  A security program on this PC"), 1, "said once")
        self.assertNotIn("could not be resolved", done.stdout)
        self.assertNotIn("no installation of ours has claimed", done.stdout)
        self.assertNotIn("Installed and running.", done.stdout)

    def test_the_program_vanishes_before_claim_home(self):
        done = self.scratch.install(self.stage(BEFORE_CLAIM, TAKE % "$PayloadCore"), "-Silent")
        self.assert_said(done, GONE, "Nothing was installed or changed.")
        self.assertFalse((self.scratch.home / "app").exists())

    def test_its_start_is_refused_over_an_installed_version_which_goes_on(self):
        self.v0626_installed("standard")
        kept = self.scratch.snapshot()
        stage = self.stage()
        self.deny(stage / "payload" / "app" / "bin" / "codex-auto-resume.exe")
        done = self.scratch.install(stage, "-Silent")
        self.assert_said(done, DENIED, "Nothing was changed: the version installed here is as it was and goes on.")
        self.assertEqual(self.scratch.running_as(), "python")
        self.assertEqual(self.scratch.snapshot(), kept)

    def test_it_is_gone_before_the_first_look(self):
        stage = self.stage()
        (stage / "payload" / "app" / "bin" / "codex-auto-resume.exe").unlink()
        done = self.scratch.install(stage, "-Silent")
        self.assert_said(done, "Payload is incomplete: app\\bin\\codex-auto-resume.exe", MAY, "Nothing was installed or changed.")

    def test_a_program_that_ends_without_its_answer_is_not_a_foreign_directory(self):
        stage = self.stage()
        # A Windows program that ends at once and says nothing.
        shutil.copyfile(Path(os.environ["SystemRoot"]) / "System32" / "where.exe",
                        stage / "payload" / "app" / "bin" / "codex-auto-resume.exe")
        done = self.scratch.install(stage, "-Silent")
        self.assert_said(done, MAY + "it ended without an answer (exit code ", "Nothing was installed or changed.")

    def migration(self, anchor: str) -> None:
        self.v0626_installed("standard")
        kept = self.scratch.snapshot()
        done = self.scratch.install(self.stage(anchor, TAKE % "$Core"), "-Silent")
        self.assert_said(done, MAY, "[ok] The Python version that was installed here was put back as it was",
                         "[ok] Its watcher was started again",
                         "Nothing was changed: the version that was installed is installed again.")
        self.assertTrue((self.scratch.home / "app" / "src" / "codex_auto_resume" / "__init__.py").is_file())
        self.assertFalse((self.scratch.home / "app" / "bin").exists())
        self.assertEqual(self.scratch.running_as(), "python")
        self.assertEqual(self.scratch.snapshot(), kept)

    def test_it_is_taken_after_the_copy_and_the_migration_puts_the_version_back(self):
        self.migration(AFTER_COPY)

    def test_it_is_taken_before_setup_and_the_migration_puts_the_version_back(self):
        self.migration(BEFORE_SETUP)

    def test_it_is_taken_before_setup_of_a_first_installation(self):
        done = self.scratch.install(self.stage(BEFORE_SETUP, TAKE % "$Core"), "-Silent")
        self.assert_said(done, GONE, "Setup did not complete.",
                         "The files of this version were already in place by then, and it was not set up.")

    def test_it_is_taken_after_the_copy_of_an_update_whose_old_version_is_gone(self):
        self.assertEqual(self.scratch.install(self.stage(), "-Silent").returncode, 0)
        done = self.scratch.install(self.stage(AFTER_COPY, TAKE % "$Core"), "-Silent")
        self.assert_said(done, MAY + "it was copied into place and is gone.",
                         "The installed version had already been replaced, so nothing is being recovered now.")

    def test_it_is_taken_before_the_health_check(self):
        done = self.scratch.install(self.stage(BEFORE_DOCTOR, TAKE % "$Core"), "-Silent")
        self.assert_said(done, GONE, "its program does not start any more", "Finished with problems. See the messages above.")

    def test_an_uninstall_whose_program_is_refused_removes_nothing(self):
        stage = self.stage()
        self.assertEqual(self.scratch.install(stage, "-Silent").returncode, 0)
        kept = self.scratch.snapshot()
        self.deny(stage / "payload" / "app" / "bin" / "codex-auto-resume.exe")
        done = self.scratch.install(stage, "-Uninstall", "-Silent")
        self.assert_said(done, DENIED, "Nothing was removed: the installed version is as it was and goes on.")
        self.assertNotIn("is not a Codex Auto Resume installation", done.stdout)
        self.assertTrue((self.scratch.home / "app" / "bin" / "codex-auto-resume.exe").is_file())
        self.assertEqual((self.scratch.running_as(), self.scratch.snapshot()), ("rust", kept))

    def test_an_uninstall_whose_installed_program_is_refused_removes_nothing(self):
        stage = self.stage()
        self.assertEqual(self.scratch.install(stage, "-Silent").returncode, 0)
        core = self.scratch.home / "app" / "bin" / "codex-auto-resume.exe"
        self.deny(core)
        done = self.scratch.install(stage, "-Uninstall", "-Silent")
        self.assert_said(done, DENIED, "nothing was removed: the installed version is as it was.")
        self.assertTrue(core.is_file())


# The proofs this class borrows its scratch PC from are test_rust_install's own to run, not repeated here.
for _name in [name for name in dir(proofs.InstallerProofs) if name.startswith("test_")]:
    setattr(InstallerTests, _name, None)


FINISH = r"""
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
$assembly = [Reflection.Assembly]::LoadFile($env:CAR_EXE)
$any = [Reflection.BindingFlags]'Static,Instance,NonPublic,Public'
function T($name) { $assembly.GetType('CodexAutoResume.' + $name, $true) }
$english = (T 'InstallerWords').GetConstructors($any)[0].Invoke([object[]]@($null, 'en'))
function Callouts($code, $lines) {
    $flow = (T 'InstallerFlow').GetConstructors($any)[0].Invoke([object[]]@('update', 'C:\Users\ExampleUser\.codex-auto-resume', 'standard', 'standard', '9.9.9'))
    $window = (T 'InstallerWindow').GetConstructors($any)[0].Invoke([object[]]@($flow, $english, $null, $null, $null, [System.Drawing.SystemFonts]::MessageBoxFont))
    $null = $window.GetType().GetMethod('Finished', $any).Invoke($window, [object[]]@([int]$code, [string]$lines))
    ,@($window.GetType().GetMethod('ShownRows', $any).Invoke($window, [object[]]@()) | Where-Object { $_.GetType().Name -eq 'SoftCallout' } |
       ForEach-Object { [string]$_.GetType().GetField('notice', $any).GetValue($_) })
}
$out = @{}
foreach ($case in (ConvertFrom-Json $env:CAR_CASES)) { $out[$case.name] = Callouts $case.code $case.line }
$out | ConvertTo-Json -Depth 4 -Compress
"""


@unittest.skipUnless(window_tests.CSC.is_file() and POWERSHELL.is_file(), "needs the in-box compiler and PowerShell")
class WindowTests(unittest.TestCase):
    def test_the_finish_page_names_the_file_of_every_form_of_the_sentence(self):
        work = Path(tempfile.mkdtemp(prefix="car-blocked-window-"))
        self.addCleanup(shutil.rmtree, work, True)
        program = "codex-auto-resume.exe"
        cases = [{"name": name, "code": code, "line": line} for name, code, line in (
            ("gone", 1, "  " + GONE),
            ("sure", 1, "  [x]  A security program on this PC stopped or removed %s (Windows error 225)." % program),
            ("policy", 1, "  [x]  A security program on this PC, or a policy set on it, stopped or removed %s (Windows error 1260)." % program),
            ("setup", 1, "  " + GONE.replace(program, "codex-auto-resume-setup.exe")),
            ("another failure", 1, "  [x]  The installation root could not be resolved; nothing was installed."),
            ("ended well", 0, "  " + GONE))]
        done = window_tests._powershell(FINISH, work, 300, CAR_EXE=str(window_tests._build(work)), CAR_CASES=json.dumps(cases))
        self.assertEqual(done.returncode, 0, done.stderr[-3000:])
        said = json.loads(done.stdout)
        words = ("A security program on this PC may have stopped or removed %s. The log below says whether anything was "
                 "changed, and where to read more.")
        for name in ("gone", "sure", "policy"):
            self.assertEqual(said[name], [words % program], name)
        self.assertEqual(said["setup"], [words % "codex-auto-resume-setup.exe"])
        self.assertEqual((said["another failure"], said["ended well"]), ([], []))


@unittest.skipUnless(os.name == "nt" and POWERSHELL.is_file(), "needs Windows PowerShell")
class BootstrapTests(unittest.TestCase):
    def test_a_setup_program_that_does_not_start_is_said_in_the_installers_words(self):
        bootstrap = handover_tests.BOOTSTRAP.read_text(encoding="utf-8").replace("\r\n", "\n")
        start = bootstrap.index("        # Gone already, though the archive just verified carries it")
        end = bootstrap.index("        $started = $true\n        $null = $setupRun.Handle\n", start)
        with tempfile.TemporaryDirectory(prefix="car-blocked-bootstrap-") as folder:
            program = Path(folder) / "payload" / "setup.exe"
            body = "\n".join([
                "$ErrorActionPreference = 'Stop'", "Set-StrictMode -Version 2.0",
                "[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false",
                "function Step { param([string]$m) Write-Host ('  ' + $m) }",
                "function Fail { param([string]$m) Write-Host ('  [x]  ' + $m) }",
                proofs.function_text(bootstrap, "Get-StartRefusal"), proofs.function_text(bootstrap, "Write-StartRefusal"),
                "function Resolve-SetupProgram { param($Unpacked, $Setup) return (Join-Path $Unpacked 'payload\\setup.exe') }",
                "$unpacked = $env:CAR_FOLDER; $handover = @{ Setup = 'payload/setup.exe' }; $target = '9.9.9'; $installHome = $unpacked",
                "$targetEdition = 'standard'; $Pick = $false; $Update = $true; $Version = ''; $NoStartup = $false",
                "$DeleteSavedAccounts = $false; $plan = @{ Verdict = 'same' }",
                "$Force = $false; $foundVersion = '9.9.9'; $foundEdition = 'standard'", bootstrap[start:end], "exit 7"])

            def run():
                return subprocess.run([str(POWERSHELL), "-NoProfile", "-NonInteractive", "-Command", body], cwd=folder,
                                      env=dict(os.environ, CAR_FOLDER=folder), capture_output=True, text=True,
                                      encoding="utf-8", timeout=120, creationflags=NO_WINDOW)

            program.parent.mkdir()
            results = {"the file was there and is gone.": run()}
            (Path(folder) / ".codex-auto-resume-expected.json").unlink()  # each real run has an extraction of its own
            shutil.copyfile(Path(os.environ["SystemRoot"]) / "System32" / "where.exe", program)
            subprocess.run(["icacls", str(program), "/deny", "*S-1-1-0:(X)"], capture_output=True, check=True, creationflags=NO_WINDOW)
            results["Windows could not start it. "] = run()
        for reason, done in results.items():
            with self.subTest(reason):
                self.assertEqual(done.returncode, 1, done.stdout + done.stderr)
                self.assertIn("[x]  A security program on this PC may have stopped or removed setup.exe: " + reason, done.stdout)
                self.assertIn("Nothing was installed or changed", done.stdout)
                self.assertIn(MORE, done.stdout)
                self.assertNotIn("Exception", done.stderr)

    def test_a_repair_whose_python_is_gone_is_said_the_same_way(self):
        bootstrap = handover_tests.BOOTSTRAP.read_text(encoding="utf-8").replace("\r\n", "\n")
        start = bootstrap.index("        $env:CODEX_AUTO_RESUME_SETUP_WILL_LOOK_AGAIN = '1'\n")
        end = bootstrap.index("        if ($null -eq $code) { $code = 0 }\n", start)
        with tempfile.TemporaryDirectory(prefix="car-blocked-repair-") as folder:
            body = "\n".join([
                "$ErrorActionPreference = 'Stop'", "Set-StrictMode -Version 2.0",
                "function Step { param([string]$m) Write-Host ('  ' + $m) }",
                "function Fail { param([string]$m) Write-Host ('  [x]  ' + $m) }",
                proofs.function_text(bootstrap, "Get-StartRefusal"), proofs.function_text(bootstrap, "Write-StartRefusal"),
                "$python = Join-Path $env:CAR_FOLDER 'python.exe'; $arguments = @('setup'); $global:LASTEXITCODE = 0",
                bootstrap[start:end], "exit $code"])
            done = subprocess.run([str(POWERSHELL), "-NoProfile", "-NonInteractive", "-Command", body], cwd=folder,
                                  env=dict(os.environ, CAR_FOLDER=folder), capture_output=True, text=True,
                                  encoding="utf-8", timeout=120, creationflags=NO_WINDOW)
        self.assertEqual(done.returncode, 1, done.stdout + done.stderr)
        self.assertIn("[x]  A security program on this PC may have stopped or removed python.exe: the file was there and is gone.",
                      done.stdout)
        self.assertIn("The repair did not run, so nothing was changed.", done.stdout)
        self.assertNotIn("Exception", done.stderr)



if __name__ == "__main__":
    unittest.main()
