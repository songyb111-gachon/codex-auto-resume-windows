"""Seat covinst: the install / update / uninstall code no diff reached (COVERAGE-unreached.md, T3), against v0.6.26.

Each class runs v0.6.26 and the Rust port on the same scratch machine and compares everything a person would see of
it: exit code, standard output and error, the registry values left, the shortcuts written, the files under the home.

* RegistrationsDiff - the real core's command line where it writes the machine: `install` (with and without
  `--startup`, an icon, a settings window, over a foreign link handler, twice), `uninstall` (after an install, over a
  foreign sign-in value, another installation's notification identity, an Apps entry with its kept uninstaller, with
  the installer's keep-entry word, `--keep-state`), and plugin_setup's `remove-entry`, `desktop-shortcut make|remove`
  (ours, another's, no Desktop folder), `uninstall` and `downgrade-state --stop-watcher`. The Rust side is the proof
  core (car-platform's `proof-registry` feature: its registry is the scratch hive CAR_PROOF_REGISTRY_HIVE names, never
  HKCU or HKLM) - so car-bin's SystemOutside (seam.rs), car-platform's startup / shortcut / addremove writers and
  SystemHost run as on a real machine; the reference is the tag's `cli.main` / `plugin_setup.main` with its `winreg`
  replaced by platform_registry_diffs' recorder, seeded alike, and the Rust programs' own command lines in place of
  the Python launcher's (PLAN 6.4, as cliworld.HOOK has them). Both run on the SAME scratch folders, one after the
  other, with APPDATA (the Start menu) and CODEX_AUTO_RESUME_DESKTOP (the Desktop) in them; the shortcuts are written
  by Windows PowerShell on both sides and read back through the shell (target, arguments, folder, icon, description,
  AppUserModel.ID).
* LaunchersDiff - the MCP launcher (the tag's gui/McpLauncher.cs, compiled here, against car-bin's
  codex-auto-resume-mcp.exe) and the Stop hook launcher (gui/HookLauncher.cs against car-adv-bin's
  codex-auto-resume-hook.exe) over a stand-in core (StandIn below, compiled here, at the program each side starts):
  echo, exit codes, a megabyte each way with the error stream full meanwhile, a child that never reads its input, a
  child that is slow to end, a grandchild holding the output open past the two-second join, a child past the hook's
  bound, an empty input, nothing installed. Equal: exit code, stdout, stderr, and what the child was given (its input
  bytes and working folder) - car-bin launcher.rs `pump`, `relay`, `join_within`, car-adv-bin hook_launcher.rs `run`.
* KeptUninstallerDiff - `addremove.remove_kept` over 9 homes (plain, the script missing, the folder a junction, the
  script a symbolic link, another file beside it, read-only, a folder named like the script, ...) and `powershell()`
  / `uninstall_command` with SystemRoot and windir set, empty and missing (car-platform addremove.rs `remove_kept`,
  the closures in `powershell`).
* HandoverDiff - win/handover.py `ask` against car-platform handover.rs `ask` on a message-only window of the test's
  own (never shown) that answers TAKEN, 0 or another number, records what it was sent (mark, length, bytes), for 14
  request texts; and `hand_over` under the launch guard.
* AccountDiff - win/acl.py `_account` against car-platform acl.rs `account` for this machine's own identifiers (the
  account's, its well-known relatives, groups, unknown and malformed ones), compared without being printed.

Never the real install, the real CODEX_HOME, HKCU or HKLM, the real Start menu or Desktop, a real Codex; every Rust
process has every CAR_NO_REAL_* guard. Run by run.py (`-k diffs_covinst`); `rediff_covinst.py` reruns it with the
families sharing its files.
"""
from __future__ import annotations

import ctypes
from ctypes import wintypes
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import stat
import subprocess
import sys
import tempfile
import threading
import time
import unittest
import winreg

from rustdiff import advref, core, diffs, gen_cli, reference
from rustdiff.platform_diffs import Probe
from rustdiff.platform_registry_diffs import FAKE

ROOT = Path(__file__).resolve().parents[2]
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
CSC = Path(os.environ.get("WINDIR", r"C:\Windows")) / "Microsoft.NET" / "Framework64" / "v4.0.30319" / "csc.exe"
POWERSHELL = Path(os.environ.get("SYSTEMROOT", r"C:\Windows")) / "System32" / "WindowsPowerShell" / "v1.0" / "powershell.exe"
RECORD: list = []
# Every guard a Rust process of this family runs under (the brief's list); the file ones record into the case's folder.
GUARD_FLAGS = ("ENGINE", "PROCESSES", "SECRETS", "NETWORK", "IPC")
RUN_KEY = r"Software\Microsoft\Windows\CurrentVersion\Run"
PROTOCOL_COMMAND = r"Software\Classes\codex-auto-resume\shell\open\command"
AUMID_KEY = r"Software\Classes\AppUserModelId\CodexAutoResume.Watcher"
UNINSTALL_KEY = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\CodexAutoResume"
SHORTCUT_NAME = "Codex Auto Resume.lnk"


def guarded(folder: Path, env: dict) -> dict:
    """`env` with every CAR_NO_REAL_* guard, the engine's path nowhere, and the record files in `folder`."""
    out = dict(env)
    for name in GUARD_FLAGS:
        out["CAR_NO_REAL_" + name] = "1"
    out["CAR_NO_REAL_LAUNCH"] = str(folder / "launches.txt")
    out["CAR_NO_REAL_POWER"] = str(folder / "power.txt")
    out["CAR_NO_POWER_ACTION"] = "1"
    out["CAR_NO_REAL_TOAST"] = str(folder / "toasts.txt")
    out["CAR_NO_REAL_REGISTRY"] = str(folder / "private-hives")
    out["CODEX_AUTO_RESUME_CODEX_EXE"] = str(folder / "no-codex-here" / "codex.exe")
    return out


def scratch_folder(test: unittest.TestCase, name: str) -> Path:
    """A long-named scratch folder (never an 8.3 TEMP spelling: both sides print the paths they were given)."""
    folder = Path(tempfile.mkdtemp(prefix="car-v0627-covinst-%s-" % name)).resolve()
    test.addCleanup(shutil.rmtree, folder, True)
    return folder


# ------------------------------------------------------------------------------------------------ the scratch hive

_ADVAPI = ctypes.WinDLL("advapi32")
_ADVAPI.RegLoadAppKeyW.argtypes = [wintypes.LPCWSTR, ctypes.POINTER(ctypes.c_void_p), wintypes.DWORD, wintypes.DWORD,
                                   wintypes.DWORD]
_ADVAPI.RegCloseKey.argtypes = [ctypes.c_void_p]
KEY_ALL_ACCESS = 0xF003F


