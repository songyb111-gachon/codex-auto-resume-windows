"""The SystemOutside seams of the command line that answered the trait's defaults - the app's pairing,
whether the app runs, the Restart Manager, the history, the engine's signature, the power stop and the Dashboard's
openers, and the watcher's lines on stderr - against v0.6.26.

Each case runs one command line through the reference (v0.6.26's `cli.main` on the tag's package) and through
car-core-stub's `cli` entry (car-bin's `SystemOutside`), in one scratch profile with one planted engine (diffs_coreport's
base: car-fake-codex in `<profile>\\OpenAI\\Codex\\bin\\<hex>\\codex.exe`, named with `--codex-exe`).

The reference's real-engine guard stays on (refguard.py); where a seam is a process lookup, the reference hands its own
(refguard's documented way, never its discovery mode): `pairing.processes_named` is the tag's own lookup with every row
outside this case's scratch profile left out - as the stub's guard (CAR_NO_REAL_ENGINE) leaves this PC's Codex out of
its list - `package_roots` none, `process_identity` and `resource_users` the tag's own refused outside the profile.
The registry's two reads (`startup.current_value`, `startup.protocol_value`) answer "not registered" on the reference,
as the stub's private registry does. Windows' toast is a recorder on the reference and refused-and-counted on the stub
(CAR_NO_REAL_TOAST); the Dashboard's start is a recorder on the reference (`subprocess.Popen` of ui/tray/dashboard.py,
its hand-over none) and refused-and-recorded on the stub (CAR_NO_REAL_LAUNCH); no power action is reachable on either
(CAR_NO_POWER_ACTION, CAR_NO_REAL_POWER).

Where the app "runs", it is a copy of car-fake-codex started as `<profile>\\WindowsApps\\OpenAI.Codex_1.0.0.0_x64__
2p2nqsd0c76g0\\app\\ChatGPT.exe` (ProgramW6432 is the profile on both sides): the Store app's main at the place the
pairing reads, with no server of its own, ended when the case ends.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import unittest

from rustdiff import core, diffs, intended, reference
from rustdiff.diffs_coreport import CliEngineBase, fake_binary

PUBLISHER = "2p2nqsd0c76g0"
# The last installer that was a script, whose closing block read the doctor's answer. The setup program says the same
# lines (car-deploy's contract `qualified_results_and_notices`).
RUST_INSTALL = core.ROOT / "tests" / "data" / "last_script_installer.ps1"


def setup_last_words(code: int, lines: list) -> str:
    """The last script installer's closing block, from the health check to the last word, with its setup answering
    the doctor's exit code and lines given - test_doctor_engine_elsewhere SetupsLastWordTests.last_words, on the Rust
    core's installer and the Rust core's doctor."""
    from test_installer import VOICE, block
    from test_setup_words import RepairIsToldFromUpdateTests, run_powershell
    said = ", ".join("'%s'" % line.replace("'", "''") for line in lines)
    stubs = ("function Invoke-Setup { param([string[]]$Arguments)\n"
             "    $code = 0\n"
             "    if ($Arguments[0] -eq 'doctor') {\n"
             "        $script:SetupLines = New-Object System.Collections.Generic.List[string]\n"
             "        foreach ($line in @(%s)) { $script:SetupLines.Add([string]$line) }\n"
             "        $code = %d\n"
             "    }\n"
             "    $global:LASTEXITCODE = $code; return $code }\n" % (said, code)
             + "function Open-ClosedDashboard { param([switch]$Updated) }\n")
    script = ("$script:Failed = $false\n$upgrade = $true\n$repair = $true\n$watcherUnconfirmed = $false\n"
              "$previousWatcherStillRunning = $false\n"
              + block(RUST_INSTALL.read_text(encoding="utf-8"), RepairIsToldFromUpdateTests.START,
                      RepairIsToldFromUpdateTests.END))
    return run_powershell(VOICE + stubs + script)

# The reference's command line with the lookups handed as the module docstring says; argv[1] is the scratch profile.
CLI = r'''
import os
import sys
from codex_auto_resume import config
if config.installed_home() is not None:
    raise SystemExit("the reference must run from a source tree, never an installed one")
PROFILE = os.path.normcase(os.path.realpath(sys.argv.pop(1)))


def inside(path):
    try:
        return isinstance(path, str) and os.path.normcase(os.path.realpath(path)).startswith(PROFILE + os.sep)
    except (OSError, ValueError):
        return False


from codex_auto_resume.domain.errors import AdapterError
from codex_auto_resume.codex import pairing
from codex_auto_resume.commands import status
LISTED = os.path.join(PROFILE, "processes.txt")


def processes_named(names, families=()):
    """The case's stand-in list (seat guardfix's CAR_NO_REAL_PROCESSES format), as the stub reads it: one process a line,
    pid, parent, name, path, created, family; none where the file is not there."""
    wanted, kin = {str(name).casefold() for name in names}, {str(each).casefold() for each in families}
    found = []
    try:
        lines = open(LISTED, encoding="utf-8").read().splitlines()
    except OSError:
        return found
    for line in lines:
        pid, parent, name, path, created, family = (line.split("\t") + [""] * 6)[:6]
        if name.casefold() in wanted or (family and family.casefold() in kin):
            found.append({"pid": int(pid), "parent": int(parent), "path": path or None,
                          "created": int(created) if created else None, "family": family or None})
    return found


pairing.processes_named = processes_named
pairing.package_roots = lambda family: []
_identity = pairing.process_identity.__car_refguard_original__


def process_identity(pid):
    held = _identity(pid)
    if not inside(held.get("path")):
        raise AdapterError("process_identity_unavailable")
    return held


pairing.process_identity = process_identity
_users = status.resource_users.__car_refguard_original__


def resource_users(path, *more):
    if not all(inside(str(each)) for each in (path, *more)):
        raise AdapterError("refused outside the scratch profile")
    return _users(path, *more)


status.resource_users = resource_users
pairing.resource_users = resource_users
from codex_auto_resume.codex import transport
transport.resource_users = resource_users
from codex_auto_resume import startup
startup.current_value = lambda: None
startup.protocol_value = lambda: None
from codex_auto_resume import notify
shown = []


def _show(content, silent=False):
    shown.append(dict(content).get("title"))
    return True


notify.show_content = _show
started = []
from codex_auto_resume.ui.tray import dashboard


class _Popen:
    def __init__(self, argv, **_options):
        started.append(list(argv))


import types
_standin = types.ModuleType("subprocess")
_standin.__dict__.update({name: value for name, value in dashboard.subprocess.__dict__.items()
                          if not name.startswith("__")})
_standin.Popen = _Popen
dashboard.subprocess = _standin
dashboard.handover.hand_over = lambda *a, **k: False
from codex_auto_resume import cli
code = cli.main(sys.argv[1:])
sys.stderr.write("TOASTS %d\n" % len(shown))
sys.stderr.write("STARTED %s\n" % __import__("json").dumps(started))
sys.exit(code)
'''

# A process's own id, which a log line may name ("watcher started (pid 4321, ...)").
PID = re.compile(r"pid \d+")
# The tag's own process lookup, kept to the scratch profile: the facts the stand-in list is written from.
LIST = r'''
import json, os, sys
from codex_auto_resume.codex import pairing
profile = os.path.normcase(os.path.realpath(sys.argv[1]))
rows = pairing.processes_named.__car_refguard_original__(pairing.INVENTORY_NAMES, pairing.INVENTORY_FAMILIES)
print(json.dumps([row for row in rows if isinstance(row.get("path"), str)
                  and os.path.normcase(os.path.realpath(row["path"])).startswith(profile + os.sep)]))
'''

STAMP = re.compile(r"^\[\d{4}-\d\d-\d\d \d\d:\d\d:\d\d\] (\([a-z_-]+, pid \d+\) )?")


class OutsideBase(CliEngineBase):
    """diffs_coreport's base with the lookups handed on the reference, the launch and power guards on the stub."""

    app = None

    @staticmethod
    def homed(line: str, home: Path) -> str:
        """`line` with the side's home as `<home>`, in both its spellings (diffs.spellings)."""
        for path in diffs.spellings(home):
            line = line.replace(path, "<home>")
        return line

    def setUp(self):
        super().setUp()
        self.addCleanup(self.close_app)
        self.saved = os.environ.get("ProgramW6432")
        os.environ["ProgramW6432"] = str(self.place)
        self.addCleanup(self.restore)

    def restore(self):
        if self.saved is None:
            os.environ.pop("ProgramW6432", None)
        else:
            os.environ["ProgramW6432"] = self.saved

    def environment(self) -> dict:
        found = super().environment()
        found.update({"ProgramW6432": str(self.place), "CAR_NO_REAL_LAUNCH": str(self.place / "launches.txt"),
                      "CAR_NO_REAL_POWER": str(self.place / "power.txt"),
                      # Process guards (no-ops on a tree without them): the stub's process list is the case's
                      # stand-in file, written from the planted processes' own facts (`list_processes`).
                      "CAR_NO_REAL_PROCESSES": str(self.place / "processes.txt"),
                      "CAR_NO_REAL_SECRETS": "1", "CAR_NO_REAL_NETWORK": "1"})
        return found

    def open_app(self):
        """The Store app's main, running with no server of its own."""
        folder = self.place / "WindowsApps" / ("OpenAI.Codex_1.0.0.0_x64__" + PUBLISHER) / "app"
        folder.mkdir(parents=True, exist_ok=True)
        shutil.copy2(fake_binary(), folder / "ChatGPT.exe")
        (folder / "fake.json").write_text(json.dumps({"answers": {}}), encoding="utf-8")
        self.app = subprocess.Popen([str(folder / "ChatGPT.exe"), "app-server", "--stdio"], stdin=subprocess.PIPE,
                                    stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                    creationflags=core.NO_WINDOW)
        self.list_processes(1)

    def serve_app(self, server: Path):
        """The Store app's main running `server` as its child: a copy of cmd.exe at the main's place, which starts the
        server (car-fake-codex, `app-server --stdio`) and waits for it; both end when the case closes its stdin."""
        folder = self.place / "WindowsApps" / ("OpenAI.Codex_1.0.0.0_x64__" + PUBLISHER) / "app"
        folder.mkdir(parents=True, exist_ok=True)
        shell = Path(os.environ.get("ComSpec") or Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32" /
                     "cmd.exe")
        shutil.copy2(shell, folder / "ChatGPT.exe")
        if not server.exists():
            server.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(fake_binary(), server)
            (server.parent / "fake.json").write_text(json.dumps({"answers": {}}), encoding="utf-8")
        self.app = subprocess.Popen([str(folder / "ChatGPT.exe"), "/d", "/c", subprocess.list2cmdline(
            [str(server), "app-server", "--stdio"])], stdin=subprocess.PIPE, stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL, creationflags=core.NO_WINDOW)
        self.list_processes(2)

    def list_processes(self, count: int):
        """Wait until the tag's own lookup sees `count` planted processes; write them as the stand-in list."""
        import time
        for _ in range(100):
            done = reference.run(LIST, str(self.place), profile=self.place)
            rows = json.loads(done.stdout or b"[]")
            if len(rows) >= count:
                break
            time.sleep(0.2)
        self.assertEqual(len(rows), count, rows)
        text = "".join("%d\t%d\t%s\t%s\t%s\t%s\n" % (row["pid"], row["parent"], Path(row["path"]).name, row["path"],
                                                        "" if row["created"] is None else row["created"],
                                                        row["family"] or "") for row in rows)
        (self.place / "processes.txt").write_text(text, encoding="utf-8")

    def close_app(self):
        (self.place / "processes.txt").unlink(missing_ok=True)
        if self.app is not None:
            try:
                self.app.stdin.close()
            except OSError:
                pass
            self.app.kill()
            self.app.wait(timeout=30)
            self.app = None

    def both(self, *argv, named=True, quiet=True):
        """(reference, rust): code, stdout lines, log lines, stderr lines, toasts and starts, each side on its own
        home."""
        (self.place / "codex").mkdir(exist_ok=True)
        out = []
        for side, home in zip(("reference", "rust"), self.homes()):
            words = ["--home", str(home), "--codex-home", str(self.place / "codex")]
            if quiet:
                words.append("--quiet")
            if named:
                words += ["--codex-exe", str(self.engine)]
            words += list(argv)
            if side == "reference":
                done = reference.run(CLI, str(self.place), *words, profile=self.place)
                found = re.findall(rb"TOASTS (\d+)", done.stderr)
                toasts = int(found[-1]) if found else None
                found = re.findall(rb"STARTED (.*)", done.stderr)
                starts = [subprocess.list2cmdline(each) for each in json.loads(found[-1])] if found else None
            else:
                for record in ("toasts.txt", "launches.txt"):
                    (self.place / record).unlink(missing_ok=True)
                done = core.stub("cli", *words, environment=self.environment(), cwd=self.place)
                record = self.place / "toasts.txt"
                toasts = len(record.read_text(encoding="utf-8").splitlines()) if record.exists() else 0
                record = self.place / "launches.txt"
                starts = [line.split("\t", 1)[1] for line in record.read_text(encoding="utf-8").splitlines()
                          if line.startswith("start\t")] if record.exists() else []
            err = [line for line in self.lines(done.stderr, home)
                   if not line.startswith(("TOASTS ", "STARTED "))]
            starts = None if starts is None else [self.homed(line, home) for line in starts]
            out.append({"code": done.returncode, "out": self.lines(done.stdout, home), "toasts": toasts,
                        "starts": starts, "log": [PID.sub("pid N", line) for line in self.log(home)], "stderr": [PID.sub("pid N", STAMP.sub("", line)) for line in err if STAMP.match(line)],
                        "err": done.stderr[-3000:]})
        return out


