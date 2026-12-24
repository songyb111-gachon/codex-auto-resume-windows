r"""The setup program asks the new core before install.ps1 starts, and install.ps1 believes only what it can see for itself
(v0.6.28-beta.2, seat nostart; plans/v0628-nops, stage 1; issue #80).

* WordsTests - the one sentence for a program of ours that did not start: install.ps1's and the window's
  (src/gui/InstallerFlow.cs, which the one-file Setup and the Dashboard say it with) against tests/data/start_refusals.json,
  the table car-bin's own test holds the setup program to.
* AnswerTests - the whole installer on a scratch PC (tests/test_rust_install.py's stages, stand-ins and double): the
  answer is used where the claim's marker is there and it is this root and this archive's core, and every other answer is
  asked of the core as before; the two variables are gone before anything is started.
* WatcherFileTests - an archive or an installation without CodexAutoResume.exe or car_core.dll is named wherever #81's checks
  meet it, in the words of a blocked program: before the claim, after the copy (undone), after setup and at the last word.
* EngineTests - a Store-only Codex: nothing says its engine may run but a core, the installed one after the copy.
* SetupExeTests - the one-file Setup, built around a test archive: it asks, hands the answer on, and stops where our
  program did not start.

What the built setup program itself asks and hands on is src/rust/crates/car-bin/tests/setup_answers.rs. Nothing real is
touched.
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
import test_setup as setup_tests  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
INSTALL_PS1 = (ROOT / "build" / "rust_install" / "install.ps1").read_text(encoding="utf-8").replace("\r\n", "\n")
TABLE = json.loads((ROOT / "tests" / "data" / "start_refusals.json").read_text(encoding="utf-8"))
POWERSHELL, NO_WINDOW = window_tests.POWERSHELL, window_tests.NO_WINDOW
HOME, CORE = "CODEX_AUTO_RESUME_SETUP_CLAIMED_HOME", "CODEX_AUTO_RESUME_SETUP_CLAIMED_CORE"
# The setup program's own run (review finding 2): the token it wrote beside the marker, and the variable that names it.
TOKEN, TOKEN_FILE = "CODEX_AUTO_RESUME_SETUP_CLAIMED_TOKEN", ".setup-claim"
RUN_DIGITS = "0123456789abcdef0123456789abcdef"


def own_run(home, written: str | None = RUN_DIGITS) -> dict:
    """The token as the setup program leaves it for install.ps1: in the home, and in the variable."""
    if home and written is not None:
        Path(home).mkdir(parents=True, exist_ok=True)
        (Path(home) / TOKEN_FILE).write_text(written, encoding="utf-8")
    return {TOKEN: RUN_DIGITS}
WATCHER_FILES = ("CodexAutoResume.exe", "car_core.dll")
MARKER = ".owned-by-codex-auto-resume"
PROGRAM = r"C:\scratch\app\bin\codex-auto-resume.exe"

SAYS = r"""
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2.0
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
$script:lines = @()
function Write-Host { param($m) $script:lines += [string]$m }
function Fail { param([string]$m) Write-Host ('  [x]  ' + $m) }
""" + "\n".join(proofs.function_text(INSTALL_PS1, name) for name in ("Get-StartRefusal", "Get-NoAnswer", "Write-StartRefusal",
                                                               "Write-MissingWatcherFile")) + r"""
