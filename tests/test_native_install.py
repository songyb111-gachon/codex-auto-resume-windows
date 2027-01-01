"""The last install.ps1 that installed by itself (tests/data/last_script_installer.ps1) and the native installation, run
over the same scratch PC, step by step: the exit codes, the lines, the files, the records, the registry stand-in and what
each asked of the core, of Codex and of the watchers. The native side is started as a person or an older version's updater
starts it, by today's install.ps1; a run that is to be cut is started by itself, since it is that program which is ended.

Where the two differ the difference is written down in tests/data/native_install.json, with its reason, and any other is
a failure. `python -X utf8 tests/test_native_install.py --write` writes what differs now (a reason stays with its text).

The scratch PC, the archives, the double and the registry are tests/test_rust_install.py's: nothing here reaches the real
installation, its registry values or its watcher. Codex is a stand-in program in the scratch's own LOCALAPPDATA, so both
find it and start it their own way. The native side is car-harness's `car-install`, which never ships.
"""
from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor
import contextlib
import ctypes
import difflib
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from unittest import mock
import zipfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import process_starts  # noqa: E402
import test_rust_install as proofs  # noqa: E402  (it puts scripts/build on the path)
import rust_release  # noqa: E402

DATA = HERE / "data" / "native_install.json"
# install.ps1 as it was when it still did the whole installation, and its place beside today's in a scratch archive.
LAST = HERE / "data" / "last_script_installer.ps1"
WHOLE = "whole.ps1"
FROM = b"# from the archive "
TARGET = proofs.ROOT / "src" / "rust" / "target"
OLD, NEW, LATER = "0.6.30", "0.6.31", "0.6.32"
ASPECTS = ("code", "lines", "files", "registry", "core", "codex", "watchers")


def builds() -> Path | None:
    """The release build where it is whole, as the package job has it, else a checked one."""
    names = ("car-install.exe", "codex-auto-resume.exe", "codex-auto-resume-setup.exe", "codex-auto-resume-link.exe",
             "codex-auto-resume-mcp.exe", "car_core.dll", "python.exe", "pythonw.exe", proofs.PROOF_CORE, proofs.PROOF_SETUP,
             "examples/probe.exe")
    for kind in ("release", "debug"):
        if all((TARGET / kind / name).is_file() for name in names):
            return TARGET / kind
    return None


BUILDS = builds() if sys.platform == "win32" else None
SKIP = None if BUILDS else "the native installation or a program of its scratch PC is not built"

# name: (what stands before, the steps). A step is (archive, switches, what is special about this run).
UPDATE = (("old", "-Silent", {}),)
SCENARIOS = {
    "first installation, then the same version again": ((), (
        ("new", "-Silent", {}), ("new", "-Silent", {}))),
    "first installation that does not start at sign-in": ((), (("new", "-Silent -SkipStartup", {}),)),
    "update": (UPDATE, (("new", "-Silent", {}),)),
    "update from the last Python version": ((("python", "-Silent", {}),), (("new", "-Silent", {}),)),
    "update with the watcher stopped by the person": (
        (("old", "-Silent -SkipStartup", {}),), (("new", "-Silent", {"stopped": True}),)),
    "older version over a newer one": ((("new", "-Silent", {}),), (("old", "-Silent", {}),)),
    "the other edition, not asked for, then asked for": (UPDATE, (
        ("other", "-Silent", {}), ("other", "-Silent -AllowEditionChange", {}))),
    "back to the standard edition": ((("other", "-Silent", {}),), (("new", "-Silent -AllowEditionChange", {}),)),
    "a folder that is not ours": ((), (("new", "-Silent", {"foreign": True}),)),
    "Codex is not there": ((), (("new", "-Silent", {"codex": False}),)),
    "a program file is held": (UPDATE, (("new", "-Silent", {"held": True}), ("new", "-Silent", {}))),
    "the watcher does not stop": (UPDATE, (("new", "-Silent", {"fail": "core:stop"}), ("new", "-Silent", {}))),
    "setup fails in an update": (UPDATE, (("new", "-Silent", {"fail": "core:setup"}), ("new", "-Silent", {}))),
    "setup fails in a first installation": ((), (("new", "-Silent", {"fail": "core:setup"}), ("new", "-Silent", {}))),
    "the health check fails": (UPDATE, (("new", "-Silent", {"fail": "core:doctor"}),)),
    "the other edition's preparation fails": (UPDATE, (
        ("other", "-Silent -AllowEditionChange", {"fail": "core:prepare-change"}),
        ("other", "-Silent -AllowEditionChange", {}))),
}
for command, moments in (("claim-home", ("after",)), ("setup", ("before", "after"))):
    for moment in moments:
        SCENARIOS["a first installation cut %s %s" % (moment, command)] = (
            (), (("new", "-Silent", {"cut": command + ":" + moment}), ("new", "-Silent", {}), ("new", "-Silent", {})))