class PairingDiff(OutsideBase):
    """(a) `_app_paired`: the ChatGPT app's line of `status` and `doctor`, the doctor's code and last word, with the app
    closed and with the app's main running and no server of the planted engine."""

    def test_the_app_closed(self):
        for command in ("status", "doctor"):
            with self.subTest(command):
                theirs, mine = self.both(command)
                self.assertEqual((mine["code"], mine["out"]), (theirs["code"], theirs["out"]), mine["err"])
                self.assertEqual(mine["log"], theirs["log"])
        self.assertIn("ChatGPT app      : not running (not a problem: recoveries wait until it opens)", theirs["out"])

    def test_the_app_running_with_no_server_of_the_engine(self):
        self.open_app()
        for command in ("status", "doctor"):
            with self.subTest(command):
                theirs, mine = self.both(command)
                self.assertEqual((mine["code"], mine["out"]), (theirs["code"], theirs["out"]), mine["err"])
                self.assertEqual(mine["log"], theirs["log"])
        self.assertIn("ChatGPT app      : running, but its Codex server could not be matched", theirs["out"])
        self.assertEqual(theirs["code"], 1)
        self.assertEqual(theirs["out"][-1],
                         "health check     : problem - ChatGPT app : running, but its Codex server could not be matched")

    def codex_home(self):
        """A Codex home with its three databases (codexsim), so that the history check passes."""
        import sys
        sys.path.insert(0, str(core.ROOT / "tests"))
        import codexsim
        codexsim.CodexHome(self.place / "codex")

    def test_the_app_serving_the_engine_found(self):
        """The app's main runs the engine found as its server: paired on both sides, the doctor's OK."""
        self.codex_home()
        self.serve_app(self.engine)
        for command in ("status", "doctor"):
            with self.subTest(command):
                theirs, mine = self.both(command)
                self.assertEqual((mine["code"], mine["out"]), (theirs["code"], theirs["out"]), mine["err"])
                self.assertEqual(mine["log"], theirs["log"])
        said = [line for line in theirs["out"] if line.startswith("ChatGPT app")]
        self.assertTrue(said and said[0].startswith("ChatGPT app      : main pid "), theirs["out"])
        self.assertEqual(theirs["code"], 0, theirs["out"])

    def test_the_app_serving_an_unsigned_engine_of_its_package(self):
        """test_doctor_engine_elsewhere's `test_an_unofficial_one_still_warns` on real processes: the app serves an
        engine in its own package that OpenAI did not sign, beside the engine found in bin - unmatched on both sides,
        the doctor's exit 1 and the problem as its last line (what install.ps1's last word warns of)."""
        self.codex_home()
        package = self.place / "WindowsApps" / ("OpenAI.Codex_1.0.0.0_x64__" + PUBLISHER) / "app" / "resources" / \
            "codex.exe"
        self.serve_app(package)
        for command in ("status", "doctor"):
            with self.subTest(command):
                theirs, mine = self.both(command)
                self.assertEqual((mine["code"], mine["out"]), (theirs["code"], theirs["out"]), mine["err"])
                self.assertEqual(mine["log"], theirs["log"])
        self.assertIn("ChatGPT app      : running, but its Codex server could not be matched", theirs["out"])
        self.assertEqual(theirs["code"], 1)
        self.assertEqual(theirs["out"][-1],
                         "health check     : problem - ChatGPT app : running, but its Codex server could not be matched")
        # SetupsLastWordTests.test_an_unofficial_one_still_warns: the Rust installer's last word on what
        # the Rust core's doctor answered warns, and names the doctor's problem in place of "Nothing else to do.".
        said = setup_last_words(mine["code"], mine["out"])
        self.assertIn("[!]  The health check reported a problem", said)
        self.assertIn("The health check found a problem: ChatGPT app : running, but its Codex server could not be "
                      "matched", said)
        self.assertNotIn("Nothing else to do.", said)