class Hive:
    """A scratch application hive (RegLoadAppKey): loaded by this process only while a `with` holds it - the proof
    core loads it itself, one process at a time. Never HKCU or HKLM."""

    def __init__(self, path: Path):
        self.path = path
        self.key = None

    def __enter__(self):
        key = ctypes.c_void_p()
        code = _ADVAPI.RegLoadAppKeyW(str(self.path), ctypes.byref(key), KEY_ALL_ACCESS, 0, 0)
        if code:
            raise OSError("the scratch hive did not load: %d" % code)
        self.key = key.value
        return self

    def __exit__(self, *_exc):
        _ADVAPI.RegCloseKey(ctypes.c_void_p(self.key))
        self.key = None

    def seed(self, store: dict) -> None:
        """Every key and value of a recorder store (`root|path`: {name: [value, kind]}); both roots are the hive's."""
        for slot in sorted(store):
            path = slot.split("|", 1)[1]
            with winreg.CreateKeyEx(self.key, path, 0, winreg.KEY_ALL_ACCESS) as key:
                for name, (value, kind) in store[slot].items():
                    winreg.SetValueEx(key, name, 0, kind, value)

    def dump(self) -> dict:
        """The hive as a recorder store: every key under its root (named `HKCU|path`), each with its values."""
        out: dict = {}

        def walk(handle, path):
            index = 0
            values = {}
            while True:
                try:
                    name, value, kind = winreg.EnumValue(handle, index)
                except OSError:
                    break
                values[name] = [value, kind]
                index += 1
            if path:
                out["HKCU|" + path] = values
            index = 0
            names = []
            while True:
                try:
                    names.append(winreg.EnumKey(handle, index))
                except OSError:
                    break
                index += 1
            for name in names:
                child = name if not path else path + "\\" + name
                with winreg.OpenKey(handle, name, 0, winreg.KEY_READ) as sub:
                    walk(sub, child)

        walk(self.key, "")
        return out


def hive_store(path: Path) -> dict:
    with Hive(path) as hive:
        return hive.dump()


def normal_store(store: dict) -> dict:
    """A recorder store as compared: HKLM's keys are the hive's root too (the proof core has one hive for both)."""
    out = {}
    for slot, values in store.items():
        root, path = slot.split("|", 1)
        out["HKCU|" + path] = {name: list(value) for name, value in values.items()}
    return out


# ------------------------------------------------------------------------------------------------ shortcuts, read back

READ_LINKS = r'''
$ErrorActionPreference = 'Stop'
$shell = New-Object -ComObject WScript.Shell
$app = New-Object -ComObject Shell.Application
$out = @()
foreach ($path in ($env:COVINST_LINKS -split "`n")) {
    if (-not $path) { continue }
    $link = $shell.CreateShortcut($path)
    $item = $app.Namespace((Split-Path -Parent $path)).ParseName((Split-Path -Leaf $path))
    $out += [ordered]@{ path = $path; target = $link.TargetPath; arguments = $link.Arguments;
                        folder = $link.WorkingDirectory; icon = $link.IconLocation; description = $link.Description;
                        aumid = [string]$item.ExtendedProperty('System.AppUserModel.ID') }
}
ConvertTo-Json -InputObject @($out) -Depth 3 -Compress
'''


def read_links(paths: list) -> list:
    """What the shell reads of each .lnk: target, arguments, working folder, icon, description, AppUserModel.ID."""
    if not paths:
        return []
    env = dict(os.environ, COVINST_LINKS="\n".join(str(each) for each in paths))
    done = subprocess.run([str(POWERSHELL), "-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
                           "-Command", READ_LINKS], capture_output=True, env=env, creationflags=NO_WINDOW,
                          stdin=subprocess.DEVNULL, timeout=120)
    if done.returncode != 0:
        raise AssertionError("the shortcuts could not be read: %s" % done.stderr.decode("utf-8", "replace")[-800:])
    text = done.stdout.decode("utf-8", "replace").strip()
    return json.loads(text) if text else []


# ------------------------------------------------------------------------------------------------ RegistrationsDiff

# The tag's command line and plugin_setup.py over the recorder (platform_registry_diffs.FAKE), seeded with the store
# the case starts from; the Rust programs' own command lines where the reference would name its Python launcher (PLAN
# 6.4: the sign-in value starts the host, the link handler and the Start-menu entry are the core's), as cliworld.HOOK
# has them. Everything else - the shortcuts (Windows PowerShell, into the scratch APPDATA and Desktop), the files, the
# watcher's mutex and stop event of the scratch home - is the tag's own. sys.argv: the request file.
REGISTRATIONS = FAKE + r'''
import importlib.util as _ilu, json, os, sys
from pathlib import Path

request = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
fake = Winreg({"seed": request["seed"]})
from codex_auto_resume import startup as _st
from codex_auto_resume.win import policykeys as _policykeys, userenv as _userenv
_st._winreg = lambda: fake
_policykeys._winreg = lambda: fake
_userenv._winreg = lambda: fake
from codex_auto_resume.commands import install as _install_cmds
from codex_auto_resume import cli as _cli


def _quote_all(argv):
    return " ".join(_st.quote_argument(str(each)) for each in argv)


def _rust_watcher(home):
    home = str(home)
    return _quote_all([os.path.join(home, "app", "bin", "CodexAutoResume.exe"), "--home", home, "run"])


def _rust_protocol(home):
    home = str(home)
    return _quote_all([os.path.join(home, "app", "bin", "codex-auto-resume.exe"), "--home", home, "activate"]) + ' "%1"'


_st.command_line = lambda script, home=None, launcher=None, options=None: _rust_watcher(home)
_st.protocol_command_line = lambda script, home, launcher=None, options=None: _rust_protocol(home)
_st.watcher_python = lambda home=None: Path("pythonw.exe")


def _opens(paths):
    icon = str(paths.icon_file) if paths.icon_file.is_file() else None
    window = paths.home / "CodexAutoResumeSettings.exe"
    if window.is_file():
        return {"target": window, "icon": icon, "description": "Codex Auto Resume Settings"}
    return {"target": paths.home / "app" / "bin" / "codex-auto-resume.exe",
            "arguments": _quote_all(["--home", str(paths.home), "status"]), "icon": icon,
            "description": "Codex Auto Resume"}


_install_cmds._what_the_entry_opens = _opens

spec = _ilu.spec_from_file_location("plugin_setup", request["plugin_setup"])
_plugin_setup = _ilu.module_from_spec(spec)
spec.loader.exec_module(_plugin_setup)
_plugin_setup.watcher_command = _rust_watcher
_plugin_setup.notification_command = _rust_protocol
argv = list(request["argv"])
commands = [name for action in _plugin_setup.build_parser()._actions if hasattr(action, "choices")
            and isinstance(action.choices, dict) for name in action.choices]
code = 1
try:
    code = _plugin_setup.main(argv) if argv and argv[0] in commands else _cli.main(argv)
finally:
    sys.stdout.flush()
    Path(request["result"]).write_text(json.dumps({"store": fake.store()}, ensure_ascii=False), encoding="utf-8")
sys.exit(code)
'''


def proof_core() -> Path:
    named = os.environ.get("CODEX_AR_PROOF_CORE_EXE")
    return Path(named) if named else core.target_dir() / "proofreg" / "release" / "codex-auto-resume.exe"


def build_proof_core() -> None:
    """The proof core (test_rust_instfix's): car-bin's codex-auto-resume.exe with car-platform's proof-registry feature,
    in a target folder of its own, so that no shipped build ever has it."""
    environment = dict(os.environ, CAR_PROOF_REGISTRY_BUILD="1")
    environment.setdefault("CARGO_BUILD_JOBS", "4")
    subprocess.run(["cargo", "build", "--release", "--locked", "-p", "car-bin", "--bin", "codex-auto-resume",
                    "--features", "car-platform/proof-registry", "--target-dir", str(proof_core().parents[1]),
                    "--manifest-path", str(ROOT / "rust" / "Cargo.toml")], env=environment, check=True,
                   creationflags=NO_WINDOW, timeout=3600)


