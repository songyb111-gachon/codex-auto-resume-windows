r"""The Codex compatibility data is refreshed on a Rust installation, by both routes v0.6.26 refreshed it.

v0.6.26 refreshes the data at exactly two moments (scripts/bootstrap.ps1, "Refreshing the Codex compatibility data"):

* an update check that reached github.com - the window's Check for updates and the advanced edition's weekly check run
  the installation's own `bootstrap.ps1 -CheckOnly`, whose Update-CompatibilityData downloads the document and hands it
  to the installation's validator;
* the Diagnostics page's refresh button - the bridge's `compat-refresh` (src/gui/DashboardCompat.cs), which runs the same
  bootstrap with `-Compatibility` (`compatio.run_refresh`) and reads back its `compatibility:` line.

On the first beta's candidate (a8d06fd60) a Rust installation took neither: Update-CompatibilityData asked for
`app\src\codex_auto_resume\controlcli.py`, which a Rust archive never carries (and its runtime\python.exe is car-legacy's
stand-in, which refuses the compat-import line), so it answered `unavailable` without asking; and the core's host answered
`compat-refresh` with NotImplementedError, so the button never reached the bootstrap at all. These tests run the BUILT
Rust core (src/rust/target/release, src/advanced/rust/target/release) in a scratch home staged as scripts/build/rust_release.py stages the
archive, with the network stubbed as tests/test_compat_bootstrap.py stubs it: the download is a stand-in that copies a
document the test wrote (and the copies' addresses point at a port nothing listens on), so no request leaves this PC.
Every core process gets the Rust lane's real-world guards and a Codex where nothing is.

A Python installation (v0.6.26, before its migration) still takes the Python route: its own `controlcli compat-import`.

    PYTHONPATH="src;tests" python -m unittest test_rust_compat_refresh
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

from scripts.build import ref26

ROOT = Path(__file__).resolve().parents[1]
_BUILD = str(ROOT / "scripts" / "build")
if _BUILD not in sys.path:
    sys.path.insert(0, _BUILD)

import rust_release  # noqa: E402

POWERSHELL = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32" / "WindowsPowerShell" / "v1.0" / "powershell.exe"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
BOOTSTRAP = ROOT / "scripts" / "bootstrap.ps1"
RELEASE = {"standard": ROOT / "src" / "rust" / "target" / "release", "advanced": ROOT / "src" / "advanced" / "rust" / "target" / "release"}
VERSION = "0.6.27-beta"
RAW = "https://raw.githubusercontent.com/songyb111-gachon/codex-auto-resume-windows/main/src/codex_auto_resume/data/codex_compat.json"
RAW_ADVANCED = ("https://raw.githubusercontent.com/songyb111-gachon/codex-auto-resume-windows/main/advanced/compat/"
                "codex_compat_advanced.json")
# One newer than the bundled baseline, whatever sequence the data on main has reached (test_compat_bootstrap's rule).
NEWER = json.loads((ROOT / "src" / "codex_auto_resume" / "data" / "codex_compat.json")
                   .read_text(encoding="utf-8"))["sequence"] + 1

# The download, stood in: every address asked is written down, and the body is the file the test wrote for it. It
# replaces the script's own Get-Remote, the one door every download goes through.
STAND_IN_REMOTE = r"""function Get-Remote {
    param([string]$Uri, [string]$OutFile, [string]$What, [string[]]$Hosts = $AllowedHosts,
          [int]$TimeoutSec = 300, [switch]$Deadline, [switch]$Count, [long]$MaxBytes = 0)
    Add-Content -LiteralPath $env:CAR_ASKED -Value ($Uri + ' ' + $TimeoutSec)
    $body = $env:CAR_BODY
    if ($Uri -like '*advanced*') { $body = $env:CAR_BODY_ADVANCED }
    if (-not $body) { throw 'the network is not there' }
    [IO.File]::WriteAllBytes($OutFile, [IO.File]::ReadAllBytes($body))
}
"""

# The functions Update-CompatibilityData and its advanced twin use, lifted out of the script by the PowerShell parser
# (test_compat_bootstrap's way), the stand-in download defined after them, and both asked of the home as an update check
# asks them - with no -Python, -Source or -Core: what the installation has decides.
PROBE = r"""
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 2.0
$errors = $null
$ast = [System.Management.Automation.Language.Parser]::ParseFile($env:CAR_BOOTSTRAP, [ref]$null, [ref]$errors)
if ($errors -and $errors.Count) { throw 'bootstrap.ps1 does not parse' }
$wanted = @('Step', 'Update-CompatibilityData', 'Update-AdvancedCompatibilityData', 'Get-Edition', 'Get-CompatibilityExit')
foreach ($node in $ast.FindAll({ param($n)
        $n -is [System.Management.Automation.Language.FunctionDefinitionAst] }, $true)) {
    if ($wanted -contains $node.Name) { Invoke-Expression $node.Extent.Text }
}
foreach ($name in @('$AllowedHosts', '$CompatibilityUrl', '$AdvancedCompatibilityUrl', '$CompatibilityHosts',
                    '$CompatibilityMaxBytes', '$ExitUnavailable', '$ExitCompatibilityRefused')) {
    $found = $ast.FindAll({ param($n)
        $n -is [System.Management.Automation.Language.AssignmentStatementAst] -and
        $n.Left.Extent.Text -eq $name }, $true)
    if (-not $found) { throw ('bootstrap.ps1 has no ' + $name) }
    Invoke-Expression $found[0].Extent.Text
}
$CompatibilityUrl = 'https://127.0.0.1:1/codex_compat.json'
$AdvancedCompatibilityUrl = 'https://127.0.0.1:1/codex_compat_advanced.json'
Invoke-Expression $env:CAR_REMOTE
$arguments = @{ Home_ = $env:CAR_HOME }
if ($env:CAR_PYTHON) { $arguments['Python'] = $env:CAR_PYTHON; $arguments['Source'] = $env:CAR_SOURCE }
$answer = Update-CompatibilityData @arguments
$advanced = Update-AdvancedCompatibilityData -Home_ $env:CAR_HOME
@{ answer = $answer; advanced = $advanced; exit = (Get-CompatibilityExit $answer);
   edition = (Get-Edition -Src (Join-Path $env:CAR_HOME 'app\src')) } | ConvertTo-Json -Compress
