"""Installer regressions tested against the real Rust core
and the proof core.

* in a Rust installation (the real core at app\\bin, car-legacy at runtime\\, the host stood in at app\\bin by
  car-platform's dev-only `standin_host` example, which takes the watcher mutex by car-platform's own rule), the
  Dashboard's Start watcher - `codex-auto-resume.exe bridge --home H start-watcher`, what the window and the MCP tool
  ask - starts the host and answers as v0.6.26's controlcli answers on a v0.6.26 home whose watcher-launcher.py takes
  that version's mutex; with no watcher at all, both refuse alike.
* the host the core starts holds none of its caller's pipes: a Python caller reading the core's two streams, and
  Windows PowerShell 5.1's `& $Core ... | ForEach-Object` (install.ps1's Invoke-Setup), return when the core ends,
  not when the host does.

* The proof core - the real codex-auto-resume.exe built with car-platform's `proof-registry`
  feature into src/rust/target/proofreg, whose registry is the scratch hive CAR_PROOF_REGISTRY_HIVE names and never HKCU
  or HKLM - runs `setup` under src/setup/rust/install.ps1 as the release stages it (test_rust_install's stage and
  stand-ins, the stub core replaced by the proof core): the install returns while the watcher runs, the watcher it
  starts has no progress-lines request, and the sign-in value setup writes is the one the bridge's `startup` writes.

Scratch homes, profiles and Codex homes only (the environment's USERPROFILE, LOCALAPPDATA, APPDATA, TEMP and
CODEX_HOME are the scratch's); CAR_NO_REAL_ENGINE=1 and the engine's path nowhere (refguard); no registry is read or
written by these commands; nothing shows a window; the stand-ins end by themselves.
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

ROOT = Path(__file__).resolve().parents[1]
for _folder in (ROOT / "tests", ROOT / "scripts" / "build"):
    if str(_folder) not in sys.path:
        sys.path.insert(0, str(_folder))

import ref26  # noqa: E402
from rustdiff import refguard, refpython  # noqa: E402

REFERENCE = "v0.6.26"
RELEASE = ROOT / "src" / "rust" / "target" / "release"
CORE = RELEASE / "codex-auto-resume.exe"
STANDIN = RELEASE / "examples" / "standin_host.exe"
# The link handler's windowless program, and a console stand-in for the core it starts (dev-only, never shipped).
LINK = RELEASE / "codex-auto-resume-link.exe"
STANDIN_CONSOLE = RELEASE / "examples" / "standin_console.exe"
# The proof core (car-platform's proof-registry feature), in a target folder of its own.
PROOF = ROOT / "src" / "rust" / "target" / "proofreg" / "release" / "codex-auto-resume.exe"
PROOF_BUILD = ("CAR_PROOF_REGISTRY_BUILD=1 cargo build --release --locked -p car-bin --bin codex-auto-resume "
               "--features car-platform/proof-registry --target-dir target/proofreg (in src/rust/)")
MARK = b"car-proof-registry-build"
RUN_KEY = r"Software\Microsoft\Windows\CurrentVersion\Run"
PROTOCOL_COMMAND_KEY = r"Software\Classes\codex-auto-resume\shell\open\command"
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
POWERSHELL = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32" / "WindowsPowerShell" / "v1.0" / "powershell.exe"
# How long a stand-in watcher stays unless asked to stop: far longer than a start takes, so a caller held by it is seen
# even on a loaded PC. Each scratch asks its stand-ins to stop (the real core's `stop`) when its test ends.
STAYS = 90
# The most a call that does not wait for the watcher may take here.
QUICK = 30


def missing_build() -> str | None:
    for path in (CORE, RELEASE / "python.exe", RELEASE / "pythonw.exe", STANDIN, LINK, STANDIN_CONSOLE):
        if not path.is_file():
            return ("not built: %s (cargo build --release --locked, and --example standin_host --example "
                    "standin_console -p car-platform, in src/rust/)" % path)
    if not POWERSHELL.is_file():
        return "no Windows PowerShell"
    return None


class Scratch:
    """One scratch PC: a profile, the other per-user folders, a Codex home."""

    def __init__(self, test: unittest.TestCase, name: str):
        # Its long name: what the programs say and are started with, where a CI runner's TEMP is given in 8.3 form.
        self.folder = Path(tempfile.mkdtemp(prefix="car-v0627-instfix-%s-" % name)).resolve()
        test.addCleanup(self.clean)
        self.profile = self.folder / "profile"
        self.home = self.profile / ".codex-auto-resume"
        for each in ("profile", "local", "temp", "codex"):
            (self.folder / each).mkdir(parents=True, exist_ok=True)
        self.log = self.folder / "standin.log"
        self.pids: list[int] = []

    def env(self, **extra) -> dict:
        environment = {name: value for name, value in os.environ.items()
                       if not name.upper().startswith(("PYTHON", "CODEX_", "CAR_"))}
        environment.update({
            "USERPROFILE": str(self.profile), "LOCALAPPDATA": str(self.folder / "local"),
            "APPDATA": str(self.folder / "local"), "TEMP": str(self.folder / "temp"), "TMP": str(self.folder / "temp"),
            "CODEX_HOME": str(self.folder / "codex"), "CAR_NO_REAL_ENGINE": "1",
            "CAR_STANDIN_LOG": str(self.log), "CAR_STANDIN_LIFETIME": str(STAYS)})
        environment = refguard.environment(environment)
        environment.update(extra)
        return environment

    def rust_home(self, host: bool = True) -> Path:
        """A Rust installation as rust_release.py lays it and setup leaves it: the core and the host at app\\bin,
        car-legacy's two programs at runtime\\, nothing of Python."""
        (self.home / "app" / "bin").mkdir(parents=True)
        shutil.copyfile(CORE, self.home / "app" / "bin" / "codex-auto-resume.exe")
        if host:
            shutil.copyfile(STANDIN, self.home / "app" / "bin" / "CodexAutoResume.exe")
        (self.home / "runtime").mkdir()
        for name in ("python.exe", "pythonw.exe"):
            shutil.copyfile(RELEASE / name, self.home / "runtime" / name)
        return self.home / "app" / "bin" / "codex-auto-resume.exe"

    def starts(self) -> list:
        if not self.log.is_file():
            return []
        records = [json.loads(line) for line in self.log.read_text(encoding="utf-8").splitlines() if line.strip()]
        self.pids.extend(record["pid"] for record in records if record["pid"] not in self.pids)
        return records

    def clean(self) -> None:
        """Every stand-in this scratch started has ended before the folder goes: asked by the real core's `stop`
        (the stand-in waits on its stop event), else by its own clock."""
        self.starts()
        core = self.home / "app" / "bin" / "codex-auto-resume.exe"
        if self.pids and core.is_file():
            try:
                run([core, "stop"], self.env(), self.folder, timeout=120)
            except subprocess.TimeoutExpired:
                pass
        deadline = time.monotonic() + STAYS + 15
        for pid in self.pids:
            while time.monotonic() < deadline and pid_alive(pid):
                time.sleep(0.25)
        shutil.rmtree(self.folder, ignore_errors=True)