for command, moments in (("stop", ("before", "after")), ("setup", ("before", "after")), ("doctor", ("before",))):
    for moment in moments:
        SCENARIOS["an update cut %s %s" % (moment, command)] = (
            UPDATE, (("new", "-Silent", {"cut": command + ":" + moment}), ("new", "-Silent", {}), ("new", "-Silent", {})))
for moment in ("before", "after"):
    SCENARIOS["a change of edition cut %s its preparation" % moment] = (UPDATE, (
        ("other", "-Silent -AllowEditionChange", {"cut": "prepare-change:" + moment}),
        ("other", "-Silent -AllowEditionChange", {}), ("other", "-Silent -AllowEditionChange", {})))
# One side begins and the other goes on: a cut of today's installer that the native one settles, and a cut of the native
# one after which the older version's own installer is used, as Install another version may be.
for moment in ("before", "after"):
    SCENARIOS["an update today's installer began, cut %s setup" % moment] = (UPDATE, (
        ("new", "-Silent", {"cut": "setup:" + moment, "by": "script"}), ("new", "-Silent", {}), ("new", "-Silent", {})))
for command, moment in (("stop", "after"), ("setup", "before"), ("setup", "after"), ("doctor", "before")):
    SCENARIOS["an update cut %s %s, the old installer used, then the new one" % (moment, command)] = (UPDATE, (
        ("new", "-Silent", {"cut": command + ":" + moment}), ("old", "-Silent", {"by": "script"}), ("new", "-Silent", {})))
# Each side goes on with another archive, or another wish, than the one that was cut.
SCENARIOS["an update cut before setup, then a later version"] = (UPDATE, (
    ("new", "-Silent", {"cut": "setup:before"}), ("later", "-Silent", {}), ("later", "-Silent", {})))
SCENARIOS["a change of edition cut after setup, then this edition's archive"] = (UPDATE, (
    ("other", "-Silent -AllowEditionChange", {"cut": "setup:after"}), ("new", "-Silent", {}), ("new", "-Silent", {})))
SCENARIOS["an update cut after stop, then a removal"] = (UPDATE, (
    ("new", "-Silent", {"cut": "stop:after"}), ("later", "-Silent -Uninstall", {}), ("later", "-Silent", {})))


# An older version's Install another version: it holds the installer's lock and calls the archive's script on that thread.
PICK = r"""
$ErrorActionPreference = 'Stop'
$lock = New-Object Threading.Mutex($false, '<lock>')
if (-not $lock.WaitOne(0)) { exit 90 }
$arguments = @{ Silent = $true }
& '<script>' @arguments
$code = $LASTEXITCODE
$lock.ReleaseMutex()
Write-Host 'released'
try { $lock.ReleaseMutex(); Write-Host 'held twice' } catch { }
exit $code
"""