"""


def a_document(sequence=NEWER, **extra):
    value = {"format": "codex-auto-resume-compat/1", "sequence": sequence,
             "published_at": "2026-09-18T00:00:00Z", "expires_at": "2099-01-01T00:00:00Z",
             "min_product": "0.6.4", "requires_signature": False, "engines": [], "advisories": []}
    value.update(extra)
    return value


def missing(edition: str) -> str | None:
    if not POWERSHELL.is_file():
        return "no Windows PowerShell"
    names = ["codex-auto-resume.exe", "codex-auto-resume-setup.exe", "car_core.dll"]
    if edition == "advanced":
        names.append("codex-auto-resume-measure.exe")
    for name in names:
        if not (RELEASE[edition] / name).is_file():
            return "not built: %s (cargo build --release in the edition's workspace)" % (RELEASE[edition] / name)
    for name in ("python.exe", "pythonw.exe", "codex-auto-resume-link.exe"):
        if not (RELEASE["standard"] / name).is_file():
            return "not built: %s (cargo build --release in src/rust/)" % (RELEASE["standard"] / name)
    return None


def guarded_environment(place: Path, **extra) -> dict:
    """The Rust lane's guards for every core process (tests/rustdiff/shim.py's), a Codex where nothing is, and the
    scratch folders the product would otherwise read this PC's own from."""
    environment = dict(os.environ)
    for name in ("PYTHONPATH", "CODEX_AR_CORE", "CODEX_AUTO_RESUME_HOME", "CODEX_HOME"):
        environment.pop(name, None)
    machine = place / "machine"
    for folder in ("registry", "local", "roaming", "profile", "Desktop", "codex-home"):
        (machine / folder).mkdir(parents=True, exist_ok=True)
    environment.update({
        "CAR_NO_REAL_ENGINE": "1", "CAR_NO_REAL_IPC": "1", "CAR_NO_POWER_ACTION": "1",
        "CAR_NO_REAL_POWER": str(machine / "power.txt"), "CAR_NO_REAL_LAUNCH": str(machine / "launches.txt"),
        "CAR_NO_REAL_TOAST": str(machine / "toasts.txt"), "CAR_NO_REAL_SECRETS": str(machine / "secrets.txt"),
        "CAR_NO_REAL_NETWORK": str(machine / "network.txt"), "CAR_NO_REAL_PROCESSES": str(machine / "processes.txt"),
        "CAR_NO_REAL_REGISTRY": str(machine / "registry"),
        "CODEX_AUTO_RESUME_CODEX_EXE": str(machine / "no-codex" / "codex.exe"),
        "CODEX_AUTO_RESUME_DESKTOP": str(machine / "Desktop"), "CODEX_HOME": str(machine / "codex-home"),
        "LOCALAPPDATA": str(machine / "local"), "APPDATA": str(machine / "roaming"),
    })
    environment.update(extra)
    return environment