def pid_alive(pid: int) -> bool:
    import ctypes
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.OpenProcess.restype = ctypes.c_void_p
    handle = kernel.OpenProcess(0x00100000, False, pid)  # SYNCHRONIZE
    if not handle:
        return False
    try:
        return kernel.WaitForSingleObject(ctypes.c_void_p(handle), 0) == 0x102  # WAIT_TIMEOUT
    finally:
        kernel.CloseHandle(ctypes.c_void_p(handle))


def run(argv: list, env: dict, cwd: Path, timeout: float = 180) -> tuple:
    done = subprocess.run([str(each) for each in argv], env=env, cwd=str(cwd), capture_output=True,
                          stdin=subprocess.DEVNULL, creationflags=NO_WINDOW, timeout=timeout)
    return done.returncode, done.stdout.decode("utf-8", "replace"), done.stderr.decode("utf-8", "replace")


def tag_source() -> Path:
    return ref26.published(optional=True) / "src"


def tag_bridge(scratch: Scratch, home: Path, *words: str) -> tuple:
    """v0.6.26's controlcli on the bundled 3.14.10, as the Dashboard asks it."""
    source = tag_source()
    code = "import sys\nfrom codex_auto_resume.controlcli import main\nsys.exit(main(sys.argv[1:]))\n"
    return run(refpython.command(code, "--home", str(home), *words, paths=[source]),
               scratch.env(PYTHONPATH=str(source)), home)