$table = ConvertFrom-Json $env:CAR_TABLE
$said = @{ not_started = @{}; no_answer = @{} }
foreach ($code in $table.not_started.PSObject.Properties.Name) {
    $inner = if ($code -ne 'none') { New-Object System.ComponentModel.Win32Exception ([int]$code) }
    try { throw (New-Object System.Management.Automation.ApplicationFailedException 'Program failed to run', $inner) }
    catch { $said.not_started[$code] = Get-StartRefusal -Caught $_ -Program $env:CAR_PROGRAM }
}
foreach ($code in $table.no_answer.PSObject.Properties.Name) { $said.no_answer[$code] = Get-NoAnswer -Program $env:CAR_PROGRAM -Code ([int]$code) }
Write-StartRefusal -Why 'why' -Then 'then'
$said.lines = $script:lines
$script:lines = @()
Write-MissingWatcherFile -Missing 'bin\car_core.dll' -From 'this installer came with it' -Then 'then'
$said.came = $script:lines[0]
$said | ConvertTo-Json -Depth 4 -Compress
"""

WINDOW_SAYS = r"""
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
$flow = [Reflection.Assembly]::LoadFile($env:CAR_EXE).GetType('CodexAutoResume.InstallerFlow', $true)
$any = [Reflection.BindingFlags]'Static,NonPublic,Public'
function Ask([string]$name, [object[]]$given) { $flow.GetMethod($name, $any).Invoke($null, $given) }
$said = @{ not_started = @{}; moved = @{} }
foreach ($code in (ConvertFrom-Json $env:CAR_TABLE).not_started.PSObject.Properties.Name) {
    $number = if ($code -eq 'none') { 0 } else { [int]$code }
    $said.not_started[$code] = Ask 'StartRefusal' @($env:CAR_PROGRAM, $number)
}
$said.lines = Ask 'RefusalLines' @('why', 'then')
$said.read = Ask 'BlockedFile' @(([string]$said.lines[0]).Trim().Replace('why', $said.not_started['225']))
$said.library = Ask 'BlockedFile' @($env:CAR_LIBRARY)
$said.moved.empty = Ask 'NothingMoved' @($env:CAR_EMPTY)
$said.moved.installed = Ask 'NothingMoved' @($env:CAR_INSTALLED)
$said | ConvertTo-Json -Depth 4 -Compress
"""


@unittest.skipUnless(window_tests.CSC.is_file() and POWERSHELL.is_file(), "needs the in-box compiler and PowerShell")
class WordsTests(unittest.TestCase):
    def ask(self, script: str, **more) -> dict:
        work = Path(tempfile.mkdtemp(prefix="car-refusals-"))
        self.addCleanup(shutil.rmtree, work, True)
        (work / "installed" / "app").mkdir(parents=True)
        more["CAR_LIBRARY"] = "[x]  " + TABLE["came_with"].replace("codex-auto-resume.exe", "car_core.dll")
        if "CAR_EXE" in script:
            more["CAR_EXE"] = str(window_tests._build(work))
        done = window_tests._powershell(script, work, 300, CAR_TABLE=json.dumps(TABLE), CAR_PROGRAM=PROGRAM,
                                        CAR_EMPTY=str(work / "none"), CAR_INSTALLED=str(work / "installed"), **more)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        return json.loads(done.stdout)

    def test_install_ps1_says_the_tables_text(self):
        said = self.ask(SAYS)
        self.assertEqual(said["not_started"], TABLE["not_started"])
        self.assertEqual(said["no_answer"], TABLE["no_answer"])
        self.assertEqual(said["came"], "  [x]  " + TABLE["came_with"].replace("codex-auto-resume.exe", "car_core.dll"))
        self.assertEqual(said["lines"], ["  [x]  why", "       then"] + TABLE["more"])
        for line in (TABLE["nothing_installed"], TABLE["nothing_changed"]):
            self.assertIn("$nothingChanged = '" + line.strip() + "'", INSTALL_PS1)

    def test_the_window_says_the_tables_text_and_reads_it_back(self):
        said = self.ask(WINDOW_SAYS)
        self.assertEqual(said["not_started"], TABLE["not_started"])
        self.assertEqual(said["lines"], ["  [x]  why", "       then"] + TABLE["more"])
        self.assertEqual((said["read"], said["library"]), ("codex-auto-resume.exe", "car_core.dll"))
        self.assertEqual(said["moved"], {"empty": TABLE["nothing_installed"].strip(),
                                         "installed": TABLE["nothing_changed"].strip()})


def add_line(stage: Path, anchor: str, line: str) -> None:
    script = stage / "install" / "install.ps1"
    text = script.read_bytes().decode("utf-8").replace("\r\n", "\n")
    if text.count(anchor) != 1:
        raise AssertionError("%d times: %s" % (text.count(anchor), anchor))
    script.write_bytes(text.replace(anchor, line + anchor).replace("\n", "\r\n").encode("utf-8"))


class Proof(proofs.InstallerProofs):
    """One scratch PC, without test_rust_install's own tests."""

    def stage(self) -> Path:
        return proofs.rust_stage(self.scratch.folder, "standard", self.scratch.lock)

    def payload_core(self, stage: Path) -> Path:
        return stage / "payload" / "app" / "bin" / "codex-auto-resume.exe"

    def claims(self) -> int:
        return self.scratch.calls("core").count("claim-home")