class Machine:
    """One scratch machine for one case: the same folders for both sides, wiped and laid out again between them."""

    FOLDERS = ("profile", "appdata", "local", "temp", "desktop", "codex")

    def __init__(self, folder: Path):
        self.folder = folder
        self.home = folder / "home"
        self.hive = folder / "registry.hive"

    def lay_out(self, files: dict) -> None:
        for each in list(self.folder.iterdir()) if self.folder.is_dir() else []:
            if each.is_dir() and not each.is_symlink():
                shutil.rmtree(each)
            else:
                each.unlink()
        self.folder.mkdir(parents=True, exist_ok=True)
        for name in self.FOLDERS:
            (self.folder / name).mkdir()
        (self.home / "app" / "bin").mkdir(parents=True)
        (self.home / "app" / "src").mkdir()
        shutil.copyfile(proof_core(), self.home / "app" / "bin" / "codex-auto-resume.exe")
        for relative, data in files.items():
            path = self.folder / relative
            if data is None:
                path.mkdir(parents=True, exist_ok=True)
                continue
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)

    def env(self) -> dict:
        environment = reference.scratch_environment(self.folder / "profile")
        environment.update({
            "USERPROFILE": str(self.folder / "profile"), "HOME": str(self.folder / "profile"),
            "APPDATA": str(self.folder / "appdata"), "LOCALAPPDATA": str(self.folder / "local"),
            "TEMP": str(self.folder / "temp"), "TMP": str(self.folder / "temp"),
            "CODEX_HOME": str(self.folder / "codex"), "CODEX_AUTO_RESUME_HOME": str(self.home),
            "CODEX_AUTO_RESUME_PLUGIN_HOME": str(self.home),
            "CODEX_AUTO_RESUME_DESKTOP": str(self.folder / "desktop"), "TZ": "UTC0"})
        for name in [each for each in environment if each.upper().startswith(("CAR_", "PYTHON"))]:
            environment.pop(name)
        environment.pop("CODEX_AUTO_RESUME_KEEP_ENTRY", None)
        return guarded(self.folder, environment)

    def links(self) -> list:
        """Every .lnk in the Start menu folder and on the Desktop, read back through the shell."""
        found = sorted(self.folder.glob("appdata/**/*.lnk")) + sorted(self.folder.glob("desktop/*.lnk"))
        return read_links(found)

    def files(self) -> dict:
        """Every file under the home but the core itself: its bytes (logs without their time stamps; a SQLite
        database by its rows, not its pages, whose layout is each writer's own)."""
        out = {}
        for path in sorted(self.home.rglob("*")):
            relative = path.relative_to(self.folder).as_posix()
            if path.is_dir():
                out[relative + "/"] = None
            elif relative != "home/app/bin/codex-auto-resume.exe":
                data = path.read_bytes()
                if data.startswith(b"SQLite format 3\x00"):
                    out[relative] = sqlite_rows(path)
                    continue
                if path.suffix == ".log":
                    data = b"\n".join(line.split(b" ", 2)[-1] for line in data.splitlines())
                out[relative] = data.decode("utf-8", "replace")
        return out


STAMP = re.compile(r"^\[\d{4}-\d\d-\d\d \d\d:\d\d:\d\d\] ", re.MULTILINE)


def unstamped(text: str) -> str:
    """Console lines without the `[YYYY-MM-DD HH:MM:SS] ` both sides print first (the clock, not the program)."""
    return STAMP.sub("[stamp] ", text)


def sqlite_rows(path: Path) -> list:
    """A database's schema and rows, sorted: what a reader of it gets."""
    connection = sqlite3.connect("file:%s?mode=ro" % path.as_posix(), uri=True)
    try:
        return sorted(connection.iterdump())
    finally:
        connection.close()