def tag_launcher(home: Path, seconds: int) -> None:
    """A v0.6.26 home's watcher-launcher.py stand-in: it takes that version's watcher mutex for this home (the tag's
    win/sync.py and config.Paths) and stays `seconds`. The bundled runtime ignores PYTHONPATH, so it names the tag's
    source itself."""
    home.mkdir(parents=True, exist_ok=True)
    (home / "watcher-launcher.py").write_text(
        "import sys, time\n"
        "sys.dont_write_bytecode = True\n"
        "sys.path.insert(0, %r)\n"
        "from pathlib import Path\n"
        "from codex_auto_resume import config\n"
        "from codex_auto_resume.win import sync\n"
        "state = str(config.Paths(Path(%r)).state_dir)\n"
        "with sync.Mutex(state):\n"
        "    time.sleep(%d)\n" % (str(tag_source()), str(home), seconds), encoding="utf-8")


@unittest.skipUnless(sys.platform == "win32", "Windows only")
class StartWatcherTests(unittest.TestCase):
    """The Dashboard's Start watcher (and the MCP tool, the same `start_watcher`) in a Rust installation."""

    def setUp(self):
        reason = missing_build()
        if reason:
            self.skipTest(reason)

    def test_start_watcher_starts_the_host_and_answers_as_the_tag(self):
        scratch = Scratch(self, "start")
        core = scratch.rust_home()
        code, out, err = run([core, "bridge", "--home", scratch.home, "start-watcher"], scratch.env(), scratch.home)
        rust = json.loads(out)
        # Asked again while it runs: it says so, and starts nothing.
        again = run([core, "bridge", "--home", scratch.home, "start-watcher"], scratch.env(), scratch.home)
        starts = scratch.starts()
        self.assertEqual(len(starts), 1, (out, err, again))
        self.assertEqual(starts[0]["words"], ["--home", str(scratch.home), "run"])
        self.assertTrue(starts[0]["mutex"])
        self.assertEqual(Path(starts[0]["cwd"]), scratch.home)

        reference = Scratch(self, "start-tag")
        tag_launcher(reference.home, 45)
        tag_code, tag_out, tag_err = tag_bridge(reference, reference.home, "start-watcher")
        self.assertEqual(tag_code, 0, tag_err[-2000:])
        tag_again = tag_bridge(reference, reference.home, "start-watcher")
        tag = json.loads(tag_out)
        self.assertEqual(tag, {"ok": True, "result": {"confirmed": True, "state": "running", "reason": None,
                                                      "started": True}})
        self.assertEqual((code, rust), (tag_code, tag), err[-2000:])
        self.assertEqual(json.loads(tag_again[1]), {"ok": True, "result": {
            "started": False, "confirmed": True, "state": "already-running", "reason": "already running"}})
        self.assertEqual((again[0], json.loads(again[1])), (tag_again[0], json.loads(tag_again[1])))

    def test_with_no_watcher_at_all_the_refusal_is_the_tags(self):
        scratch = Scratch(self, "none")
        core = scratch.rust_home(host=False)
        code, out, err = run([core, "bridge", "--home", scratch.home, "start-watcher"], scratch.env(), scratch.home)
        reference = Scratch(self, "none-tag")
        reference.home.mkdir(parents=True)
        tag = tag_bridge(reference, reference.home, "start-watcher")
        self.assertEqual(json.loads(tag[1]), {"ok": False, "error": "the watcher is not installed here",
                                              "error_code": "not_installed"})
        self.assertEqual((code, json.loads(out)), (tag[0], json.loads(tag[1])), err[-2000:])
        self.assertEqual(scratch.starts(), [])