def stage_home(folder: Path, edition: str) -> Path:
    """A Rust installation: the archive's payload as rust_release.py stages it from the cargo build (the window, the MCP
    launcher and the host stood in by car-legacy's programs, as tests/test_rust_install.py stands them in), in a home
    whose name holds a space."""
    work = folder / ("in-" + edition)
    work.mkdir(parents=True)
    pythonw = RELEASE["standard"] / "pythonw.exe"
    (work / "window.exe").write_bytes(pythonw.read_bytes() + b"\0stand-in window " + edition.encode())
    stage = rust_release.stage_edition(folder / ("stage-" + edition), edition, VERSION, bins=RELEASE[edition],
                                       legacy=RELEASE["standard"], window=work / "window.exe",
                                       launcher=RELEASE["standard"] / "python.exe", host=pythonw)
    home = folder / ("home " + edition)
    shutil.copytree(stage / "payload", home)
    shutil.rmtree(stage)
    return home


def cache_sequence(home: Path):
    cache = home / "config" / "compat-cache.json"
    if not cache.is_file():
        return None
    return json.loads(cache.read_text(encoding="utf-8"))["document"]["sequence"]


@unittest.skipUnless(sys.platform == "win32", "the bootstrap and the core are Windows'")
class RustInstallationRefreshTests(unittest.TestCase):
    """Both routes on a Rust installation of each edition."""

    @classmethod
    def setUpClass(cls):
        cls.folder = tempfile.TemporaryDirectory(prefix="car-compatfix-")
        cls.root = Path(cls.folder.name)
        cls.homes = {}

    @classmethod
    def tearDownClass(cls):
        cls.folder.cleanup()

    def home(self, edition: str) -> Path:
        reason = missing(edition)
        if reason:
            self.skipTest(reason)
        if edition not in self.homes:
            self.homes[edition] = stage_home(self.root / edition, edition)
        home = self.homes[edition]
        shutil.rmtree(home / "config", ignore_errors=True)
        return home

    def probe(self, home: Path, body: bytes | None, advanced_body: bytes | None = None, **extra):
        place = Path(tempfile.mkdtemp(dir=self.root))
        asked = place / "asked.txt"
        environment = guarded_environment(place, CAR_BOOTSTRAP=str(BOOTSTRAP), CAR_HOME=str(home),
                                          CAR_ASKED=str(asked), CAR_REMOTE=STAND_IN_REMOTE, **extra)
        if body is not None:
            (place / "body.json").write_bytes(body)
            environment["CAR_BODY"] = str(place / "body.json")
        if advanced_body is not None:
            (place / "advanced.json").write_bytes(advanced_body)
            environment["CAR_BODY_ADVANCED"] = str(place / "advanced.json")
        done = subprocess.run([str(POWERSHELL), "-NoProfile", "-NonInteractive", "-Command", PROBE],
                              capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=300,
                              env=environment, creationflags=NO_WINDOW)
        self.assertEqual(done.returncode, 0, done.stderr[-2000:] + done.stdout[-2000:])
        result = json.loads(done.stdout.strip().splitlines()[-1])
        result["asked"] = asked.read_text(encoding="utf-8").split() if asked.exists() else []
        result["printed"] = done.stdout
        result["network"] = place / "machine" / "network.txt"
        return result

    # ------------------------------------------------------------------ the update check's refresh (bootstrap.ps1)
    def test_the_update_check_refreshes_a_rust_installation_through_its_core(self):
        home = self.home("standard")
        self.assertFalse((home / "app" / "src" / "codex_auto_resume" / "controlcli.py").exists(),
                         "a Rust archive carries no controlcli.py")
        result = self.probe(home, json.dumps(a_document()).encode("utf-8"))
        self.assertEqual(result["answer"], "refreshed %d" % NEWER, result["printed"][-2000:])
        self.assertEqual(result["exit"], 0)
        self.assertEqual(cache_sequence(home), NEWER, "the core's validator wrote the cache")
        envelope = json.loads((home / "config" / "compat-cache.json").read_text(encoding="utf-8"))
        self.assertEqual(envelope["origin"], "main", "handed over as the update check's: --origin main")
        self.assertIn("Asking raw.githubusercontent.com for the Codex compatibility data", result["printed"])
        self.assertEqual(result["asked"][0], "https://127.0.0.1:1/codex_compat.json")
        self.assertIsNone(result["advanced"], "a standard installation asks nothing more")
        self.assertEqual(result["edition"], "standard")

    def test_the_core_refuses_what_its_validator_refuses_and_keeps_nothing(self):
        home = self.home("standard")
        result = self.probe(home, json.dumps({"format": "codex-auto-resume-compat/9"}).encode("utf-8"))
        self.assertEqual(result["answer"], "refused unknown_format", result["printed"][-2000:])
        self.assertIsNone(cache_sequence(home))
        older = self.probe(home, json.dumps(a_document(sequence=0)).encode("utf-8"))
        self.assertRegex(older["answer"], r"^refused [a-z_]+$")
        self.assertIsNone(cache_sequence(home))

    def test_no_network_is_still_an_answer_on_a_rust_installation(self):
        home = self.home("standard")
        result = self.probe(home, None)
        self.assertEqual(result["answer"], "unavailable")
        self.assertIsNone(cache_sequence(home))

    def test_an_advanced_rust_installation_refreshes_both_documents(self):
        home = self.home("advanced")
        advanced = b'{"not": "read by the bootstrap"}'
        result = self.probe(home, json.dumps(a_document()).encode("utf-8"), advanced)
        self.assertEqual(result["edition"], "advanced")
        self.assertEqual(result["answer"], "refreshed %d" % NEWER, result["printed"][-2000:])
        self.assertEqual(cache_sequence(home), NEWER, "the advanced core's validator wrote the cache")
        self.assertEqual(result["advanced"], "fetched")
        self.assertEqual((home / "config" / "compat-advanced.download.json").read_bytes(), advanced,
                         "moved unread, for the advanced edition to judge at its next read")

    # --------------------------------------------------------- the Diagnostics page's refresh (bridge compat-refresh)
    def refresh_through_the_core(self, home: Path, body: bytes, guarded: bool):
        """The bridge's `compat-refresh`, as the Dashboard calls it on the one-shot bridge, over a scratch home whose
        bootstrap is a copy with the download stood in and its addresses pointing nowhere."""
        script = home / "app" / "scripts" / "bootstrap.ps1"
        text = BOOTSTRAP.read_text(encoding="utf-8").replace("\r\n", "\n")
        self.assertIn(RAW, text)
        text = text.replace(RAW, "https://127.0.0.1:1/codex_compat.json").replace(
            RAW_ADVANCED, "https://127.0.0.1:1/codex_compat_advanced.json")
        text, count = re.subn(r"^function Get-Remote \{\n.*?^\}\n", lambda _: STAND_IN_REMOTE, text, count=1,
                              flags=re.M | re.S)
        self.assertEqual(count, 1, "the bootstrap has a Get-Remote to stand in for")
        script.write_bytes(text.replace("\n", "\r\n").encode("ascii"))
        place = Path(tempfile.mkdtemp(dir=self.root))
        (place / "body.json").write_bytes(body)
        environment = guarded_environment(place, CAR_ASKED=str(place / "asked.txt"), CAR_BODY=str(place / "body.json"))
        if not guarded:
            # The bootstrap is what reaches the network, and here it reaches only the stand-in above: the guard is off
            # for this one process so the core starts it (the guard's own refusal is the next test's).
            environment.pop("CAR_NO_REAL_NETWORK")
        core = home / "app" / "bin" / "codex-auto-resume.exe"
        done = subprocess.run([str(core), "bridge", "--home", str(home), "compat-refresh"], capture_output=True,
                              text=True, encoding="utf-8", errors="replace", timeout=300, env=environment,
                              stdin=subprocess.DEVNULL, creationflags=NO_WINDOW)
        lines = [line for line in done.stdout.splitlines() if line.strip()]
        self.assertTrue(lines, done.stderr[-2000:])
        asked = (place / "asked.txt").read_text(encoding="utf-8").split() if (place / "asked.txt").exists() else []
        return json.loads(lines[-1]), asked, place / "machine" / "network.txt"

    def test_the_diagnostics_refresh_reaches_the_bootstrap_and_the_core_validates(self):
        home = self.home("standard")
        reply, asked, _ = self.refresh_through_the_core(home, json.dumps(a_document()).encode("utf-8"), False)
        self.assertIs(reply.get("ok"), True, reply)
        result = reply["result"]
        self.assertEqual((result["answer"], result["sequence"], result["reason"]), ("refreshed", NEWER, None), reply)
        self.assertIn("compatibility", result, "the fresh view comes with the answer")
        self.assertEqual(cache_sequence(home), NEWER)
        self.assertEqual(asked[:1], ["https://127.0.0.1:1/codex_compat.json"])

    def test_the_diagnostics_refresh_says_what_the_validator_refused(self):
        home = self.home("standard")
        reply, _, _ = self.refresh_through_the_core(home, b'{"format": "codex-auto-resume-compat/9"}', False)
        self.assertIs(reply.get("ok"), True, reply)
        self.assertEqual((reply["result"]["answer"], reply["result"]["reason"]), ("refused", "unknown_format"), reply)
        self.assertIsNone(cache_sequence(home))

    def test_under_the_network_guard_the_core_starts_no_bootstrap(self):
        home = self.home("standard")
        reply, asked, record = self.refresh_through_the_core(home, json.dumps(a_document()).encode("utf-8"), True)
        self.assertIs(reply.get("ok"), True, reply)
        self.assertEqual(reply["result"]["answer"], "unavailable", reply)
        self.assertEqual(asked, [], "no PowerShell was started")
        self.assertEqual(record.read_text(encoding="utf-8"), "network\tpowershell.exe -Compatibility\n")
        self.assertIsNone(cache_sequence(home))