class World(proofs.Scratch):
    """A scratch PC with its archives; `native` says which of the two installs on it."""

    def __init__(self, folder: Path, native: bool):
        super().__init__(folder)
        self.native = native
        self.stages = {}
        self.mark = folder / "cut.txt"

    def env(self, **extra) -> dict:
        return super().env(**{"CAR_PROOF_MARK": str(self.mark), **extra})

    def stage(self, which: str) -> Path:
        if which not in self.stages:
            self.stages[which] = make_stage(self, which)
        return self.stages[which]

    def command(self, stage: Path, switches: str, cut: bool = False) -> list:
        script = str(stage / "install" / ("install.ps1" if self.native else WHOLE))
        if self.native and cut:
            return [str(BUILDS / "car-install.exe"), self.lock, script, *switches.split()]
        text = "Set-StrictMode -Version 2.0; & '%s' %s; exit $LASTEXITCODE" % (script.replace("'", "''"), switches)
        return [str(proofs.POWERSHELL), "-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass",
                "-Command", text]

    def run(self, command: list, special: dict) -> tuple:
        extra = {}
        if "fail" in special:
            extra["CAR_DOUBLE_FAIL"] = special["fail"]
        if "cut" in special:
            extra["CAR_PROOF_CUT"] = special["cut"]
        self.mark.unlink(missing_ok=True)
        output = self.folder / "said.txt"
        # A file, not a pipe: a watcher that starts under a run that is cut keeps nobody waiting for its end.
        with open(output, "wb") as said:
            running = subprocess.Popen(command, cwd=str(self.folder), env=self.env(**extra), stdin=subprocess.DEVNULL,
                                       stdout=said, stderr=subprocess.STDOUT, creationflags=proofs.NO_WINDOW)
            deadline = time.monotonic() + 900
            while running.poll() is None and time.monotonic() < deadline:
                if self.mark.is_file():
                    self.settled()
                    running.kill()
                    running.wait(30)
                    with contextlib.suppress(OSError):  # it may have ended with its installer
                        os.kill(int(self.mark.read_text(encoding="ascii")), 9)
                    break
                time.sleep(0.05)
            else:
                if running.poll() is None:
                    running.kill()
                    raise AssertionError("a run did not end")
        code = "cut" if self.mark.is_file() else running.wait(30)
        return code, output.read_bytes().decode("utf-8", "replace")

    def settled(self) -> None:
        """The installer may still be writing down what it has just started. Its record is whole before it is ended."""
        record = self.home / ".codex-auto-resume-deploy"
        last, since = None, time.monotonic()
        while record.exists() and time.monotonic() - since < 0.5:
            with contextlib.suppress(OSError):
                now = [record.with_name(record.name + ".writing").exists(), record.stat().st_mtime_ns]
                if now != last or now[0]:
                    last, since = now, time.monotonic()
            time.sleep(0.02)

    def seen(self, before: dict) -> dict:
        records = self.records()[before["records"]:]
        codex = self.codex_log.read_text(encoding="utf-8").splitlines() if self.codex_log.is_file() else []
        return {
            "files": tree(self.home, self.lock), "registry": json.dumps(self.registered(), indent=1, sort_keys=True).splitlines(),
            "core": [" ".join(r["words"]) for r in records if r["role"] in ("core", "engine") and "started" not in r],
            "codex": codex[before["codex"]:],
            "watchers": ["%s %s" % (r["flavour"], r["outcome"]) for r in records if r["role"] == "watch"]
            + ["running" if self.running() else "not running"]}

    def step(self, which: str, switches: str, special: dict) -> dict:
        stage = self.stage(which)
        native, self.native = self.native, self.native and special.get("by") != "script"
        if special.get("stopped"):
            self.stop()
        if special.get("foreign"):
            (self.home / "app").mkdir(parents=True)
            (self.home / "app" / "notes.txt").write_text("a person's own", encoding="utf-8")
        away = self.engine.with_name("away.exe")
        if special.get("codex") is False:
            self.engine.rename(away)
        held = open(self.home / "app" / "held.txt", "rb") if special.get("held") else None
        codex = self.codex_log.read_text(encoding="utf-8").splitlines() if self.codex_log.is_file() else []
        before = {"records": len(self.records()), "codex": len(codex)}
        try:
            code, said = self.run(self.command(stage, switches, "cut" in special), special)
        finally:
            self.native = native
            if held:
                held.close()
            if away.is_file():
                away.rename(self.engine)
        time.sleep(0.5)
        lines = said.splitlines()
        # Whether the last answer of the program that was cut still got through is a race on both sides.
        while code == "cut" and lines and re.match(r"    (watcher|state): ", lines[-1]):
            lines.pop()
        return {"code": [str(code)], "lines": lines, **self.seen(before)}


def tree(home: Path, lock: str) -> list:
    """Every file with what it holds: a digest, and for the installer's own records their text."""
    found = []
    for path in sorted(home.rglob("*")) if home.is_dir() else []:
        name = path.relative_to(home).as_posix()
        if path.is_dir():
            if not any(path.iterdir()):
                found.append(name + "/")
        elif name == ".codex-auto-resume-deploy":
            found.append(name)  # the native installer's own record of a run that is not finished
        elif name.endswith("-journal.json") or name.startswith(".codex-auto-resume") or name.endswith("runtime.json"):
            found.append(name + " " + path.read_text(encoding="utf-8-sig", errors="replace"))
        else:
            found.append(name + " " + digest(path, lock))
    return found