for _name in [name for name in dir(proofs.InstallerProofs) if name.startswith("test_")]:
    setattr(Proof, _name, None)


@unittest.skipIf(proofs.SKIP, proofs.SKIP or "")
class AnswerTests(Proof):
    def claimed(self, home: Path | None = None) -> Path:
        home = home or self.scratch.home
        home.mkdir(parents=True, exist_ok=True)
        (home / MARKER).write_text("ours\n", encoding="utf-8")
        return home

    def install(self, stage: Path, home, core, code: int = 0, written: str | None = RUN_DIGITS):
        done = self.scratch.install(stage, "-Silent", **{HOME: str(home), CORE: str(core)}, **own_run(home, written))
        self.assertEqual(done.returncode, code, self.said(done))
        self.assertFalse((self.scratch.home / TOKEN_FILE).exists(), "the token outlived the run")
        return done

    def test_an_answer_for_this_home_and_this_core_is_not_asked_again(self):
        stage = self.stage()
        self.claimed()
        self.install(stage, self.scratch.home, self.payload_core(stage))
        self.assertEqual(self.scratch.calls("core")[0], "setup", "the first start of the core by this script")
        self.assertEqual(self.claims(), 0)
        self.assert_rust_installed("standard", stage)

    def test_the_answer_is_gone_before_anything_is_started(self):
        stage = self.stage()
        self.claimed()
        kept = self.scratch.folder / "left.txt"
        # Before the first program this script starts: whatever it starts from here on inherits this environment.
        add_line(stage, "$codex = Get-CodexCli\nif ($null -eq $codex) {\n",
                 "[IO.File]::WriteAllText('%s', [string]$env:%s + '|' + [string]$env:%s)\n" % (kept, HOME, CORE))
        self.install(stage, self.scratch.home, self.payload_core(stage))
        self.assertEqual(kept.read_text(encoding="utf-8"), "|")
        self.assertEqual(self.claims(), 0, "and it was used all the same")

    def test_a_pair_without_this_runs_token_is_asked_again(self):
        """Review finding 2: a pair a person's shell or a bootstrap inherited - every other check agreeing - is no answer
        without the token the setup program wrote for this run: none, another, or one not beside the marker."""
        stage = self.stage()
        for written in (None, "fedcba9876543210fedcba9876543210", RUN_DIGITS.upper()):
            with self.subTest(written=written):
                self.claimed()
                before = self.claims()
                self.install(stage, self.scratch.home, self.payload_core(stage), written=written)
                self.assertEqual(self.claims(), before + 1, "asked the core itself")
                self.assert_rust_installed("standard", stage)

    def test_an_answer_whose_marker_is_gone_is_asked_again(self):
        stage = self.stage()
        self.install(stage, self.scratch.home, self.payload_core(stage))
        self.assertEqual(self.claims(), 1)
        self.assertTrue((self.scratch.home / MARKER).is_file())

    def test_an_answer_never_claims_a_folder_that_is_not_ours(self):
        stage = self.stage()
        (self.scratch.home / "config").mkdir(parents=True)
        done = self.install(stage, self.scratch.home, self.payload_core(stage), code=1)
        self.assertIn("This directory holds files no installation of ours has claimed; nothing was installed.", done.stdout)
        self.assertEqual(sorted(path.name for path in self.scratch.home.iterdir()), ["config"])

    def test_a_marker_that_is_no_plain_file_is_asked_again(self):
        stage = self.stage()
        (self.scratch.home / MARKER).mkdir(parents=True)
        self.scratch.install(stage, "-Silent", **{HOME: str(self.scratch.home), CORE: str(self.payload_core(stage))},
                             **own_run(self.scratch.home))
        self.assertEqual(self.claims(), 1)

    def test_an_answer_for_another_home_is_asked_again(self):
        stage = self.stage()
        self.claimed()
        self.install(stage, self.claimed(self.scratch.folder / "another"), self.payload_core(stage))
        self.assertEqual(self.claims(), 1)
        self.assert_rust_installed("standard", stage)

    def test_an_answer_of_another_core_or_half_an_answer_is_asked_again(self):
        stage = self.stage()
        self.claimed()
        other = self.scratch.folder / "codex-auto-resume.exe"
        shutil.copyfile(self.payload_core(stage), other)
        self.install(stage, self.scratch.home, other)
        self.assertEqual(self.claims(), 1, "another core's")
        self.install(stage, self.scratch.home, "")
        self.assertEqual(self.claims(), 2, "no core named")
        self.install(stage, "", self.payload_core(stage))
        self.assertEqual(self.claims(), 3, "no home named")

    def test_the_setup_programs_whole_run_starts_the_core_once_before_the_copy(self):
        """The built setup program, a Codex beside it, and install.ps1 with its own start of the core made to fail: only
        the setup program's start can have claimed the home."""
        stage = self.stage()
        codex = self.scratch.folder / "local" / "OpenAI" / "Codex" / "bin" / "abc123" / "codex.exe"
        codex.parent.mkdir(parents=True)
        source = codex.with_name("codex.cs")
        source.write_text("static class Codex { static int Main() { return 0; } }\n", encoding="utf-8")
        subprocess.run([str(window_tests.CSC), "/nologo", "/out:" + str(codex), str(source)], check=True,
                       capture_output=True, creationflags=NO_WINDOW)
        add_line(stage, "    try { $claim = & $PayloadCore 'claim-home' 2>$null }\n", "    exit 77\n")
        setup = self.payload_core(stage).with_name("codex-auto-resume-setup.exe")
        done = subprocess.run([str(setup), "-Handover", "install", "-Edition", "standard", "-Silent"], cwd=str(setup.parent),
                              env=self.scratch.env(CAR_NO_REAL_ENGINE="1"), timeout=600, creationflags=NO_WINDOW,
                              stdin=subprocess.DEVNULL, capture_output=True)
        log = (self.scratch.folder / "temp" / "CodexAutoResume-Setup.log").read_text(encoding="utf-8")
        self.assertEqual(done.returncode, 0, log)
        self.assertEqual(self.scratch.calls("core")[:2], ["setup-answers", "setup"])
        self.assert_rust_installed("standard", stage)