class RegistrationsDiff(diffs.Base):
    @classmethod
    def setUpClass(cls):
        super().setUpClass()
        if not proof_core().is_file():
            build_proof_core()
        cls.tree = gen_cli.tree(reference.TAG)

    def reference_side(self, machine: Machine, argv: list, store: dict, extra: dict) -> tuple:
        request = machine.folder.parent / ("%s-request.json" % machine.folder.name)
        result = machine.folder.parent / ("%s-result.json" % machine.folder.name)
        seed = [[slot.split("|", 1)[0], slot.split("|", 1)[1], values] for slot, values in store.items()]
        request.write_text(json.dumps({"seed": seed, "argv": argv, "result": str(result),
                                       "plugin_setup": str(self.tree / "scripts" / "plugin_setup.py")}),
                           encoding="utf-8")
        environment = dict(machine.env(), **extra)
        environment["PYTHONPATH"] = str(self.tree / "src")
        done = subprocess.run(reference.command(REGISTRATIONS, request, paths=[self.tree / "src"]),
                              capture_output=True, env=environment, cwd=str(machine.folder), stdin=subprocess.DEVNULL,
                              creationflags=NO_WINDOW, timeout=600)
        after = json.loads(result.read_text(encoding="utf-8"))["store"] if result.is_file() else None
        for each in (request, result):
            if each.exists():
                each.unlink()
        return done.returncode, done.stdout, done.stderr, after

    def rust_side(self, machine: Machine, argv: list, store: dict, extra: dict) -> tuple:
        if machine.hive.exists():
            machine.hive.unlink()
        with Hive(machine.hive) as hive:
            hive.seed(store)
        environment = dict(machine.env(), **extra)
        environment["CAR_PROOF_REGISTRY_HIVE"] = str(machine.hive)
        done = subprocess.run([str(machine.home / "app" / "bin" / "codex-auto-resume.exe"), *argv], capture_output=True,
                              env=environment, cwd=str(machine.folder), stdin=subprocess.DEVNULL,
                              creationflags=NO_WINDOW, timeout=600)
        return done.returncode, done.stdout, done.stderr, hive_store(machine.hive)

    def case(self, name: str, steps: list, *, files: dict | None = None, seed: dict | None = None,
             extra: dict | None = None) -> None:
        """`steps` (argv lists, `H` standing for the home) run one after the other on each side, the registry carried
        from step to step; after each, everything compared."""
        machine = Machine(self.profile("reg-" + name).resolve() / "machine")
        extra = {key: value.replace("<folder>", str(machine.folder)) for key, value in (extra or {}).items()}
        seen = []
        for side in ("reference", "rust"):
            machine.lay_out(dict(files or {}))
            store = normal_store(seed(machine) if callable(seed) else (seed or {}))
            ran = []
            for step in steps:
                argv = [str(machine.home) if each == "H" else each for each in step]
                runner = self.reference_side if side == "reference" else self.rust_side
                code, out, err, store = runner(machine, argv, store, dict(extra or {}))
                if store is None:
                    self.fail("%s: the reference wrote no result (%r)" % (name, err[-1500:]))
                store = normal_store(store)
                ran.append({"argv": argv, "code": code, "out": unstamped(out.decode("utf-8", "replace")),
                            "err": unstamped(err.decode("utf-8", "replace")), "store": store, "links": machine.links(),
                            "files": machine.files()})
            seen.append(ran)
        for want, got in zip(*seen):
            label = "%s: %s" % (name, " ".join(want["argv"]))
            self.assertEqual(got["out"], want["out"], "%s: stdout differs (reference stderr %r)" % (label, want["err"][-600:]))
            self.assertEqual(got["code"], want["code"], "%s: the exit code differs (reference stderr %r, rust %r)" % (
                label, want["err"][-600:], got["err"][-600:]))
            if "Traceback" not in want["err"]:
                self.assertEqual(got["err"], want["err"], "%s: stderr differs" % label)
            self.assertEqual(got["store"], want["store"], "%s: the registry differs" % label)
            self.assertEqual(got["links"], want["links"], "%s: the shortcuts differ" % label)
            self.assertEqual(sorted(got["files"]), sorted(want["files"]), "%s: the files made differ" % label)
            for relative, data in want["files"].items():
                self.assertEqual(got["files"][relative], data, "%s: %s differs" % (label, relative))
        RECORD.append("covinst registrations %s: %d step(s) equal" % (name, len(steps)))

    # ---------------------------------------------------------------- the cases

    def test_install(self):
        icon = {"home/codex-auto-resume.ico": b"\x00\x00\x01\x00icon"}
        window = {"home/CodexAutoResumeSettings.exe": b"MZ not a program"}
        self.case("plain", [["--home", "H", "install"]])
        self.case("startup", [["--home", "H", "install", "--startup"]])
        self.case("icon-window", [["--home", "H", "install", "--startup"]], files=dict(icon, **window))
        self.case("twice", [["--home", "H", "install", "--startup"], ["--home", "H", "install", "--startup"]],
                  files=icon)
        self.case("foreign-handler", [["--home", "H", "install"]],
                  seed={"HKCU|" + PROTOCOL_COMMAND: {"": [r'"C:\Other\x.exe" "%1"', 1]}})
        self.case("notifications-off", [["--home", "H", "install", "--startup"]],
                  files={"home/config/settings.json": b'{"notifications": false}'})
        self.case("no-start-menu-folder", [["--home", "H", "install"]], files={"appdata/Microsoft": b"a file"})

    def test_uninstall(self):
        icon = {"home/codex-auto-resume.ico": b"\x00\x00\x01\x00icon"}
        kept = {"home/uninstall/install.ps1": b"# kept\r\n"}
        self.case("after-install", [["--home", "H", "install", "--startup"], ["--home", "H", "uninstall"]], files=icon)
        self.case("keep-state", [["--home", "H", "install", "--startup"],
                                 ["--home", "H", "uninstall", "--keep-state", "--keep-logs"]], files=icon)
        self.case("foreign-run", [["--home", "H", "uninstall"]],
                  seed={"HKCU|" + RUN_KEY: {"CodexAutoResume": [r'"C:\other\x.exe" run', 1]}})
        self.case("other-identity", [["--home", "H", "uninstall"]],
                  seed={"HKCU|" + AUMID_KEY: {"DisplayName": ["Codex Auto Resume", 1],
                                              "IconUri": [r"C:\Other\codex-auto-resume.ico", 1]}})
        self.case("identity-no-icon", [["--home", "H", "uninstall"]],
                  seed={"HKCU|" + AUMID_KEY: {"DisplayName": ["Codex Auto Resume", 1]}})
        self.case("apps-entry", [["--home", "H", "uninstall"]], files=kept, seed=apps_entries)
        self.case("apps-entry-kept", [["--home", "H", "uninstall"]], files=kept, seed=apps_entries,
                  extra={"CODEX_AUTO_RESUME_KEEP_ENTRY": "1"})
        self.case("nothing", [["--home", "H", "uninstall"], ["--home", "H", "uninstall"]])

    def test_plugin_setup_commands(self):
        icon = {"home/codex-auto-resume.ico": b"\x00\x00\x01\x00icon"}
        kept = {"home/uninstall/install.ps1": b"# kept\r\n"}
        self.case("remove-entry", [["remove-entry"], ["remove-entry"]], files=kept, seed=apps_entries)
        self.case("remove-entry-kept-only", [["remove-entry"]], files=kept)
        self.case("remove-entry-none", [["remove-entry"]])
        self.case("remove-entry-foreign", [["remove-entry"]], files=kept, seed=foreign_entry)
        self.case("desktop", [["desktop-shortcut", "make"], ["desktop-shortcut", "make"],
                              ["desktop-shortcut", "remove"], ["desktop-shortcut", "remove"]], files=icon)
        self.case("desktop-taken", [["desktop-shortcut", "make"], ["desktop-shortcut", "remove"]],
                  files={"desktop/" + SHORTCUT_NAME: b"not a shortcut of ours"})
        self.case("desktop-folder-missing", [["desktop-shortcut", "make"]], files={"desktop-gone": None},
                  extra={"CODEX_AUTO_RESUME_DESKTOP": r"<folder>\desktop-missing"})
        self.case("setup-uninstall", [["--home", "H", "install", "--startup"], ["desktop-shortcut", "make"],
                                      ["uninstall"]], files=dict(icon, **kept), seed=apps_entries)
        self.case("setup-uninstall-purge", [["--home", "H", "install"], ["uninstall", "--purge"]], files=icon)
        self.case("downgrade-stop", [["downgrade-state", "--to", "3", "--stop-watcher"],
                                     ["--home", "H", "downgrade-state", "--to", "2"]])


def apps_entries(machine: Machine) -> dict:
    """This installation's entry in Apps (both editions' names), as setup would have written it."""
    home = str(machine.home)
    command = r'"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -File "%s\uninstall\install.ps1" -Uninstall' % home
    values = {"DisplayName": ["Codex Auto Resume", 1], "DisplayVersion": ["0.6.26", 1],
              "Publisher": ["songyb111-gachon", 1], "InstallLocation": [home, 1], "UninstallString": [command, 1],
              "NoModify": [1, 4], "NoRepair": [1, 4]}
    return {"HKCU|" + UNINSTALL_KEY: values, "HKCU|" + UNINSTALL_KEY + "Advanced": dict(values)}


def foreign_entry(machine: Machine) -> dict:
    """An entry of the same name that is another installation's."""
    values = {"DisplayName": ["Codex Auto Resume", 1], "InstallLocation": [r"C:\Other\home", 1],
              "UninstallString": [r'"C:\Other\home\uninstall\install.ps1" -Uninstall', 1]}
    return {"HKCU|" + UNINSTALL_KEY: values}


# ------------------------------------------------------------------------------------------------ LaunchersDiff