def digest(path: Path, lock: str) -> str:
    """Of a kept script only which archive it is from: the two sides start different ones, each naming its scratch's lock."""
    if path.name in ("install.ps1", WHOLE):
        said = path.read_bytes().splitlines()[-1]
        if said.startswith(FROM):
            return hashlib.sha256(said).hexdigest()[:12]
    return hashlib.sha256(path.read_bytes().replace(lock.encode(), b"")).hexdigest()[:12]


def origins(world: World) -> dict:
    """{a file's digest: the archives that hold such a file}: what is written down names those, so no change of a text or
    of a program changes the data."""
    found = {}
    for which, stage in world.stages.items():
        for path in stage.rglob("*"):
            if path.is_file():
                found.setdefault(digest(path, world.lock), set()).add(which)
    return {text: "(%s)" % ", ".join(sorted(names)) for text, names in found.items()}


def make_stage(world: World, which: str) -> Path:
    if which == "python":
        stage = proofs.python_stage(world.folder, "standard", world.lock)
        # That version has no other script than its own, whoever starts it.
        shutil.copyfile(stage / "install" / "install.ps1", stage / "install" / WHOLE)
        return stage
    edition = "advanced" if which == "other" else "standard"
    work = world.folder / ("in-" + which)
    bins = work / "bins"
    bins.mkdir(parents=True)
    for name in rust_release.edition_binaries(edition):
        source = BUILDS / name
        shutil.copyfile(source if source.is_file() else BUILDS / "codex-auto-resume-link.exe", bins / name)
    (work / "window.exe").write_bytes(proofs.window(which.encode()))
    stage = rust_release.stage_edition(world.folder / which, edition, {"old": OLD, "later": LATER}.get(which, NEW),
                                       bins=bins, legacy=BUILDS, window=work / "window.exe", launcher=BUILDS / "python.exe",
                                       host=BUILDS / "pythonw.exe")
    app = stage / "payload" / "app"
    proofs.copy_python(app / "bin", host=True)
    shutil.copyfile(BUILDS / proofs.PROOF_CORE, app / "bin" / "codex-auto-resume.exe")
    # Today's script starts it. The product's own would take this PC's lock and read this person's registry.
    shutil.copyfile(BUILDS / proofs.PROOF_SETUP, app / "bin" / "codex-auto-resume-setup.exe")
    (app / "held.txt").write_text(which, encoding="utf-8")
    (app / (which + "-only.txt")).write_text(which, encoding="utf-8")
    today = stage / "install" / "install.ps1"
    whole = LAST.read_text(encoding="utf-8")
    # The older version has no other script than the whole one, whoever starts it.
    for name, text in ((WHOLE, whole), ("install.ps1", whole if which == "old" else today.read_text(encoding="utf-8"))):
        today.with_name(name).write_bytes(proofs.compose(text, world.lock).encode("utf-8") + b"\r\n" + FROM + which.encode())
    return stage