@unittest.skipUnless(sys.platform == "win32", "Windows only")
class CallerPipeTests(unittest.TestCase):
    """The host the core starts inherits none of its caller's pipes."""

    def setUp(self):
        reason = missing_build()
        if reason:
            self.skipTest(reason)

    def test_a_python_caller_reading_both_streams_returns_when_the_core_ends(self):
        scratch = Scratch(self, "python")
        core = scratch.rust_home()
        started = time.monotonic()
        process = subprocess.Popen([str(core), "bridge", "--home", str(scratch.home), "start-watcher"],
                                   env=scratch.env(), cwd=str(scratch.home), stdin=subprocess.DEVNULL,
                                   stdout=subprocess.PIPE, stderr=subprocess.PIPE, creationflags=NO_WINDOW)
        out, _ = process.communicate(timeout=STAYS + 30)
        took = time.monotonic() - started
        self.assertEqual(process.returncode, 0)
        self.assertTrue(json.loads(out)["result"]["started"])
        self.assertEqual(len(scratch.starts()), 1)
        self.assertLess(took, QUICK, "the caller's pipes stayed open %.1f s: the host held them" % took)
        self.assertTrue(pid_alive(scratch.starts()[0]["pid"]), "the host still runs")

    def test_powershell_piping_the_core_into_foreach_returns_when_the_core_ends(self):
        scratch = Scratch(self, "powershell")
        core = scratch.rust_home()
        script = ("Set-StrictMode -Version 2.0; $ErrorActionPreference = 'Continue'; "
                  "$lines = New-Object System.Collections.Generic.List[string]; "
                  "$clock = [Diagnostics.Stopwatch]::StartNew(); "
                  "& '%s' bridge --home '%s' start-watcher | ForEach-Object { $lines.Add([string]$_) }; "
                  "$code = $LASTEXITCODE; Write-Output ('lines=' + $lines.Count); "
                  "Write-Output ('call=' + $clock.Elapsed.TotalSeconds); exit $code"
                  % (str(core).replace("'", "''"), str(scratch.home).replace("'", "''")))
        started = time.monotonic()
        done = subprocess.run([str(POWERSHELL), "-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy",
                               "Bypass", "-Command", script], env=scratch.env(), cwd=str(scratch.folder),
                              capture_output=True, stdin=subprocess.DEVNULL, creationflags=NO_WINDOW,
                              timeout=STAYS + 60)
        took = time.monotonic() - started
        self.assertEqual(done.returncode, 0, done.stderr.decode("utf-8", "replace")[-2000:])
        self.assertIn(b"lines=1", done.stdout)
        self.assertEqual(len(scratch.starts()), 1)
        self.assertLess(took, QUICK, "PowerShell returned after %.1f s (%s): the host held its pipe"
                        % (took, done.stdout.decode("utf-8", "replace").strip()))


def subsystem(path: Path) -> int:
    """The PE image's subsystem: 2 a Windows (GUI) program, 3 a console one."""
    data = path.read_bytes()
    header = int.from_bytes(data[0x3C:0x40], "little")
    return int.from_bytes(data[header + 0x5C:header + 0x5E], "little")