# The stand-in core both launchers start (at runtime\python.exe for the tag's, app\bin\codex-auto-resume.exe for Rust's):
# a console program of this test's own that does what `standin.json` in its working folder says, and writes what it was
# given (its input, its folder) to `standin-log.json` there after every step. Steps: ["read"] (the whole input),
# ["out", hex] / ["err", hex] (written and flushed), ["outmany", hex, n] / ["errmany", hex, n], ["sleep", ms],
# ["hold", ms, hex] (a copy of itself, inheriting the output, that writes hex after ms), ["exit", code].
STANDIN = r"""
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Text;
using System.Threading;

internal static class CovinstStandIn
{
    private static byte[] Hex(string text)
    {
        var bytes = new byte[text.Length / 2];
        for (int i = 0; i < bytes.Length; i++) bytes[i] = Convert.ToByte(text.Substring(i * 2, 2), 16);
        return bytes;
    }

    private static string ToHex(byte[] bytes, int count)
    {
        var builder = new StringBuilder(count * 2);
        for (int i = 0; i < count; i++) builder.Append(bytes[i].ToString("x2"));
        return builder.ToString();
    }

    private static List<string[]> Steps(string text)
    {
        // The script: one step a line, words split by single spaces (no JSON reader in a bare csc build).
        var steps = new List<string[]>();
        foreach (string line in text.Split('\n'))
        {
            string trimmed = line.Trim();
            if (trimmed.Length > 0) steps.Add(trimmed.Split(' '));
        }
        return steps;
    }

    private static int Main(string[] argv)
    {
        if (argv.Length >= 3 && argv[0] == "--covinst-hold")
        {
            Thread.Sleep(int.Parse(argv[1]));
            try
            {
                Stream late = Console.OpenStandardOutput();
                byte[] bytes = Hex(argv[2]);
                late.Write(bytes, 0, bytes.Length);
                late.Flush();
            }
            catch (Exception) { }
            return 0;
        }
        string folder = Environment.CurrentDirectory;
        string log = Path.Combine(folder, "standin-log.txt");
        var input = new MemoryStream();
        Stream stdout = Console.OpenStandardOutput();
        Stream stderr = Console.OpenStandardError();
        int code = 0;
        Action save = delegate ()
        {
            File.WriteAllText(log, "folder " + folder + "\nargs " + argv.Length + "\ninput " +
                              ToHex(input.ToArray(), (int)input.Length) + "\n", new UTF8Encoding(false));
        };
        save();
        foreach (string[] step in Steps(File.ReadAllText(Path.Combine(folder, "standin.txt"))))
        {
            switch (step[0])
            {
                case "read":
                {
                    Stream from = Console.OpenStandardInput();
                    var buffer = new byte[65536];
                    int read;
                    while ((read = from.Read(buffer, 0, buffer.Length)) > 0) input.Write(buffer, 0, read);
                    break;
                }
                case "out":
                case "err":
                {
                    byte[] bytes = Hex(step[1]);
                    Stream to = step[0] == "out" ? stdout : stderr;
                    try { to.Write(bytes, 0, bytes.Length); to.Flush(); } catch (Exception) { }
                    break;
                }
                case "outmany":
                case "errmany":
                {
                    byte[] bytes = Hex(step[1]);
                    Stream to = step[0] == "outmany" ? stdout : stderr;
                    try
                    {
                        for (int i = 0; i < int.Parse(step[2]); i++) to.Write(bytes, 0, bytes.Length);
                        to.Flush();
                    }
                    catch (Exception) { }
                    break;
                }
                case "sleep":
                    Thread.Sleep(int.Parse(step[1]));
                    break;
                case "hold":
                {
                    var info = new ProcessStartInfo(Process.GetCurrentProcess().MainModule.FileName,
                                                    "--covinst-hold " + step[1] + " " + step[2]);
                    // No console of its own: it shares this one (hidden: the launcher started this program with
                    // CREATE_NO_WINDOW) and inherits this program's output, which it holds open past the join.
                    info.UseShellExecute = false;
                    info.CreateNoWindow = false;
                    Process.Start(info);
                    break;
                }
                case "exit":
                    code = int.Parse(step[1]);
                    break;
            }
            save();
        }
        return code;
    }
}
"""

# The tag's launchers, each compiled with RuntimeChoice.cs and a Main whose UI culture is invariant (so .NET's own
# sentences are its neutral English ones, as diffs_stdfix_launcher compiles McpLauncher.cs).
LAUNCHER_MAIN = r"""
namespace CodexAutoResume
{
    internal static class CovinstLauncherMain
    {
        private static int Main(string[] argv)
        {
            System.Threading.Thread.CurrentThread.CurrentUICulture = System.Globalization.CultureInfo.InvariantCulture;
            return %s.Main(argv);
        }
    }
}
"""


def compile_cs(folder: Path, name: str, sources: dict, main: str | None = None) -> Path:
    for file_name, text in sources.items():
        (folder / file_name).write_bytes(text if isinstance(text, bytes) else text.encode("utf-8"))
    exe = folder / name
    argv = [str(CSC), "-nologo", "-target:exe", "-platform:x64", "-out:" + str(exe)]
    if main:
        argv.append("-main:" + main)
    done = subprocess.run(argv + [str(folder / each) for each in sources], capture_output=True, encoding="locale",
                          errors="replace", creationflags=NO_WINDOW)
    if done.returncode != 0:
        raise AssertionError(done.stdout + done.stderr)
    return exe


def tag_file(relative: str) -> bytes:
    shown = subprocess.run(["git", "show", "%s:%s" % (reference.TAG, relative)], capture_output=True, cwd=str(ROOT),
                           creationflags=NO_WINDOW)
    if shown.returncode != 0:
        raise AssertionError(shown.stderr.decode("utf-8", "replace"))
    return shown.stdout


def hex_of(data: bytes) -> str:
    return data.hex()


# A holder the core started keeps the core's output open past the core's end, and writes once after HOLD ms of its own.
# Each launcher waits for the core's end, then gives its output relay 2 s and its error relay 2 s, one after the other,
# while the holder holds both: what was read 4 s after the end is what is relayed (the hook launcher's answer; the MCP
# launcher has gone by then). A hold of 4 s - the case until seat rdfix - wrote within some tens of milliseconds of that
# moment, so which side relayed "late" was the holder's start-up time against each launcher's timers, not the rule
# (rustdiff run 48917070890: Rust relayed it, v0.6.26 did not; the run before, both alike). Each hold now stands a
# second or more clear of it: 2 s past both joins (never relayed), and a second inside the first (relayed by both, the
# holder's end ending it).
HELD_PAST, HELD_WITHIN = 6000, 1000


def removed(folder: Path, within: float) -> None:
    """`shutil.rmtree(folder)`, tried again while a program the case started still runs from it: a holder held past the
    launcher's joins (HELD_PAST) outlives the launcher by up to two seconds, and Windows refuses to delete a running
    program (the beta.6 release run's part 7: `[WinError 5]` on the case's runtime\\python.exe as the Rust run began).
    Raises as before once `within` seconds pass - a holder that never ends is not waited out."""
    deadline = time.monotonic() + within
    while True:
        try:
            shutil.rmtree(folder)
            return
        except PermissionError:
            if time.monotonic() > deadline:
                raise
            time.sleep(0.25)