class AppRunningNowDiff(OutsideBase):
    """(b) `app_running_now()`: a doctor whose engine is not found - with the app closed it waits for the app (no
    failure), with the app's main running it fails on the engine and stops there."""

    def test_no_engine_with_the_app_closed_and_running(self):
        for running in (False, True):
            with self.subTest(running=running):
                if running:
                    self.open_app()
                theirs, mine = self.both("doctor", named=False)
                self.assertEqual((mine["code"], mine["out"]), (theirs["code"], theirs["out"]), mine["err"])
                self.assertEqual(mine["log"], theirs["log"])
                self.assertEqual(theirs["out"][0].startswith("codex.exe        : FAIL ("), running, theirs["out"])



class RestartManagerDiff(OutsideBase):
    """(c) `resource_users(probe)`: a doctor whose Codex home has the coordination lock file, held by nobody and held
    open by a process of the case's own; and one whose home has none."""

    def test_the_lock_file_free_held_and_missing(self):
        lock = self.place / "codex" / "thread-writer-locks"
        for case in ("missing", "free", "held"):
            with self.subTest(case):
                for home in self.homes():
                    shutil.rmtree(home, ignore_errors=True)
                holder = None
                if case != "missing":
                    lock.mkdir(parents=True, exist_ok=True)
                    (lock / ".coordination.lock").write_bytes(b"")
                if case == "held":
                    holder = open(lock / ".coordination.lock", "rb")
                try:
                    theirs, mine = self.both("doctor")
                finally:
                    if holder is not None:
                        holder.close()
                self.assertEqual((mine["code"], mine["out"]), (theirs["code"], theirs["out"]), mine["err"])
                said = [line for line in theirs["out"] if line.startswith("restart manager")]
                self.assertEqual(said, ["restart manager  : skipped (no coordination lock file)"] if case == "missing"
                                 else ["restart manager  : ok"], theirs["out"])