@unittest.skipUnless(sys.platform == "win32", "Windows only")
class LinkHandlerTests(unittest.TestCase):
    """Note 3: the notification button's handler is a windowless program that starts the core with no window."""

    def setUp(self):
        reason = missing_build()
        if reason:
            self.skipTest(reason)

    def test_the_link_program_is_a_windows_program_and_the_core_a_console_one(self):
        self.assertEqual(subsystem(LINK), 2)
        self.assertEqual(subsystem(CORE), 3)
        self.assertEqual(subsystem(STANDIN_CONSOLE), 3)

    def test_the_link_program_starts_the_core_beside_it_with_no_window_and_hands_back_its_code(self):
        scratch = Scratch(self, "link")
        bin_folder = scratch.home / "app" / "bin"
        bin_folder.mkdir(parents=True)
        shutil.copyfile(LINK, bin_folder / "codex-auto-resume-link.exe")
        shutil.copyfile(STANDIN_CONSOLE, bin_folder / "codex-auto-resume.exe")
        words = ["--home", str(scratch.home), "activate", "codex-auto-resume://open?x=1"]
        # Started plainly, as the shell starts a handler: no flags of ours (a Windows program shows nothing itself).
        done = subprocess.run([str(bin_folder / "codex-auto-resume-link.exe"), *words], env=scratch.env(),
                              cwd=str(scratch.folder), capture_output=True, stdin=subprocess.DEVNULL, timeout=120)
        self.assertEqual(done.returncode, 7, "the core's code comes back")
        records = [json.loads(line) for line in scratch.log.read_text(encoding="utf-8").splitlines()]
        self.assertEqual(len(records), 1)
        self.assertEqual(records[0]["words"], words)
        self.assertFalse(records[0]["visible"], "the core's console window would be on the screen")
        # With no core beside it, nothing is started and it ends with 1.
        (bin_folder / "codex-auto-resume.exe").unlink()
        gone = subprocess.run([str(bin_folder / "codex-auto-resume-link.exe"), *words], env=scratch.env(),
                              cwd=str(scratch.folder), capture_output=True, stdin=subprocess.DEVNULL, timeout=120)
        self.assertEqual(gone.returncode, 1)


@unittest.skipUnless(sys.platform == "win32", "Windows only")
class HomeFallbackTests(unittest.TestCase):
    """Note 1: with USERPROFILE unset, the home is under HOMEDRIVE + HOMEPATH, as `str(Path.home())` says."""

    def setUp(self):
        reason = missing_build()
        if reason:
            self.skipTest(reason)

    def test_verify_home_names_the_same_home_as_the_tag(self):
        scratch = Scratch(self, "homepath")
        installation = scratch.folder / "installation"
        shutil.copytree(tag_source(), installation / "src", ignore=shutil.ignore_patterns("__pycache__"))
        scripts = installation / "scripts"
        scripts.mkdir()
        (scripts / "plugin_setup.py").write_bytes(subprocess.run(
            ["git", "-C", str(ROOT), "show", REFERENCE + ":scripts/plugin_setup.py"], capture_output=True, check=True,
            creationflags=NO_WINDOW).stdout)
        homepath, cwd = scratch.folder / "homepath", scratch.folder / "cwd"
        homepath.mkdir()
        cwd.mkdir()
        drive, rest = os.path.splitdrive(str(homepath))
        for profile in (None, ""):
            env = scratch.env(HOMEDRIVE=drive, HOMEPATH=rest)
            if profile is None:
                env.pop("USERPROFILE")
            else:
                env["USERPROFILE"] = profile
            tag = run([refpython.interpreter(), "-I", "-B", "-X", "utf8", scripts / "plugin_setup.py", "verify-home"], env,
                      cwd)
            rust = run([CORE, "verify-home"], env, cwd)
            self.assertEqual(rust[:2], tag[:2], (profile, rust, tag))
            if profile is None:
                self.assertIn(str(homepath / ".codex-auto-resume"), tag[1])