@unittest.skipUnless(POWERSHELL.is_file(), "the bootstrap is PowerShell on Windows")
class PythonInstallationRefreshTests(unittest.TestCase):
    """A v0.6.26 installation before its migration: no core in app\\bin, so its own Python validator, as before."""

    def setUp(self):
        folder = tempfile.TemporaryDirectory(prefix="car-compatfix-py-")
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.home = self.root / "home"
        (self.home / "config").mkdir(parents=True)

    def probe(self, body: bytes):
        (self.root / "body.json").write_bytes(body)
        environment = guarded_environment(self.root, CAR_BOOTSTRAP=str(BOOTSTRAP), CAR_HOME=str(self.home),
                                          CAR_ASKED=str(self.root / "asked.txt"), CAR_REMOTE=STAND_IN_REMOTE,
                                          CAR_BODY=str(self.root / "body.json"), CAR_PYTHON=sys.executable,
                                          CAR_SOURCE=str(ref26.roots()[0]))
        done = subprocess.run([str(POWERSHELL), "-NoProfile", "-NonInteractive", "-Command", PROBE],
                              capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=300,
                              env=environment, creationflags=NO_WINDOW)
        self.assertEqual(done.returncode, 0, done.stderr[-2000:] + done.stdout[-2000:])
        return json.loads(done.stdout.strip().splitlines()[-1])

    def test_a_python_installation_takes_its_python_validator(self):
        self.assertFalse((self.home / "app" / "bin" / "codex-auto-resume.exe").exists())
        result = self.probe(json.dumps(a_document()).encode("utf-8"))
        self.assertEqual(result["answer"], "refreshed %d" % NEWER)
        self.assertEqual(cache_sequence(self.home), NEWER)

    def test_the_python_route_still_refuses_what_controlcli_refuses(self):
        result = self.probe(b'{"format": "codex-auto-resume-compat/9"}')
        self.assertEqual(result["answer"], "refused unknown_format")
        self.assertIsNone(cache_sequence(self.home))