class HistoryDiff(OutsideBase):
    """(d) `app.source().latest_failures(now - 60)`: a doctor on a Codex home with no database, with Codex's three
    (codexsim), with a state database and no history yet (HistoryNotYet), and with a history file that is no database."""

    def test_homes_readable_not_yet_and_refused(self):
        import sys
        sys.path.insert(0, str(core.ROOT / "tests"))
        import codexsim
        codex = self.place / "codex"
        for case in ("empty", "readable", "not_yet", "damaged"):
            with self.subTest(case):
                shutil.rmtree(codex, ignore_errors=True)
                codex.mkdir(parents=True)
                for home in self.homes():
                    shutil.rmtree(home, ignore_errors=True)
                if case != "empty":
                    codexsim.CodexHome(codex)
                if case == "not_yet":
                    (codex / "thread_history_1.sqlite").unlink()
                if case == "damaged":
                    (codex / "thread_history_1.sqlite").write_bytes(b"not a database" * 64)
                theirs, mine = self.both("doctor")
                self.assertEqual((mine["code"], mine["out"]), (theirs["code"], theirs["out"]), mine["err"])
                said = [line for line in theirs["out"] if line.startswith("local history")]
                self.assertEqual(len(said), 1, theirs["out"])
                if case == "readable":
                    self.assertEqual(said, ["local history    : readable"])
                if case == "not_yet":
                    self.assertEqual(said, ["local history    : not created yet (Codex makes it with the first saved "
                                            "conversation)"])