def uninstall_on_nothing(folder: Path, text: str) -> str:
    """An installer's -Uninstall (test_rust_install's stand-ins, StrictMode 2.0) on a home with no program: what it
    prints."""
    import test_rust_install
    root = folder / "root"
    (root / "install").mkdir(parents=True)
    script = root / "install" / "install.ps1"
    script.write_bytes(test_rust_install.compose(text, "Local\\car-instfix-test-install-lock").encode("utf-8-sig"))
    profile = folder / "profile"
    home = profile / ".codex-auto-resume"
    home.mkdir(parents=True)
    registry = folder / "registry.json"
    registry.write_text('{"run": null, "protocol": null, "entries": {}}', encoding="utf-8")
    env = {name: value for name, value in os.environ.items() if not name.upper().startswith(("CODEX_", "CAR_", "PYTHON"))}
    for name in ("USERPROFILE", "LOCALAPPDATA", "APPDATA", "TEMP", "TMP", "CODEX_HOME"):
        env[name] = str(profile)
    env.update({"CODEX_AUTO_RESUME_PLUGIN_HOME": str(home), "CAR_DOUBLE_REGISTRY": str(registry)})
    done = subprocess.run([str(POWERSHELL), "-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
                           "-Command", "Set-StrictMode -Version 2.0; & '%s' -Uninstall -Silent; exit $LASTEXITCODE"
                           % str(script).replace("'", "''")], capture_output=True, env=env, cwd=str(root),
                          creationflags=NO_WINDOW, stdin=subprocess.DEVNULL, timeout=300)
    return "%d\n%s" % (done.returncode, done.stdout.decode("utf-8", "replace").replace("\r\n", "\n").strip())


@unittest.skipUnless(sys.platform == "win32", "Windows only")
class UninstallWordsTests(unittest.TestCase):
    """Note 2: the uninstaller's refusals are v0.6.26's words."""

    TAG_WORDS = ("No installed runtime found here, so nothing can be verified or removed.",
                 "The installed runtime was kept so this uninstall can be retried.")

    def test_each_uninstall_sentence_is_the_tags(self):
        rust = (ROOT / "src" / "setup" / "rust" / "install.ps1").read_text(encoding="utf-8-sig")
        tag = subprocess.run(["git", "-C", str(ROOT), "show", REFERENCE + ":build/install/install.ps1"],
                             capture_output=True, check=True, creationflags=NO_WINDOW).stdout.decode("utf-8-sig")
        for sentence in self.TAG_WORDS:
            self.assertIn(sentence, tag)
            self.assertIn(sentence, rust)
        # The archive can unregister a copy whose installed trees are both aside.
        skipped = "No installed runtime found; skipping watcher removal."
        self.assertIn(skipped, tag)
        self.assertNotIn(skipped, rust)
        self.assertIn("Invoke-Setup $setupArgs -Program $verifier", rust)
        for changed in ("No installed program found", "The installed program was kept"):
            self.assertNotIn(changed, rust)

    def test_an_uninstall_with_nothing_installed_says_what_the_tags_says(self):
        if not POWERSHELL.is_file():
            self.skipTest("no Windows PowerShell")
        folder = Path(tempfile.mkdtemp(prefix="car-v0627-instfix-uninstall-"))
        self.addCleanup(shutil.rmtree, folder, True)
        rust = uninstall_on_nothing(folder / "rust", (ROOT / "src" / "setup" / "rust" / "install.ps1").read_bytes()
                                    .decode("utf-8-sig"))
        tag = uninstall_on_nothing(folder / "tag", subprocess.run(
            ["git", "-C", str(ROOT), "show", REFERENCE + ":build/install/install.ps1"], capture_output=True,
            check=True, creationflags=NO_WINDOW).stdout.decode("utf-8-sig"))
        self.assertTrue(rust.startswith("1\n"), rust)
        refusal = [line for line in tag.splitlines() if "No installed runtime found here" in line]
        self.assertEqual(len(refusal), 1, tag)
        self.assertIn(refusal[0], rust.splitlines())
        self.assertEqual(rust.split("\n")[0], tag.split("\n")[0])