def plain(world: World, lines: list) -> list:
    """What no two runs have in common is named instead: the scratch, a moment, a process, a random name."""
    out = []
    denied = ctypes.FormatError(5).rstrip(". \r\n")  # in the language of this Windows
    for line in lines:
        if line.strip() == denied:
            line = "<Windows' reason>"
        for spelled in {str(world.folder), str(world.folder.resolve())}:
            for text in (spelled, spelled.replace("\\", "\\\\"), spelled.replace("\\", "/")):
                line = re.sub(re.escape(text), "<pc>", line, flags=re.I)
        line = re.sub(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?([+-]\d\d:\d\d|Z)?", "<time>", line)
        line = re.sub(r"\b(20\d{12})\b", "<stamp>", line)
        line = re.sub(r"\b[0-9a-f]{32}\b", "<id>", line)
        line = re.sub(r"(Could not replace the installation: ).+", r"\1<Windows' reason>", line)
        line = re.sub(r"(?i)(process |pid[\" :]+)\d+", r"\1<pid>", line)
        out.append(line.rstrip())
    return out


def as_the_script(calls: list) -> list:
    """The native installation starts the new core once where it stays, before anything the core replaces is gone (Starts);
    the script had started it out of the archive before. That one start, before the setup it is for, is no difference."""
    for index, (call, after) in enumerate(zip(calls, calls[1:] + ["setup"])):  # a run may be cut before its setup
        if call == "verify-home" and after.split()[0] in ("setup", "enter-edition"):
            return calls[:index] + calls[index + 1:]
    return calls


def both(name: str, folder: Path) -> dict:
    """The differences of one scenario: {step: {aspect: [lines of the script's with -, of the native one's with +]}}."""
    prepared, steps = SCENARIOS[name]
    known = {}

    def side(native: bool) -> list:
        world = World(folder / ("native" if native else "script"), native)
        found = []
        try:
            for step in prepared:
                # What stands before is the same on both sides, so it is always the script's own work.
                world.native = False
                done = world.step(*step)
                if done["code"] != ["0"]:
                    raise AssertionError("the ground of %r: %s" % (name, "\n".join(done["lines"])))
            if prepared:
                proofs.add_state(world, "standard")
            world.native = native
            for step in steps:
                seen = world.step(*step)
                if world.native:
                    seen["core"] = as_the_script(seen["core"])
                found.append({aspect: plain(world, seen[aspect]) for aspect in ASPECTS})
            known.update(origins(world))
        finally:
            world.stop()
        return found

    with ThreadPoolExecutor(2) as pool:
        script, native = pool.map(side, (False, True))
    out = {}
    for number, (theirs, ours) in enumerate(zip(script, native), 1):
        for aspect in ASPECTS:
            differs = [line for line in difflib.ndiff(theirs[aspect], ours[aspect]) if line[:2] in ("- ", "+ ")]
            if aspect == "files":
                differs = [re.sub(r" ([0-9a-f]{12})$", lambda m: " " + known.get(m[1], "(written here)"), line)
                           for line in differs]
            if differs:
                out.setdefault("step %d" % number, {})[aspect] = differs
    return out


def patched():
    """tests/test_rust_install.py's helpers over the builds these proofs found. Codex is found and started by each side's
    own code, so its two stand-ins stay out: the stand-in is a program here."""
    own = {name: body for name, body in proofs.STAND_INS.items() if name not in ("Get-CodexCli", "Invoke-Codex")}
    return mock.patch.multiple(proofs, RELEASE={"standard": BUILDS, "advanced": BUILDS}, STAND_INS=own,
                               PROBE=BUILDS / "examples" / "probe.exe")


@unittest.skipIf(SKIP, SKIP or "")
class NativeInstallation(unittest.TestCase):
    maxDiff = None

    def test_the_two_differ_where_it_is_written_down_and_nowhere_else(self):
        known = json.loads(DATA.read_text(encoding="utf-8"))
        self.assertEqual(list(known), list(SCENARIOS))
        for name, found, _took in compared(list(SCENARIOS)):
            with self.subTest(name):
                if isinstance(found, Exception):
                    raise found
                self.assertEqual(found, known[name]["differences"])
                self.assertEqual(bool(known[name]["why"]), bool(found), "a difference has its reason")

    def test_a_script_that_holds_the_lock_lets_the_setup_program_in_and_has_it_back(self):
        """What an older version's Install another version meets: its script holds the installer's lock, and holds it
        again, once, when the call returns. ReleaseMutex refuses a thread that does not."""
        with tempfile.TemporaryDirectory(prefix="car-native-install-", ignore_cleanup_errors=True) as folder, patched():
            world = World(Path(folder), True)
            self.addCleanup(world.stop)
            text = PICK.replace("<script>", str(world.stage("new") / "install" / "install.ps1").replace("'", "''"))
            text = text.replace("<lock>", world.lock)
            script = world.folder / "pick.ps1"
            script.write_text(text, encoding="utf-8-sig")
            code, said = world.run([str(proofs.POWERSHELL), "-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy",
                                    "Bypass", "-File", str(script)], {})
            self.assertEqual(code, 0, said)
            self.assertIn("Installed and running.", said)
            self.assertIn("released", said)
            self.assertNotIn("held twice", said)
            self.assertTrue(world.running())
            world.stop()


@unittest.skipIf(SKIP, SKIP or "")
class Starts(unittest.TestCase):
    """What the setup program starts, once an updater or a person has started it out of the temporary folder. A program
    nobody knows that runs out of there is what a security program stops, and so are a console and a compiler."""

    maxDiff = None
    NEVER = ("cmd.exe", "powershell.exe", "pwsh.exe", "csc.exe", "cvtres.exe")

    @contextlib.contextmanager
    def pc(self):
        with tempfile.TemporaryDirectory(prefix="car-native-starts-", ignore_cleanup_errors=True) as folder, patched():
            world = World(Path(folder).resolve(), False)
            try:
                yield world
            finally:
                world.stop()

    def archive(self, world: World, core: bytes | None = None) -> Path:
        """This version's archive, unpacked below the PC's temporary folder, with the proof build of its setup program."""
        stage = world.stage("new")
        bin_ = stage / "payload" / "app" / "bin"
        shutil.copyfile(BUILDS / proofs.PROOF_SETUP, bin_ / "codex-auto-resume-setup.exe")
        if core is not None:
            (bin_ / "codex-auto-resume.exe").write_bytes(core)
        there = world.folder / "temp" / "unpacked"
        stage.rename(there)
        return there

    def handed_over(self, world: World, archive: Path, *words: str) -> tuple:
        """(code, the setup log's lines, every program that was started, the setup program first)."""
        setup = archive / "payload" / "app" / "bin" / "codex-auto-resume-setup.exe"
        code, _, starts = self.started(world, setup, "-Handover", *words)
        log = (world.folder / "temp" / "CodexAutoResume-Setup.log").read_text(encoding="utf-8-sig").splitlines()
        return code, log, starts

    def started(self, world: World, program: Path, *words: str) -> tuple:
        """(code, what it said, every program that was started, itself first)."""
        output = world.folder / "said.txt"
        # A file, not a pipe: the watcher it leaves running keeps nobody waiting for its end.
        with open(output, "wb") as said:
            code, starts = process_starts.recorded(
                [str(program), *words], 900, cwd=str(world.folder), stdin=subprocess.DEVNULL, stdout=said,
                stderr=subprocess.STDOUT, creationflags=proofs.NO_WINDOW,
                env=world.env(CAR_PROOF_LOCK=world.lock, CAR_PROOF_ANSWERS="1", CODEX_AUTO_RESUME_OUTSIDE="1"))
        self.assertEqual(Path(starts[0]), program)
        return code, output.read_text(encoding="utf-8-sig", errors="replace").splitlines(), starts

    def one_file(self, world: World) -> Path:
        """This version's one-file Setup around its archive, where a download stands."""
        import setup_native
        stage = world.stage("new")
        archive = world.folder / "CodexAutoResume-new.zip"
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=1) as bundle:
            for path in sorted(stage.rglob("*")):
                if path.is_file():
                    bundle.write(path, path.relative_to(stage).as_posix())
        return setup_native.build(archive, world.folder / "Downloads", "standard", NEW)

    @unittest.skipUnless(shutil.which("cargo"), "the Rust toolchain is not available")
    def test_the_one_file_setup_updates_in_its_own_process(self):
        """The archive stays as it was: its Install.cmd is there for a person, and nobody starts it here."""
        with self.pc() as world:
            self.assertEqual(world.step("old", "-Silent", {})["code"], ["0"])
            setup = self.one_file(world)
            code, lines, starts = self.started(world, setup, "-Silent")
            said = "\n".join(lines + starts)
            self.assertEqual(code, 0, said)
            self.quiet(world, starts, said)
            self.assertNotIn(str(setup), starts[1:], said)
            self.assertIn("unpacking CodexAutoResume-new.zip into", lines[0])
            self.assertIn("Updated. Your settings and pending recoveries were kept.", lines, said)
            self.assertEqual(lines[-1], "", said)
            self.assertEqual([each.name for each in (world.folder / "temp").glob("CodexAutoResume-Setup-*")], [], said)
            self.assertTrue((world.home / "app" / "new-only.txt").is_file(), said)
            self.assertTrue(world.running(), said)

    def alone(self) -> None:
        """A home's claim reads this PC's own Add or remove programs, and an installation there forbids a second one."""
        import winreg
        for name in ("CodexAutoResume", "CodexAutoResumeAdvanced"):
            try:
                winreg.OpenKey(winreg.HKEY_CURRENT_USER,
                               r"Software\Microsoft\Windows\CurrentVersion\Uninstall" + "\\" + name).Close()
            except FileNotFoundError:
                continue
            self.skipTest("this PC has an installation of its own")

    def out_of_temp(self, world: World, starts: list) -> list:
        temp = world.folder / "temp"
        return [str(Path(each).relative_to(temp)) for each in starts[1:] if Path(each).is_relative_to(temp)]

    def quiet(self, world: World, starts: list, said: str) -> None:
        self.assertEqual(self.out_of_temp(world, starts), [], said)
        self.assertEqual([each for each in starts if Path(each).name.lower() in self.NEVER], [], said)

    def test_an_update_starts_no_program_out_of_the_temporary_folder(self):
        with self.pc() as world:
            self.assertEqual(world.step("old", "-Silent", {})["code"], ["0"])
            code, log, starts = self.handed_over(world, self.archive(world), "update", "-Silent")
            said = "\n".join(log + starts)
            self.assertEqual(code, 0, said)
            self.quiet(world, starts, said)
            core = str(world.home / "app" / "bin" / "codex-auto-resume.exe").lower()
            self.assertIn(core, [each.lower() for each in starts], said)
            self.assertTrue((world.home / "app" / "new-only.txt").is_file(), said)
            self.assertTrue(world.running(), said)

    def test_a_first_installation_starts_none_either(self):
        self.alone()
        with self.pc() as world:
            code, log, starts = self.handed_over(world, self.archive(world), "install", "-Silent")
            said = "\n".join(log + starts)
            self.assertEqual(code, 0, said)
            self.quiet(world, starts, said)
            self.assertTrue(world.running(), said)

    def test_a_new_core_that_windows_does_not_start_leaves_the_installed_version_running(self):
        """The file is there and is no program, which Windows refuses as it refuses one a security program holds."""
        with self.pc() as world:
            self.assertEqual(world.step("old", "-Silent", {})["code"], ["0"])
            before = {name: tree(world.home / name, world.lock) for name in ("app", "runtime")}
            entry = world.registered()
            code, log, starts = self.handed_over(world, self.archive(world, b"not a program"), "update", "-Silent")
            said = "\n".join(log + starts)
            self.assertEqual(code, 1, said)
            self.quiet(world, starts, said)
            refused = [index for index, line in enumerate(log) if "codex-auto-resume.exe: Windows could not start it" in line]
            self.assertEqual(len(refused), 1, said)
            self.assertIn("Nothing was changed: the version installed here is as it was and goes on.", log[refused[0] + 1])
            self.assertGreater(refused[0], next(index for index, line in enumerate(log) if "Its watcher was started again" in line))
            self.assertEqual({name: tree(world.home / name, world.lock) for name in ("app", "runtime")}, before, said)
            self.assertEqual(world.registered(), entry, said)
            self.assertTrue(world.running(), said)
            self.assertEqual(world.running_as(), "rust", said)

    def test_a_first_installation_whose_core_windows_does_not_start_leaves_no_program(self):
        self.alone()
        with self.pc() as world:
            code, log, starts = self.handed_over(world, self.archive(world, b"not a program"), "install", "-Silent")
            said = "\n".join(log + starts)
            self.assertEqual(code, 1, said)
            self.quiet(world, starts, said)
            self.assertIn("Nothing was installed or changed.", said)
            self.assertEqual([name for name in ("app", "runtime") if (world.home / name).exists()], [], said)
            self.assertFalse(world.running(), said)