@unittest.skipUnless(CSC.is_file(), "needs the in-box C# compiler")
class LaunchersDiff(diffs.Base):
    @classmethod
    def setUpClass(cls):
        super().setUpClass()
        cls.built = Path(tempfile.mkdtemp(prefix="car-v0627-covinst-launchers-")).resolve()
        cls.standin = compile_cs(cls.built, "standin.exe", {"StandIn.cs": STANDIN})
        cls.tag_mcp = compile_cs(cls.built, "tag-mcp.exe", {"McpLauncher.cs": tag_file("gui/McpLauncher.cs"),
                                                             "RuntimeChoice.cs": tag_file("gui/RuntimeChoice.cs"),
                                                             "Main.cs": LAUNCHER_MAIN % "McpLauncher"},
                                 "CodexAutoResume.CovinstLauncherMain")
        cls.tag_hook = compile_cs(cls.built, "tag-hook.exe", {"HookLauncher.cs": tag_file("gui/HookLauncher.cs"),
                                                               "RuntimeChoice.cs": tag_file("gui/RuntimeChoice.cs"),
                                                               "Main.cs": LAUNCHER_MAIN % "HookLauncher"},
                                  "CodexAutoResume.CovinstLauncherMain")
        cls.rust_mcp = core.target_dir() / "release" / "codex-auto-resume-mcp.exe"
        cls.rust_hook = advref.target_dir() / "release" / "codex-auto-resume-hook.exe"
        for program in (cls.rust_mcp, cls.rust_hook):
            if not program.is_file():
                raise AssertionError("not built: %s (run.py --build)" % program)

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.built, ignore_errors=True)

    def run_launcher(self, program: Path, folder: Path, steps: list, stdin: bytes, installed: bool = True) -> dict:
        home = folder / "home"
        if folder.exists():
            removed(folder, HELD_PAST / 1000 + 30)
        (folder / "profile").mkdir(parents=True)
        if installed:
            (home / "app" / "src").mkdir(parents=True)
            for relative in ("runtime/python.exe", "app/bin/codex-auto-resume.exe"):
                (home / relative).parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(self.standin, home / relative)
            (home / "standin.txt").write_text("\n".join(" ".join(str(word) for word in step) for step in steps),
                                              encoding="utf-8")
        environment = guarded(folder, reference.scratch_environment(folder / "profile"))
        environment["CODEX_AUTO_RESUME_PLUGIN_HOME"] = str(home)
        environment.pop("CODEX_AUTO_RESUME_HOME", None)
        started = time.monotonic()
        done = subprocess.run([str(program)], input=stdin, capture_output=True, env=environment, cwd=str(folder),
                              creationflags=NO_WINDOW, timeout=120)
        took = time.monotonic() - started
        log = home / "standin-log.txt"
        # The stand-in's argument count is each launcher's own command line (the tag's runtime\python.exe with the
        # bridge's script, Rust's core with its words: PLAN 6.4), not a relay difference; the folder and the input are.
        given = ("\n".join(line for line in log.read_text(encoding="utf-8").replace(str(home), "<home>").splitlines()
                           if not line.startswith("args ")) if log.is_file() else None)
        return {"code": done.returncode, "out": done.stdout, "err": done.stderr.replace(str(home).encode(), b"<home>"),
                "given": given, "took": took}

    def pair(self, which: str, name: str, steps: list, stdin: bytes = b"", installed: bool = True) -> dict:
        tag, rust = (self.tag_mcp, self.rust_mcp) if which == "mcp" else (self.tag_hook, self.rust_hook)
        folder = self.profile("%s-%s" % (which, name)).resolve()
        want = self.run_launcher(tag, folder / "case", steps, stdin, installed)
        got = self.run_launcher(rust, folder / "case", steps, stdin, installed)
        label = "%s launcher, %s" % (which, name)
        for key in ("code", "out", "err", "given"):
            self.assertEqual(got[key], want[key], "%s: %s differs" % (label, key))
        RECORD.append("covinst %s: equal (%.1f s / %.1f s)" % (label, want["took"], got["took"]))
        return want

    def test_the_mcp_launcher_relays_as_the_tags(self):
        noise = bytes(range(256)) * 4096          # a megabyte, every byte value
        self.pair("mcp", "echo", [["read"], ["out", hex_of(b"reply\r\n\x00\xff")], ["err", hex_of(b"said\n")],
                                  ["exit", 0]], b"hello\r\n\x00\xfe")
        self.pair("mcp", "code", [["read"], ["out", hex_of(b"x")], ["exit", 7]], b"in")
        self.pair("mcp", "empty", [["read"], ["exit", 0]], b"")
        self.pair("mcp", "megabyte", [["errmany", hex_of(b"e" * 1024), 300], ["read"],
                                      ["outmany", hex_of(bytes(range(256)) * 4), 1024], ["exit", 0]], noise)
        self.pair("mcp", "never-reads", [["out", hex_of(b"early")], ["exit", 3]], noise)
        self.pair("mcp", "slow-end", [["read"], ["out", hex_of(b"done")], ["sleep", 1500], ["exit", 0]], b"x" * 10)
        self.pair("mcp", "held-past-join", [["read"], ["out", hex_of(b"first")], ["hold", HELD_PAST, hex_of(b"late")],
                                            ["exit", 0]], b"x")
        self.pair("mcp", "held-within-join", [["read"], ["out", hex_of(b"first")],
                                              ["hold", HELD_WITHIN, hex_of(b"late")], ["exit", 0]], b"x")
        self.pair("mcp", "not-installed", [], b"", installed=False)

    def test_the_hook_launcher_relays_as_the_tags(self):
        answer = hex_of(b'{"decision":"block","reason":"keep going"}')
        self.pair("hook", "answer", [["read"], ["out", answer], ["err", hex_of(b"dropped")], ["exit", 0]],
                  b'{"hook_event_name":"Stop"}')
        self.pair("hook", "doubt", [["read"], ["out", answer], ["exit", 1]], b"{}")
        self.pair("hook", "silent", [["read"], ["exit", 0]], b"{}")
        self.pair("hook", "never-reads", [["out", answer], ["exit", 0]], b"{}" * 300000)
        self.pair("hook", "noisy", [["errmany", hex_of(b"e" * 1024), 300], ["read"], ["out", answer], ["exit", 0]],
                  b"{}")
        past = self.pair("hook", "held-past-join", [["read"], ["out", answer], ["hold", HELD_PAST, hex_of(b"late")],
                                                    ["exit", 0]], b"{}")
        self.assertNotIn(b"late", past["out"], "written after both joins: neither launcher relays it")
        within = self.pair("hook", "held-within-join", [["read"], ["out", answer],
                                                        ["hold", HELD_WITHIN, hex_of(b"late")], ["exit", 0]], b"{}")
        self.assertTrue(within["out"].endswith(b"late"), "written and let go inside the first join: both relay it")
        bound = self.pair("hook", "past-the-bound", [["out", answer], ["sleep", 12000], ["exit", 0]], b"{}")
        self.assertGreater(bound["took"], 7.5)
        self.pair("hook", "not-installed", [], b"{}", installed=False)


# ------------------------------------------------------------------------------------------------ KeptUninstallerDiff

def _writable(function, path, _exc):
    os.chmod(path, stat.S_IWRITE)
    function(path)


def kept_homes(base: Path) -> list:
    """The homes `remove_kept` is asked about, laid out under `base`; each its name and its folder."""
    homes = []

    def home(name):
        folder = base / name
        folder.mkdir(parents=True)
        homes.append((name, folder))
        return folder

    (home("plain") / "uninstall").mkdir()
    (base / "plain" / "uninstall" / "install.ps1").write_bytes(b"# kept\r\n")
    (home("script-missing") / "uninstall").mkdir()
    home("no-folder")
    (home("beside") / "uninstall").mkdir()
    (base / "beside" / "uninstall" / "install.ps1").write_bytes(b"# kept\r\n")
    (base / "beside" / "uninstall" / "notes.txt").write_bytes(b"left\r\n")
    (home("read-only") / "uninstall").mkdir()
    (base / "read-only" / "uninstall" / "install.ps1").write_bytes(b"# kept\r\n")
    os.chmod(base / "read-only" / "uninstall" / "install.ps1", stat.S_IREAD)
    (home("script-a-folder") / "uninstall" / "install.ps1").mkdir(parents=True)
    (home("other-case") / "UNINSTALL").mkdir()
    (base / "other-case" / "UNINSTALL" / "Install.PS1").write_bytes(b"# kept\r\n")
    elsewhere = base / "elsewhere"
    elsewhere.mkdir()
    (elsewhere / "install.ps1").write_bytes(b"# not here\r\n")
    junction = home("folder-a-junction") / "uninstall"
    subprocess.run(["cmd", "/d", "/c", "mklink", "/J", str(junction), str(elsewhere)], capture_output=True, check=True,
                   creationflags=NO_WINDOW)
    linked = home("script-a-link")
    (linked / "uninstall").mkdir()
    try:
        os.symlink(elsewhere / "install.ps1", linked / "uninstall" / "install.ps1")
    except OSError:
        homes.pop()                       # no symbolic links for this account: the case is left out on both sides
    homes.append(("home-missing", base / "not-there"))
    return homes