def hive_value(hive: Path, subkey: str, name: str | None) -> str | None:
    """A REG_SZ value of the scratch hive, read as the proof core wrote it (RegLoadAppKey; never HKCU or HKLM). None
    where it is not there. No core may run meanwhile: an application hive is loaded by one process at a time."""
    import ctypes
    from ctypes import wintypes
    advapi = ctypes.WinDLL("advapi32")
    advapi.RegLoadAppKeyW.argtypes = [wintypes.LPCWSTR, ctypes.POINTER(ctypes.c_void_p), wintypes.DWORD,
                                      wintypes.DWORD, wintypes.DWORD]
    advapi.RegGetValueW.argtypes = [ctypes.c_void_p, wintypes.LPCWSTR, wintypes.LPCWSTR, wintypes.DWORD,
                                    ctypes.c_void_p, ctypes.c_void_p, ctypes.POINTER(wintypes.DWORD)]
    advapi.RegCloseKey.argtypes = [ctypes.c_void_p]
    key = ctypes.c_void_p()
    code = advapi.RegLoadAppKeyW(str(hive), ctypes.byref(key), 0x20019, 0, 0)
    if code:
        raise OSError("the hive did not load: %d" % code)
    try:
        size = wintypes.DWORD(0)
        code = advapi.RegGetValueW(key, subkey, name, 0x2, None, None, ctypes.byref(size))
        if code == 2:
            return None
        if code:
            raise OSError("the value could not be read: %d" % code)
        buffer = ctypes.create_unicode_buffer(size.value // 2 + 1)
        code = advapi.RegGetValueW(key, subkey, name, 0x2, None, buffer, ctypes.byref(size))
        if code:
            raise OSError("the value could not be read: %d" % code)
        return buffer.value
    finally:
        advapi.RegCloseKey(key)


def quoted(*words: str) -> str:
    return " ".join('"%s"' % word for word in words)


@unittest.skipUnless(sys.platform == "win32", "Windows only")
class ProofCoreTests(unittest.TestCase):
    """The real core's `setup` and `start_watcher` under the installer, its registry a scratch hive."""

    def setUp(self):
        reason = missing_build()
        if reason:
            self.skipTest(reason)
        if not PROOF.is_file():
            self.skipTest("not built: %s (%s)" % (PROOF, PROOF_BUILD))
        import test_rust_install
        reason = test_rust_install.missing_build()
        if reason:
            self.skipTest(reason)
        self.installs = test_rust_install

    def test_the_proof_core_is_marked_and_the_release_core_is_not(self):
        self.assertIn(MARK, PROOF.read_bytes())
        self.assertNotIn(MARK, CORE.read_bytes())
        # With no hive named, the proof core's registry refuses every call: `startup` cannot write, and nothing
        # reached HKCU (whose value, if any, is never read here).
        scratch = Scratch(self, "nohive")
        scratch.rust_home()
        shutil.copyfile(PROOF, scratch.home / "app" / "bin" / "codex-auto-resume.exe")
        code, out, _ = run([scratch.home / "app" / "bin" / "codex-auto-resume.exe", "bridge", "--home", scratch.home,
                            "startup", '{"enabled": true}'], scratch.env(), scratch.home)
        self.assertEqual(code, 1, out)
        self.assertFalse(json.loads(out)["ok"])

    def test_install_ps1_runs_the_real_setup_and_returns_while_the_watcher_runs(self):
        scratch = Scratch(self, "install")
        installs = self.installs
        machine = installs.Scratch(scratch.folder / "pc")
        self.assertEqual(machine.home, machine.home.resolve())
        stage = installs.rust_stage(scratch.folder / "stage", "standard", machine.lock)
        bin_folder = stage / "payload" / "app" / "bin"
        shutil.copyfile(PROOF, bin_folder / "codex-auto-resume.exe")
        shutil.copyfile(STANDIN, bin_folder / "CodexAutoResume.exe")
        # The link handler's windowless program, where the release is to ship it (rust_release.py's
        # EDITION_BINARIES includes it).
        shutil.copyfile(LINK, bin_folder / "codex-auto-resume-link.exe")
        hive = scratch.folder / "registry.hive"
        log = scratch.folder / "standin.log"
        # The stand-ins are the scratch's own: its clean-up stops them through the installed core.
        scratch.home, scratch.profile, scratch.log = machine.home, machine.profile, log
        extra = {"CAR_PROOF_REGISTRY_HIVE": str(hive), "CAR_STANDIN_LOG": str(log),
                 "CAR_STANDIN_LIFETIME": str(STAYS * 3), "CAR_NO_REAL_ENGINE": "1",
                 refguard.ENGINE_VARIABLE: refguard.NO_CODEX,
                 # The lane's guard refuses every start of ours; here the one started is the stand-in, which is the proof.
                 "CAR_NO_REAL_LAUNCH": "",
                 # The setup window's request: install.ps1 hands it to setup alone.
                 "CODEX_AUTO_RESUME_PROGRESS_LINES": "1"}
        started = time.monotonic()
        done = machine.install(stage, **extra)
        took = time.monotonic() - started
        said = (done.stdout or "") + (done.stderr or "")
        self.assertEqual(done.returncode, 0, said[-4000:])
        starts = scratch.starts()
        self.assertEqual(len(starts), 1, said[-3000:])
        self.assertEqual(starts[0]["words"], ["--home", str(machine.home), "run"])
        self.assertTrue(starts[0]["mutex"])
        # The watcher never gets the setup window's request; setup itself did (its lines were counted).
        self.assertIsNone(starts[0]["progress_lines"])
        self.assertTrue(pid_alive(starts[0]["pid"]), "the watcher still runs")
        # Under the installer: it returned long before the watcher would have let its pipe go.
        self.assertLess(took, STAYS * 2, "install.ps1 returned after %.1f s" % took)
        # What setup registered, in the scratch hive: the Rust installation's own values.
        home = str(machine.home)
        core = str(machine.home / "app" / "bin" / "codex-auto-resume.exe")
        link = str(machine.home / "app" / "bin" / "codex-auto-resume-link.exe")
        host = str(machine.home / "app" / "bin" / "CodexAutoResume.exe")
        self._stop(scratch)
        run_value = hive_value(hive, RUN_KEY, "CodexAutoResume")
        self.assertEqual(run_value, quoted(host, "--home", home, "run"))
        # Note 3: the link handler is the windowless program, never the console core.
        self.assertEqual(hive_value(hive, PROTOCOL_COMMAND_KEY, None),
                         quoted(link, "--home", home, "activate") + ' "%1"')
        # The Dashboard's Start at sign-in, off and on again, writes the value setup wrote.
        env = machine.env(**extra)
        for enabled in ("false", "true"):
            code, out, err = run([core, "bridge", "--home", home, "startup", '{"enabled": %s}' % enabled], env,
                                 machine.home)
            self.assertEqual((code, json.loads(out)), (0, {"ok": True, "startup_enabled": enabled == "true"}),
                             err[-2000:])
            if enabled == "false":
                self.assertIsNone(hive_value(hive, RUN_KEY, "CodexAutoResume"))
        self.assertEqual(hive_value(hive, RUN_KEY, "CodexAutoResume"), run_value)

    def _stop(self, scratch: Scratch) -> None:
        """The watcher asked to stop by the installed core, and ended, before the hive is read."""
        core = scratch.home / "app" / "bin" / "codex-auto-resume.exe"
        run([core, "stop"], scratch.env(), scratch.folder, timeout=120)
        for record in scratch.starts():
            deadline = time.monotonic() + 30
            while time.monotonic() < deadline and pid_alive(record["pid"]):
                time.sleep(0.25)


if __name__ == "__main__":
    unittest.main()