# install.ps1's probe of v0.6.26 (src/setup/python/install.ps1, #58), with the answer it judges printed.
TRUSTED = r'''
import sys
from codex_auto_resume.codex.pairing import official_engine
answer = official_engine(sys.argv[1])
print(repr(answer))
sys.exit(0 if answer == (True, 'openai_signature') else 1)
'''


class EngineTrustedDiff(OutsideBase):
    """(e) `engine-trusted PATH`, which install.ps1 runs where v0.6.26 ran `official_engine` through Python: the exit
    code for a path with nothing there, a folder, a file at the official location (official, but not by signature: 1),
    an unsigned program, a program signed by another publisher, and a unicode path. The product's own program
    (codex-auto-resume.exe) answers: it reads the signature and starts nothing."""

    def product(self) -> Path:
        return core.target_dir() / "release" / "codex-auto-resume.exe"

    def test_paths_that_are_not_trusted(self):
        if not self.product().is_file():
            raise AssertionError("not built: codex-auto-resume.exe (run.py --build)")
        unsigned = self.place / "unsigned.exe"
        shutil.copy2(fake_binary(), unsigned)
        other = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32" / "WindowsPowerShell" / "v1.0" / (
            "powershell.exe")
        unicode = self.place / "é中" / "codex.exe"
        unicode.parent.mkdir()
        shutil.copy2(fake_binary(), unicode)
        cases = {"missing": self.place / "nothing" / "codex.exe", "folder": self.place,
                 "official_location": self.engine, "unsigned": unsigned, "other_signer": other, "unicode": unicode}
        environment = self.environment()
        for name, path in cases.items():
            with self.subTest(name):
                theirs = reference.run(TRUSTED, str(path), profile=self.place)
                mine = subprocess.run([str(self.product()), "engine-trusted", str(path)], capture_output=True,
                                      env=environment, cwd=self.place, creationflags=core.NO_WINDOW, timeout=120)
                self.assertEqual(mine.returncode, theirs.returncode,
                                 (theirs.stdout, theirs.stderr[-500:], mine.stderr[-500:]))
                self.assertEqual(theirs.returncode, 1, theirs.stdout)
                if name == "official_location":
                    self.assertEqual(theirs.stdout.strip(), b"(True, 'official_location')")
        mine = subprocess.run([str(self.product()), "engine-trusted"], capture_output=True, env=environment,
                              cwd=self.place, creationflags=core.NO_WINDOW, timeout=120)
        self.assertEqual(mine.returncode, 2)