@unittest.skipIf(proofs.SKIP, proofs.SKIP or "")
class WatcherFileTests(Proof):
    def assert_named(self, done, name: str, before: str, line: str) -> None:
        self.assertEqual(done.returncode, 1, self.said(done))
        self.assertIn(line + " at app\\bin\\" + name, done.stdout)
        said = "[x]  A security program on this PC may have stopped or removed %s: %s, and it is missing or not a whole file."
        self.assertEqual(done.stdout.count(said % (name, before)), 1, self.said(done))
        self.assertIn("docs/VERIFY.md#code-signing", done.stdout)
        for vague in ("could not be confirmed", "Installed and running.", "Nothing else to do."):
            self.assertNotIn(vague, done.stdout)

    def test_an_archive_without_one_is_refused_before_anything_is_claimed(self):
        for name in WATCHER_FILES:
            with self.subTest(name):
                stage = self.stage()
                self.payload_core(stage).with_name(name).write_bytes(b"")
                done = self.scratch.install(stage, "-Silent")
                self.assert_named(done, name, "this installer came with it", "Incomplete watcher payload")
                self.assertIn("Nothing was installed or changed.", done.stdout)
                self.assertEqual((self.scratch.calls("core"), self.scratch.home.exists()), ([], False))

    def test_over_an_installed_version_it_says_that_one_goes_on(self):
        stage = self.stage()
        self.assertEqual(self.scratch.install(stage, "-Silent").returncode, 0)
        kept = self.scratch.snapshot()
        self.payload_core(stage).with_name("car_core.dll").unlink()
        done = self.scratch.install(stage, "-Silent")
        self.assert_named(done, "car_core.dll", "this installer came with it", "Incomplete watcher payload")
        self.assertIn("Nothing was changed: the version installed here is as it was and goes on.", done.stdout)
        self.assertEqual((self.scratch.running_as(), self.scratch.snapshot()), ("rust", kept))

    def take(self, stage: Path, anchor: str, name: str) -> None:
        add_line(stage, anchor, "Remove-Item -LiteralPath (Join-Path $AppDir 'bin\\%s') -Force\n" % name)

    def test_one_taken_after_the_copy_undoes_the_copy(self):
        stage = self.stage()
        self.assertEqual(self.scratch.install(stage, "-Silent").returncode, 0)
        kept = self.scratch.home / "app" / "bin" / "before.txt"
        kept.write_text("the version that was here", encoding="utf-8")
        self.take(stage, "        # Keep this inside the existing copy rollback", "CodexAutoResume.exe")
        done = self.scratch.install(stage, "-Silent")
        self.assert_named(done, "CodexAutoResume.exe", "it was copied into place", "Incomplete watcher copy")
        self.assertIn("The existing installation was put back; nothing was changed.", done.stdout)
        self.assertTrue(kept.is_file() and kept.with_name("CodexAutoResume.exe").is_file())

    def test_one_taken_before_or_during_setup_is_the_reason_setup_failed(self):
        stage = self.stage()
        self.take(stage, "    Step 'Setting up the watcher'\n", "car_core.dll")
        done = self.scratch.install(stage, "-Silent")
        self.assert_named(done, "car_core.dll", "it was installed", "Watcher file missing or invalid after setup")
        self.assertIn("Nothing is being watched yet.", done.stdout)

    def test_one_taken_by_the_health_check_is_the_last_word(self):
        stage = self.stage()
        # The library: the host runs by then, and Windows does not delete a running program.
        self.take(stage, "    Step 'Checking the installation'\n", "car_core.dll")
        done = self.scratch.install(stage, "-Silent")
        self.assert_named(done, "car_core.dll", "it was installed", "Watcher file missing or invalid after the health check")
        self.assertIn("The watcher cannot run without it, so nothing is being watched.", done.stdout)
        self.assertEqual(done.stdout.rstrip().splitlines()[-1], "Finished with problems. See the messages above.")