def listing(folder: Path) -> list:
    if not folder.exists():
        return ["<missing>"]
    return sorted(path.relative_to(folder).as_posix() + ("/" if path.is_dir() else "") for path in folder.rglob("*")
                  if "elsewhere" not in path.parts)


KEPT_SCRIPT = r'''
import json, sys
from codex_auto_resume import addremove
request = json.load(sys.stdin)
json.dump([[addremove.kept_uninstaller_present(home), addremove.remove_kept(home)] for home in request["homes"]],
          sys.stdout)
'''

POWERSHELL_SCRIPT = r'''
import json, sys
from codex_auto_resume import addremove
request = json.load(sys.stdin)
json.dump({"powershell": str(addremove.powershell()),
           "commands": [addremove.uninstall_command(home, silent) for home in request["homes"]
                        for silent in (False, True)]}, sys.stdout)
'''


class KeptUninstallerDiff(diffs.Base):
    def test_remove_kept_over_each_home(self):
        base = self.profile("kept").resolve()
        (base / "rs-profile").mkdir(parents=True, exist_ok=True)
        sides = {}
        for side in ("reference", "rust"):
            folder = base / side
            homes = kept_homes(folder)
            if side == "reference":
                answers = platform_ref(KEPT_SCRIPT, {"homes": [str(path) for _, path in homes]}, base / "py-profile")
            else:
                with Probe(base / "rs-profile") as probe:
                    answers = [[probe.ask("kept_present", home=str(path)), probe.ask("remove_kept", home=str(path))]
                               for _, path in homes]
            sides[side] = [(name, answer, listing(path)) for (name, path), answer in zip(homes, answers)]
            shutil.rmtree(folder, onexc=_writable)
        self.assertEqual(sides["rust"], sides["reference"])
        self.assertIn(("plain", [True, True], []), sides["reference"])
        RECORD.append("covinst remove_kept: %d homes equal" % len(sides["reference"]))

    def test_powershell_by_the_system_folders(self):
        base = self.profile("powershell").resolve()
        (base / "py-profile").mkdir()
        (base / "rs-profile").mkdir()
        home = base / "home"
        (home / "uninstall").mkdir(parents=True)
        shown = base / "home with window"
        (shown / "uninstall").mkdir(parents=True)
        (shown / "CodexAutoResumeSettings.exe").write_bytes(b"MZ")
        worlds = [{}, {"SYSTEMROOT": r"D:\Odd Root"}, {"SYSTEMROOT": "", "WINDIR": r"E:\Win"},
                  {"SYSTEMROOT": None, "WINDIR": r"F:\W"}, {"SYSTEMROOT": None, "WINDIR": None},
                  {"SYSTEMROOT": "", "WINDIR": ""}, {"SYSTEMROOT": "C:/Windows"}, {"SYSTEMROOT": "C:\\Windows\\"},
                  {"SYSTEMROOT": "Windows"}, {"SYSTEMROOT": "  "}, {"SYSTEMROOT": "C:\\Win\u00e9 \ud55c"}]
        for world in worlds:
            with self.subTest(world=world):
                homes = [str(home), str(shown)]
                want = platform_ref(POWERSHELL_SCRIPT, {"homes": homes}, base / "py-profile", env=world)
                with Probe(base / "rs-profile", env=world) as probe:
                    got = {"powershell": probe.ask("powershell_path"),
                           "commands": [probe.ask("uninstall_command", home=each, silent=silent)
                                        for each in homes for silent in (False, True)]}
                self.assertEqual(got, want)
        RECORD.append("covinst powershell(): %d environments equal" % len(worlds))


def platform_ref(script: str, payload, profile: Path, env: dict | None = None):
    """platform_diffs.ref with `env` able to take a variable away (None) as well as set one."""
    profile.mkdir(parents=True, exist_ok=True)
    original = reference.scratch_environment

    def scratch(home, **more):
        environment = original(home, **more)
        for name, value in (env or {}).items():
            if value is None:
                environment.pop(name, None)
            else:
                environment[name] = value
        return environment

    reference.scratch_environment = scratch
    try:
        done = reference.run(script, profile=profile, stdin=json.dumps(payload, ensure_ascii=False).encode("utf-8"))
    finally:
        reference.scratch_environment = original
    if done.returncode != 0:
        raise AssertionError("the reference failed: %s" % done.stderr.decode("utf-8", "replace")[-1500:])
    return json.loads(done.stdout.decode("utf-8"))


# ------------------------------------------------------------------------------------------------ HandoverDiff

# A message-only window of the test's own (HWND_MESSAGE: never on the screen, in no window list), which answers every
# WM_COPYDATA with argv[1] and appends what it was sent to argv[2]: the mark, the length, the bytes, a null pointer.
# It prints its window and pid, and ends when its standard input closes.
RECEIVER = r'''
import ctypes, json, os, sys, threading
from ctypes import wintypes
user32 = ctypes.WinDLL("user32", use_last_error=True)
kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
LRESULT = ctypes.c_ssize_t
WNDPROC = ctypes.WINFUNCTYPE(LRESULT, wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM)
class COPYDATA(ctypes.Structure):
    _fields_ = [("dwData", ctypes.c_size_t), ("cbData", wintypes.DWORD), ("lpData", ctypes.c_void_p)]
class WNDCLASS(ctypes.Structure):
    _fields_ = [("style", wintypes.UINT), ("lpfnWndProc", WNDPROC), ("cbClsExtra", ctypes.c_int),
                ("cbWndExtra", ctypes.c_int), ("hInstance", wintypes.HINSTANCE), ("hIcon", wintypes.HICON),
                ("hCursor", wintypes.HANDLE), ("hbrBackground", wintypes.HBRUSH), ("lpszMenuName", wintypes.LPCWSTR),
                ("lpszClassName", wintypes.LPCWSTR)]
user32.DefWindowProcW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
user32.DefWindowProcW.restype = LRESULT
user32.CreateWindowExW.restype = wintypes.HWND
user32.CreateWindowExW.argtypes = [wintypes.DWORD, wintypes.LPCWSTR, wintypes.LPCWSTR, wintypes.DWORD, ctypes.c_int,
                                   ctypes.c_int, ctypes.c_int, ctypes.c_int, wintypes.HWND, wintypes.HMENU,
                                   wintypes.HINSTANCE, wintypes.LPVOID]
user32.PostMessageW.argtypes = [wintypes.HWND, wintypes.UINT, wintypes.WPARAM, wintypes.LPARAM]
answer, log = int(sys.argv[1]), sys.argv[2]
def proc(window, message, wparam, lparam):
    try:
        if message == 0x004A:
            copy = ctypes.cast(lparam, ctypes.POINTER(COPYDATA)).contents
            data = ctypes.string_at(copy.lpData, copy.cbData) if copy.lpData and copy.cbData else b""
            with open(log, "a", encoding="utf-8") as handle:
                handle.write(json.dumps({"mark": copy.dwData, "length": copy.cbData, "data": data.hex(),
                                         "null": not copy.lpData, "wparam": wparam}) + "\n")
            return answer
        if message == 0x0010:
            user32.DestroyWindow(window)
            user32.PostQuitMessage(0)
            return 0
    except Exception:
        os._exit(3)
    return user32.DefWindowProcW(window, message, wparam, lparam)
callback = WNDPROC(proc)
kind = WNDCLASS()
kind.lpfnWndProc = callback
kind.hInstance = kernel32.GetModuleHandleW(None)
kind.lpszClassName = "CovinstReceiver%d" % os.getpid()
if not user32.RegisterClassW(ctypes.byref(kind)):
    os._exit(4)
window = user32.CreateWindowExW(0, kind.lpszClassName, "covinst", 0, 0, 0, 0, 0, wintypes.HWND(-3), None,
                                kind.hInstance, None)
if not window:
    os._exit(5)
sys.stdout.write("%d %d\n" % (window, os.getpid()))
sys.stdout.flush()
def watch():
    sys.stdin.buffer.read()
    user32.PostMessageW(window, 0x0010, 0, 0)
threading.Thread(target=watch, daemon=True).start()
message = wintypes.MSG()
while user32.GetMessageW(ctypes.byref(message), None, 0, 0) > 0:
    user32.TranslateMessage(ctypes.byref(message))
    user32.DispatchMessageW(ctypes.byref(message))
'''