NONCE = "0123456789abcdef"
THREAD = "0a1b2c3d-0001-7000-8000-000000000001"


class ActivateDiff(OutsideBase):
    """(f) `activate` of a power-stop URI (notifier.activate over Control: the batch's countdown stopped, its toast),
    an open URI and a chat URI (tray.open_dashboard / open_chat: the installation's window started, or "not installed
    here"): the exit code, the log, the toasts, what was started, and the power-action file."""

    def arm(self, home, nonce=NONCE):
        import time
        now = time.time()
        (home / "config").mkdir(parents=True, exist_ok=True)
        document = {"format": "codex-auto-resume/power-action/1", "armed": {
            "nonce": nonce, "action": "sleep", "after": "all_recovered", "repeat": "once", "grace_seconds": 300,
            "armed_at": now, "since": now, "carried": [], "stop_at": None}, "shown": None, "last": None}
        (home / "config" / "power-action.json").write_text(json.dumps(document), encoding="utf-8")

    def power(self, home):
        path = home / "config" / "power-action.json"
        if not path.exists():
            return None
        text = path.read_text(encoding="utf-8")
        try:
            found = json.loads(text)
        except ValueError:
            return text
        armed = found.get("armed")
        if isinstance(armed, dict):
            found["armed"] = dict(armed, armed_at=None, since=None,
                                  stop_at=None if armed.get("stop_at") is None else "set")
        return found

    def same(self, theirs, mine):
        for key in ("code", "out", "log", "toasts", "starts"):
            self.assertEqual(mine[key], theirs[key], (key, mine["err"], theirs["err"]))

    def test_a_power_stop(self):
        uri = "codex-auto-resume:power-stop?n=%s" % NONCE
        for case in ("armed", "pressed_again", "another_batch", "nothing_armed", "damaged"):
            with self.subTest(case):
                if case != "pressed_again":
                    for home in self.homes():
                        shutil.rmtree(home, ignore_errors=True)
                        if case == "armed":
                            self.arm(home)
                        elif case == "another_batch":
                            self.arm(home, nonce="fedcba9876543210")
                        elif case == "damaged":
                            (home / "config").mkdir(parents=True)
                            (home / "config" / "power-action.json").write_text("{not json", encoding="utf-8")
                theirs, mine = self.both("activate", uri, named=False)
                if case == "pressed_again":
                    def receipt(answer):
                        return {key: answer[key] for key in ("log", "toasts")}
                    intended.held(self, case, receipt(theirs), receipt(mine), "only the first stop is announced")
                    for key in ("code", "out", "starts"):
                        self.assertEqual(mine[key], theirs[key], key)
                else:
                    self.same(theirs, mine)
                self.assertEqual(self.power(self.homes()[1]), self.power(self.homes()[0]))
                if case == "armed":
                    self.assertEqual(theirs["code"], 0, theirs["err"])
                    self.assertEqual(self.power(self.homes()[0])["armed"]["stop_at"], "set")
        self.assertFalse((self.place / "power.txt").exists(), "a power action was asked")

    def test_the_dashboard_and_the_chat(self):
        uris = {"open": "codex-auto-resume:open?page=pending", "open_settings": "codex-auto-resume:open?page=settings",
                "chat": "codex-auto-resume:chat?thread=%s" % THREAD}
        for installed in (False, True):
            for home in self.homes():
                shutil.rmtree(home, ignore_errors=True)
                home.mkdir(parents=True)
                if installed:
                    (home / "CodexAutoResumeSettings.exe").write_bytes(b"MZ")
            for name, uri in uris.items():
                with self.subTest(name, installed=installed):
                    theirs, mine = self.both("activate", uri, named=False)
                    self.same(theirs, mine)
                    self.assertEqual(theirs["code"], 0 if installed else 1, theirs["err"])
                    self.assertEqual(len(theirs["starts"]), 1 if installed else 0, theirs["starts"])