class BootstrapWordsTests(unittest.TestCase):
    @unittest.skipUnless(proofs.POWERSHELL.is_file(), "Windows PowerShell")
    def test_a_repair_of_an_installation_without_one_says_the_same_and_how_to_repair_it(self):
        bootstrap = (ROOT / "scripts" / "bootstrap.ps1").read_text(encoding="utf-8").replace("\r\n", "\n")
        start = bootstrap.index("    $missing = Get-IncompleteWatcherFile -Home_ $installHome -Standing $standing\n")
        block = bootstrap[start:bootstrap.index("    if ($standing -eq 0) {\n", start)]
        with tempfile.TemporaryDirectory(prefix="car-unwatched-") as folder:
            bin_ = Path(folder) / "home" / "app" / "bin"
            bin_.mkdir(parents=True)
            for name in ("codex-auto-resume.exe", *WATCHER_FILES):
                (bin_ / name).write_bytes(b"MZ")
            script = Path(folder) / "block.ps1"
            script.write_text("\n".join([
                "function Step { param([string]$m) Write-Host ('  ' + $m) }",
                "function Fail { param([string]$m) Write-Host ('  [x]  ' + $m) }",
                proofs.function_text(bootstrap, "Get-IncompleteWatcherFile"), proofs.function_text(bootstrap, "Write-StartRefusal"),
                "$installHome = '%s'; $standing = 0" % (Path(folder) / "home"), block, "exit 7"]), encoding="utf-8-sig")

            def run():
                return subprocess.run([str(proofs.POWERSHELL), "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File",
                                       str(script)], capture_output=True, text=True, encoding="utf-8", errors="replace",
                                      timeout=60, creationflags=proofs.NO_WINDOW)
            self.assertEqual(run().returncode, 7, "a whole installation goes on")
            for name in WATCHER_FILES:
                with self.subTest(name):
                    (bin_ / name).write_bytes(b"")
                    done = run()
                    self.assertEqual(done.returncode, 1, done.stdout + done.stderr)
                    for line in ("The watcher file app\\bin\\%s is missing or invalid." % name,
                                 TABLE["came_with"].replace("codex-auto-resume.exe", name).replace("this installer came with it", "it was installed"),
                                 "Nothing was downloaded and nothing was changed. Add -Force to install this version over it.", "docs/VERIFY.md#code-signing"):
                        self.assertIn(line, done.stdout)
                    (bin_ / name).write_bytes(b"MZ")