ASK_SCRIPT = r'''
import json, sys
from codex_auto_resume.win import handover
request = json.load(sys.stdin)
json.dump({"asked": [handover.ask(request["window"], request["pid"], text) for text in request["texts"]],
           "handed": [handover.hand_over(request["exe"], page, row) for page, row in request["hand"]]}, sys.stdout)
'''

TAKEN = 0x4F50454E
TEXTS = ["", "settings", "pending", "about\nopen:dialog", "\ud55c\uad6d\uc5b4 \u00e9", "\U0001F600 face", "a\x00b",
         "\r\n", "x" * 5000, "  spaces  ", "\u200b", "settings\n", "\n", "\U00010000\U0010FFFF"]


class HandoverDiff(diffs.Base):
    def test_ask_sends_what_the_tag_sends(self):
        base = self.profile("handover").resolve()
        (base / "rs-profile").mkdir(parents=True, exist_ok=True)
        exe = base / "not-running" / "CodexAutoResumeSettings.exe"
        hand = [[None, None], ["pending", None], ["about", "row:1"]]
        for answer in (TAKEN, 0, TAKEN + 1):
            with self.subTest(answer=answer):
                log = base / ("received-%d.jsonl" % answer)
                receiver = subprocess.Popen([sys.executable, "-I", "-c", RECEIVER, str(answer), str(log)],
                                            stdin=subprocess.PIPE, stdout=subprocess.PIPE, creationflags=NO_WINDOW)
                try:
                    window, pid = (int(each) for each in receiver.stdout.readline().split())
                    want = platform_ref(ASK_SCRIPT, {"window": window, "pid": pid, "texts": TEXTS, "exe": str(exe),
                                                     "hand": hand}, base / "py-profile")
                    sent = log.read_text(encoding="utf-8").splitlines()
                    log.unlink()
                    record = base / "launches.txt"
                    with Probe(base / "rs-profile", env={"CAR_NO_REAL_LAUNCH": str(record)}) as probe:
                        got = {"asked": [probe.ask("handover_ask", window=window, pid=pid, text=text)
                                         for text in TEXTS],
                               "handed": [probe.ask("hand_over", exe=str(exe), page=page, row=row)
                                          for page, row in hand]}
                    self.assertEqual(got, want)
                    self.assertEqual(log.read_text(encoding="utf-8").splitlines(), sent)
                    self.assertEqual(want["asked"], [answer == TAKEN] * len(TEXTS))
                    lines = record.read_text(encoding="utf-8").splitlines()
                    self.assertEqual(lines, ["hand_over\t%s\t%s\t%s" % (exe, page or "", row or "") for page, row in hand])
                    record.unlink()
                finally:
                    receiver.stdin.close()
                    receiver.wait(timeout=30)
                    receiver.stdout.close()
        RECORD.append("covinst handover: %d texts x 3 answers equal" % len(TEXTS))


# ------------------------------------------------------------------------------------------------ AccountDiff

ACCOUNT_SCRIPT = r'''
import json, sys
from codex_auto_resume.win import acl
request = json.load(sys.stdin)
json.dump([acl._account(sid) for sid in request["sids"]], sys.stdout)
'''


def own_sid() -> str:
    """This account's identifier (the token's user), as text."""
    advapi = ctypes.WinDLL("advapi32", use_last_error=True)
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.GetCurrentProcess.restype = wintypes.HANDLE
    kernel.LocalFree.argtypes = [ctypes.c_void_p]
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    advapi.OpenProcessToken.argtypes = [wintypes.HANDLE, wintypes.DWORD, ctypes.POINTER(wintypes.HANDLE)]
    advapi.GetTokenInformation.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD,
                                           ctypes.POINTER(wintypes.DWORD)]
    advapi.ConvertSidToStringSidW.argtypes = [ctypes.c_void_p, ctypes.POINTER(wintypes.LPWSTR)]
    token = wintypes.HANDLE()
    if not advapi.OpenProcessToken(kernel.GetCurrentProcess(), 0x0008, ctypes.byref(token)):
        raise OSError("no token")
    try:
        size = wintypes.DWORD()
        advapi.GetTokenInformation(token, 1, None, 0, ctypes.byref(size))
        buffer = ctypes.create_string_buffer(size.value)
        if not advapi.GetTokenInformation(token, 1, buffer, size.value, ctypes.byref(size)):
            raise OSError("no token user")
        sid = ctypes.cast(buffer, ctypes.POINTER(ctypes.c_void_p))[0]
        text = wintypes.LPWSTR()
        if not advapi.ConvertSidToStringSidW(ctypes.c_void_p(sid), ctypes.byref(text)):
            raise OSError("no sid text")
        try:
            return text.value
        finally:
            kernel.LocalFree(ctypes.cast(text, ctypes.c_void_p))
    finally:
        kernel.CloseHandle(token)


class AccountDiff(diffs.Base):
    def test_each_identifier_is_named_as_the_tag_names_it(self):
        mine = own_sid()
        machine = mine.rsplit("-", 1)[0] if mine.startswith("S-1-5-21-") else "S-1-5-21-1-2-3"
        sids = [mine, *("%s-%d" % (machine, rid) for rid in (500, 501, 503, 504, 513, 1000, 1001, 1002, 1003, 1004,
                                                             1005, 99999)),
                "S-1-5-21-1-2-3-1001", "S-1-5-18", "S-1-1-0", "S-1-5-32-544", "S-1-5-32-545", "S-1-15-2-1",
                "S-1-5-11", "S-1-5-80-0", "", "S-1", "S-1-5-21-x", "not a sid", "S-1-5-21-1-2-3-99999999999",
                "S-1-5-18\x00tail", "s-1-5-18", " S-1-5-18"]
        base = self.profile("account").resolve()
        (base / "rs-profile").mkdir(parents=True, exist_ok=True)
        want = platform_ref(ACCOUNT_SCRIPT, {"sids": sids}, base / "py-profile")
        with Probe(base / "rs-profile") as probe:
            got = [probe.ask("acl_account", sid=sid) for sid in sids]
        # Compared without being printed: the names are this machine's accounts.
        named = 0
        for index, (theirs, ours) in enumerate(zip(want, got)):
            if theirs != ours:
                fields = "absent" if theirs is None or ours is None else [
                    "name" if theirs[0] != ours[0] else "", "domain" if theirs[1] != ours[1] else "",
                    "kind" if theirs[2] != ours[2] else ""]
                self.fail("identifier #%d: the account differs (%s)" % (index, fields))
            named += theirs is not None
        self.assertGreater(named, 3)
        RECORD.append("covinst acl account: %d identifiers equal, %d named" % (len(sids), named))