def compared(names: list):
    """(name, its differences or what went wrong, seconds), three scenarios at a time."""
    def one(name: str) -> tuple:
        started = time.monotonic()
        with tempfile.TemporaryDirectory(prefix="car-native-install-", ignore_cleanup_errors=True) as folder:
            try:
                # By its long name: under a short one (RUNNER~1) the last script did not always find what it had kept.
                return name, both(name, Path(folder).resolve()), time.monotonic() - started
            except Exception as error:  # noqa: BLE001 - said for this one, and the others go on
                return name, error, time.monotonic() - started

    with patched(), ThreadPoolExecutor(3) as pool:
        yield from pool.map(one, names)


def write(names: list) -> None:
    known = json.loads(DATA.read_text(encoding="utf-8")) if DATA.is_file() else {}
    for name, found, took in compared(names or list(SCENARIOS)):
        print("%5.0f s  %s: %s" % (took, name, found if isinstance(found, Exception) else sorted(found) or "the same"),
              flush=True)
        if isinstance(found, Exception):
            continue
        known[name] = {"why": known.get(name, {}).get("why", "") if found else "", "differences": found}
        DATA.write_text(json.dumps({key: known[key] for key in SCENARIOS if key in known}, indent=1, ensure_ascii=False)
                        + "\n", encoding="utf-8", newline="\n")


if __name__ == "__main__" and sys.argv[1:2] == ["--write"]:
    write(sys.argv[2:])
    raise SystemExit(0)


if __name__ == "__main__":
    unittest.main()