STORE = r"""function Get-AppxPackage {
    param([string]$Name, $ErrorAction)
    return [pscustomobject]@{ PackageFamilyName = 'OpenAI.Codex_2p2nqsd0c76g0'; Status = 'Ok'; SignatureKind = 'Store'
                              IsDevelopmentMode = $false; InstallLocation = $env:CAR_STORE }
}
"""


@unittest.skipIf(proofs.SKIP, proofs.SKIP or "")
class EngineTests(Proof):
    """install.ps1 with its own Get-CodexCli, over a scratch Store package."""

    def setUp(self):
        super().setUp()
        self.store = self.scratch.folder / "store"
        (self.store / "app" / "resources").mkdir(parents=True)
        (self.store / "app" / "resources" / "codex.exe").write_bytes(b"MZ")
        self.built = self.stage()
        script = self.built / "install" / "install.ps1"
        text = script.read_bytes().decode("utf-8").replace("\r\n", "\n")
        stand_in = proofs.STAND_INS["Get-CodexCli"]
        self.assertEqual(text.count(stand_in), 1)
        text = text.replace(stand_in, STORE + proofs.function_text(INSTALL_PS1, "Get-CodexCli") + "\n")
        script.write_bytes(text.replace("\n", "\r\n").encode("utf-8"))

    def install(self, answered: bool, trusted: bool, own: bool = True):
        more = {"CAR_STORE": str(self.store)}
        if answered:
            self.scratch.home.mkdir(parents=True, exist_ok=True)
            (self.scratch.home / MARKER).write_text("ours\n", encoding="utf-8")
            more.update({HOME: str(self.scratch.home), CORE: str(self.payload_core(self.built))})
            more.update(own_run(self.scratch.home, RUN_DIGITS if own else None))
        if trusted:
            more["CAR_DOUBLE_ENGINE_TRUSTED"] = "1"
        return self.scratch.install(self.built, "-Silent", **more)

    def asked(self) -> list:
        """Who was asked about the engine: the core of the archive, or the installed one."""
        return ["installed" if Path(record["core"]).resolve().is_relative_to(self.scratch.home.resolve()) else "archive"
                for record in self.scratch.records() if record["role"] == "core" and record["words"][0] == "engine-trusted"]

    def codex_calls(self) -> list:
        return self.scratch.codex_log.read_text(encoding="utf-8-sig").splitlines() if self.scratch.codex_log.is_file() else []

    def test_with_an_answer_the_installed_core_is_asked_before_the_engine_is_started(self):
        done = self.install(answered=True, trusted=True)
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assertEqual(self.asked(), ["installed"])
        self.assertIn("[ok] Codex plugin installed", done.stdout)
        self.assertNotIn("plugin --help", self.codex_calls(), "it was not started before it was asked about")
        self.assertTrue(self.codex_calls()[0].startswith("plugin marketplace add"), self.codex_calls())

    def test_with_an_answer_an_engine_nobody_knows_is_never_started(self):
        done = self.install(answered=True, trusted=False)
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assertEqual(self.asked(), ["installed"])
        self.assertEqual(self.codex_calls(), [])
        self.assertIn("is not one this installer may start", done.stdout)
        self.assertNotIn("[ok] Codex plugin installed", done.stdout)

    def test_an_inherited_pair_still_has_plugin_support_known_before_a_file_moves(self):
        """Review finding 2: the pair without this run's token, over a trusted Store engine: the archive's core is asked
        about the engine and `codex plugin --help` runs before the copy, as on every road without the setup program."""
        done = self.install(answered=True, trusted=True, own=False)
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assertEqual(self.asked()[0], "archive")
        calls = self.codex_calls()
        self.assertTrue(calls and calls[0].endswith("plugin --help"), calls)
        self.assertLess(done.stdout.index("[ok] Found Codex"), done.stdout.index("The program files are in place"))

    def test_without_an_answer_the_archives_core_is_asked_first_as_before(self):
        done = self.install(answered=False, trusted=False)
        self.assertEqual(done.returncode, 1, self.said(done))
        self.assertEqual((self.asked(), self.codex_calls()), (["archive"], []))
        self.assertIn("The ChatGPT/Codex desktop app was not found.", done.stdout)
        self.assertFalse(self.scratch.home.exists(), "refused before the home is claimed")
        done = self.install(answered=False, trusted=True)
        self.assertEqual(done.returncode, 0, self.said(done))
        self.assertEqual(self.codex_calls()[0], "plugin --help")