# car-watcher watchloop.rs POWER_TURNED_OFF_LINE, logged once at a watcher's start
# while CAR_NO_POWER_ACTION is set; v0.6.26 had no such switch and logs nothing of the kind.
POWER_TURNED_OFF_LINE = ("power action turned off: CAR_NO_POWER_ACTION is set for this watcher, so it never puts this PC "
                         "to sleep, hibernates it or shuts it down")


def without_power_line(lines):
    return [line for line in lines if not line.endswith(POWER_TURNED_OFF_LINE)]


class RunConsoleDiff(OutsideBase):
    """(g) `run` without `--quiet`: the watcher's log lines mirrored on stderr (`setup_logging(console=True)`), as the
    log has them; with `--quiet`, none."""

    def test_run_once_mirrors_its_log_unless_quiet(self):
        for quiet in (False, True):
            with self.subTest(quiet=quiet):
                for home in self.homes():
                    shutil.rmtree(home, ignore_errors=True)
                theirs, mine = self.both("run", "--once", named=False, quiet=quiet)
                self.assertEqual(mine["code"], theirs["code"], mine["err"])
                # Through the intended rails (beta.2 integration): one start line while CAR_NO_POWER_ACTION is
                # set (this family sets it on both sides) is the Rust watcher's alone; every other line is held equal.
                intended.held(self, "the power line in run --once's log (quiet=%s)" % quiet,
                              without_power_line(theirs["log"]) != theirs["log"],
                              without_power_line(mine["log"]) != mine["log"],
                              "O4's start line")
                self.assertEqual(without_power_line(mine["log"]), without_power_line(theirs["log"]))
                self.assertEqual(without_power_line(mine["stderr"]), without_power_line(theirs["stderr"]))
                self.assertEqual(theirs["stderr"], [] if quiet else theirs["log"], theirs["err"])
                self.assertTrue(theirs["log"], theirs["err"])


if __name__ == "__main__":
    unittest.main()