# The setup program, for the one-file Setup's tests: it keeps its words and says what the test tells it to.
ASKED = r"""using System;
using System.IO;

static class Asked
{
    static int Main(string[] arguments)
    {
        File.AppendAllText(Environment.GetEnvironmentVariable("SETUP_TEST_RECORD"), "asked=[" + string.Join(" ", arguments) + "]\r\n");
        Console.Out.Write(Environment.GetEnvironmentVariable("SETUP_TEST_SAYS"));
        return int.Parse(Environment.GetEnvironmentVariable("SETUP_TEST_CODE"));
    }
}
"""
RECORDER = setup_tests.RECORDER.replace(
    "@echo off\r\n", "@echo off\r\n>>\"%%SETUP_TEST_RECORD%%\" echo handed=[%%%s%%][%%%s%%][%%%s%%]\r\n" % (HOME, CORE, TOKEN))


@unittest.skipUnless(setup_tests.CSC.is_file(), "the in-box C# compiler is not available")
class SetupExeTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.work = Path(tempfile.mkdtemp(prefix="setup-answers-"))
        (cls.work / "asked.cs").write_text(ASKED, encoding="utf-8")
        program = cls.work / "asked.exe"
        subprocess.run([str(setup_tests.CSC), "/nologo", "/target:winexe", "/out:" + str(program), str(cls.work / "asked.cs")],
                       check=True, capture_output=True, creationflags=NO_WINDOW)
        entry = "payload/app/bin/codex-auto-resume-setup.exe"
        entries = dict(setup_tests.TEST_ENTRIES, **{"Install.cmd": RECORDER.encode("ascii"), entry: program.read_bytes()})
        cls.exe = setup_tests.build_around(entries, cls.work / "asks")[1]
        cls.broken = setup_tests.build_around(dict(entries, **{entry: b"not a program"}), cls.work / "broken")[1]

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.work, ignore_errors=True)

    def run_setup(self, exe: Path, *arguments: str, says: str = "", code: int = 0):
        scratch = setup_tests.Scratch(self)
        kept = {name: os.environ.get(name) for name in ("SETUP_TEST_SAYS", "SETUP_TEST_CODE", HOME, CORE, TOKEN,
                                                        "CODEX_AUTO_RESUME_PLUGIN_HOME")}
        os.environ.update({"SETUP_TEST_SAYS": says, "SETUP_TEST_CODE": str(code), HOME: "stale", CORE: "stale", TOKEN: "stale",
                           "CODEX_AUTO_RESUME_PLUGIN_HOME": str(scratch.base / "home")})
        try:
            done = scratch.run(exe, *arguments, exit_code=0)
        finally:
            for name, value in kept.items():
                if value is None:
                    os.environ.pop(name, None)
                else:
                    os.environ[name] = value
        lines = [line for line in scratch.recorded() if line.startswith(("asked=", "handed=", "args="))]
        self.assertEqual(scratch.left(), [], "the folder it unpacked into is removed")
        return done, lines

    def test_it_asks_first_and_hands_the_answer_to_install_cmd(self):
        done, lines = self.run_setup(self.exe, "-SkipStartup",
                                     says="answers: home, core, token\r\nC:\\h\r\nC:\\c.exe\r\n%s\r\n" % RUN_DIGITS)
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertEqual(lines, ["asked=[-Answers]", "handed=[C:\\h][C:\\c.exe][%s]" % RUN_DIGITS, "args=[-SkipStartup -Silent]"])

    def test_without_an_answer_install_cmd_runs_as_before_and_nothing_stale_is_passed_on(self):
        answer = "answers: home, core, token\nC:\\h\nC:\\c.exe\n%s\n" % RUN_DIGITS
        for says, code in (("", 0), ("something else\n", 0), ("", 101), (answer, 3),
                           ("answers: home, core\nC:\\h\nC:\\c.exe\n", 0)):
            with self.subTest(says=says, code=code):
                done, lines = self.run_setup(self.exe, says=says, code=code)
                self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
                self.assertEqual(lines, ["asked=[-Answers]", "handed=[][][]", "args=[-Silent]"])

    def test_an_uninstall_asks_nothing(self):
        done, lines = self.run_setup(self.exe, "-Uninstall", says="answers: home, core, token\nC:\\h\nC:\\c.exe\n%s\n" % RUN_DIGITS)
        self.assertEqual((done.returncode, lines), (0, ["handed=[][][]", "args=[-Uninstall -Silent]"]))

    def test_a_new_core_that_did_not_start_stops_it_before_install_cmd(self):
        said = ["  [x]  " + TABLE["not_started"]["225"], TABLE["nothing_installed"]] + TABLE["more"]
        done, lines = self.run_setup(self.exe, says="\n".join(said) + "\n", code=1)
        self.assertEqual((done.returncode, lines), (1, ["asked=[-Answers]"]))
        self.assertEqual(done.stdout.decode("utf-8").splitlines()[-len(said):], said)

    def test_a_setup_program_that_does_not_start_stops_it_in_the_same_words(self):
        done, lines = self.run_setup(self.broken)
        self.assertEqual((done.returncode, lines), (1, []))
        said = done.stdout.decode("utf-8")
        # 193 or 216, as Windows finds that these bytes are no program of its own.
        started = TABLE["not_started"]["193"].replace("codex-auto-resume.exe", "codex-auto-resume-setup.exe")
        self.assertIn("  [x]  " + started, said.replace("(error 216)", "(error 193)"))
        self.assertIn(TABLE["nothing_installed"], said)


if __name__ == "__main__":
    unittest.main()
