"""measurement MW's helper and heartbeat (`codex/wmi_escape.py`'s `_role`, `_helper_main` and
`_heartbeat_main` as the v0.6.26 final has them) held to the Rust edition's: car-adv's `codex::wmi_escape` Rust route
and roles, and car-adv-bin's windowless `codex-auto-resume-measure.exe`.

Where the reference started pythonw on a two-line bootstrap with its import roots, the Rust route starts the measurement
program on its own role words: the helper as `<program> helper <workdir> <program>`, the heartbeat as `<program>
heartbeat <workdir>\\heartbeat.json`, and no bootstrap is written. Everything else is the reference's, and held so:

* MwRouteDiff - `probe()` on the Rust route (the advcodex example's `wm.probe_role`) against the reference's `probe()`
  over the same scripted stand-in (`wm.probe`, diffs_advcodex_wmi's walks): every call, in order, and the facts or what
  was raised, equal once the reference's bootstrap write is left out and its helper argv is read as the route's.
* MwRoleDiff - the roles over stand-in hands (`wm.role`): `pwsh.run`'s script, value and timeout, the sleeps after, the
  codes of every dispatch (no word, a missing argument, an unknown word, extra words), the heartbeat command line's
  tokens and quoting, and the heartbeat's record written for real in a scratch folder (fresh, stale record and .tmp, a
  missing folder, the record's name a folder, the .tmp's name a folder, a read-only record, unicode and slashed paths;
  every job word Windows can answer; pids at the edges): the files left and the class raised, equal.
* MwProgramDiff - the real programs, each in a process of its own on the same inputs: the reference's role under the
  reference's Python as its bootstrap runs it, and the built measurement program. The heartbeat's record (its own pid,
  the same job words), alive after it and ended 0 after its 30 seconds; inside a job of the test's own with
  KILL_ON_JOB_CLOSE and no breakaway (both say so, both end when the job closes); a parent killed right after the start
  (the heartbeat writes and stays); a stale record replaced; a missing folder and a record's name that is a folder (1);
  a helper whose PowerShell refuses the command line (0 at once, nothing started); every dispatch code. Only processes
  this module started are ended, by their own handles or pids.
* MwLiveTests - opt-in, as the reference's own `test_live_the_wmi_started_heartbeat_leaves_the_job_and_survives`
  (`CODEX_AR_LIVE_WMI=1`): the whole chain for real through WMI, the reference's `probe()` and the product's SystemChain
  over the program the build made; the facts a pass, and equal. Every process either chain starts is ended by it.

Alone: `cd tests && PYTHONPATH="../src;." python -X utf8 -m unittest rustdiff.diffs_advmw` (after run.py --build).
"""
from __future__ import annotations

import ctypes
from ctypes import wintypes
import json
import os
from pathlib import Path
import random
import shutil
import stat
import subprocess
import tempfile
import time
import unittest

from rustdiff import advcodex, advcodexd, advref
from rustdiff.diffs_advcodex_wmi import HEARTBEATS, SOURCES, script as walk

TAG = advcodex.TAG
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
CREATE_SUSPENDED = 0x00000004
NO_REMOTE_DEBUG = ["-X", "disable-remote-debug"]
SRC = "C:\\Product\\advanced\\src;C:\\Product\\src"
BOOT = "C:\\Temp\\car-mw-abc\\bootstrap.py"
PROGRAM_NAME = "codex-auto-resume-measure.exe"


def program() -> Path:
    named = os.environ.get("CODEX_AR_ADV_MEASURE_EXE")
    return Path(named) if named else advref.target_dir() / "release" / PROGRAM_NAME


# ------------------------------------------------------------------------------------------------ the route
def as_route(result: dict) -> dict:
    """The reference's `wm.probe` answer read as the Rust route's: no bootstrap written, the helper's argv the
    program's role words (`[L, -X, disable-remote-debug, B, "helper", S, W, L, B]` -> `[L, "helper", W, L]`)."""
    ok = result.get("ok")
    if not isinstance(ok, dict):
        return result
    calls = []
    for call in ok["calls"]:
        if call[0] == "write":
            continue
        if call[0] == "spawn":
            argv = call[1]
            assert argv[1:3] == NO_REMOTE_DEBUG and argv[4] == "helper" and argv[7] == argv[0], argv
            call = ["spawn", [argv[0], "helper", argv[6], argv[0]], call[2]]
        calls.append(call)
    return {"ok": dict(ok, calls=calls)}


class MwRouteDiff(advcodex.AdvCodexDiff):
    def test_the_rust_route_is_the_reference_chain_but_for_the_bootstrap(self):
        rng = random.Random(7240)
        scripts = [{"heartbeat": [beat]} for beat in HEARTBEATS]
        while len(scripts) < 1200:
            one = walk(rng)
            if "write" not in one:          # the Rust route writes nothing: a refused write is not a step of it
                scripts.append(one)
        profile = self.fresh("route")
        want = advcodexd.ask_reference({"world": {}, "cases": [["wm.probe", one, rng.choice(SOURCES)]
                                                               for one in scripts]}, profile)
        got = advcodex.ask_rust({"world": {}, "cases": [["wm.probe_role", one, ""] for one in scripts]}, profile)
        self.compare("route", scripts, [as_route(one) for one in want], got)
        self.assertTrue(any(one["ok"].get("facts", {}).get("survived") for one in want))
        self.assertTrue(any("raised" in one["ok"] for one in want))
        self.assertTrue(any(call[0] == "spawn" for one in got for call in one["ok"]["calls"]))
        self.assertFalse(any(call[0] == "write" for one in got for call in one["ok"]["calls"]))


# ------------------------------------------------------------------------------------------------ the roles
REFERENCE_ROLES = r'''
import json, os, subprocess, sys, types
from pathlib import Path
request = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
from codex_auto_resume import pwsh, startup
from codex_auto_resume.win import kernel
from codex_auto_resume_advanced.codex import wmi_escape
MARK = "\x1f"
real_quote = startup.quote_argument
real_getpid = os.getpid
results = []
for case in request["cases"]:
    if case[0] == "quote":
        results.append({"ok": " ".join(real_quote(token) for token in case[1])})
        continue
    argv, world = case[1], case[2] or {}
    answers = list(world.get("pwsh") or [])
    log = []

    def run(script, values, *, timeout):
        log.append(["pwsh", script, dict(values), float(timeout)])
        answer = answers.pop(0) if len(answers) > 1 else (answers[0] if answers else 0)
        if answer == "raise":
            raise pwsh.PowerShellError("stand-in")
        if answer == "timeout":
            raise subprocess.TimeoutExpired("powershell", timeout)
        return answer

    context = dict(world.get("context") or {})
    held = (pwsh.run, wmi_escape.time, kernel.process_context, os.getpid, startup.quote_argument)
    pwsh.run = run
    wmi_escape.time = types.SimpleNamespace(sleep=lambda seconds: log.append(["sleep", float(seconds)]))
    kernel.process_context = lambda: dict(context)
    os.getpid = lambda: world.get("pid", 0)
    startup.quote_argument = lambda token: MARK + token + MARK
    raised = None
    try:
        # The bootstrap's own call: sys.argv[1] the role, sys.argv[2] the import roots, the rest after.
        wmi_escape._role(argv[0], argv[1], argv[2:])
        code = 0
    except Exception as error:
        code, raised = 1, type(error).__name__
    finally:
        pwsh.run, wmi_escape.time, kernel.process_context, os.getpid, startup.quote_argument = held
    tokens = None
    for entry in log:
        if entry[0] == "pwsh" and "HEARTBEAT_CMD" in entry[2]:
            tokens = entry[2]["HEARTBEAT_CMD"][1:-1].split(MARK + " " + MARK)
    results.append({"ok": {"code": code, "log": log, "raised": raised, "tokens": tokens}})
print(json.dumps({"results": results}))
'''


def ask_roles(cases: list, profile: Path) -> list:
    folder = Path(tempfile.mkdtemp(prefix="advmw-req-"))
    try:
        request = folder / "request.json"
        request.write_text(json.dumps({"cases": cases}, ensure_ascii=False), encoding="utf-8")
        done = advref.run(REFERENCE_ROLES, str(request), profile=profile, tag=TAG, timeout=900)
    finally:
        shutil.rmtree(folder, ignore_errors=True)
    if done.returncode != 0:
        raise AssertionError("the reference failed: %s" % done.stderr[-3000:].decode("utf-8", "replace"))
    return json.loads(done.stdout.decode("utf-8"))["results"]


def reference_argv(words: list) -> list:
    """The bootstrap's argv for the program's `words`: the import roots after the role, and the helper's bootstrap
    after its program (the reference's `rest` is the route's plus the bootstrap)."""
    if not words:
        return []
    role, rest = words[0], list(words[1:])
    if role == "helper" and len(rest) >= 2:
        rest = rest[:2] + [BOOT] + rest[2:]
    return [role, SRC] + rest


def reference_tokens_as_route(tokens):
    """`[L, -X, disable-remote-debug, B, "heartbeat", S, OUT]` -> the route's `[L, "heartbeat", OUT]`."""
    if tokens is None:
        return None
    assert tokens[1:3] == NO_REMOTE_DEBUG and tokens[3] == BOOT and tokens[4] == "heartbeat" and tokens[5] == SRC, tokens
    return [tokens[0], "heartbeat", tokens[6]]


def tree(root: Path) -> dict:
    """Every file and folder under `root`, its bytes as text (a record's pid is the world's, so equal)."""
    found = {}
    for path in sorted(root.rglob("*")):
        name = path.relative_to(root).as_posix()
        found[name] = "<dir>" if path.is_dir() else path.read_bytes().decode("utf-8", "replace")
    return found


def open_sharing_delete(path: Path) -> int:
    """A read handle on `path` that shares read, write and delete (as Rust's std opens a file): the caller closes it."""
    create = ctypes.WinDLL("kernel32", use_last_error=True).CreateFileW
    create.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, wintypes.LPVOID, wintypes.DWORD,
                       wintypes.DWORD, wintypes.HANDLE]
    create.restype = wintypes.HANDLE
    handle = create(str(path), 0x80000000, 0x7, None, 3, 0x80, None)      # GENERIC_READ, share all, OPEN_EXISTING
    if not handle or handle == wintypes.HANDLE(-1).value:
        raise OSError("not opened: %s" % path)
    return handle


def unlock(root: Path) -> None:
    for path in root.rglob("*"):
        try:
            os.chmod(path, stat.S_IWRITE | stat.S_IREAD)
        except OSError:
            pass


class MwRoleDiff(advcodex.AdvCodexDiff):
    def test_the_helper_and_the_dispatch(self):
        cases = []
        for words in ([], ["helper"], ["helper", "C:\\T\\w"], ["heartbeat"], ["other"], ["Helper", "w", "p"], [""],
                      ["other", "x", "y", "z"]):
            cases.append((words, {}))
        for workdir in ("C:\\Temp\\car-mw-1", "C:\\Temp\\car-mw-1\\", "C:", "C:/Temp/x y", "", "C:\\T\u00e9mp\\car",
                        "C:\\a\"b\\", "D:\\"):
            for prog in ("C:\\app\\bin\\codex-auto-resume-measure.exe", "C:\\Program Files\\x y\\m.exe", "m"):
                for answers in ([0], [3], ["raise"], ["timeout"], [-1]):
                    cases.append((["helper", workdir, prog], {"pwsh": answers}))
            cases.append((["helper", workdir, "p", "extra", "more"], {}))
        cases.append((["helper", "C:\\" + "a" * 16000, "p"], {}))
        profile = self.fresh("roles")
        want = ask_roles([["role", reference_argv(words), world] for words, world in cases], profile)
        got = advcodex.ask_rust({"world": {}, "cases": [["wm.role", words, world] for words, world in cases]}, profile)
        self.assertEqual(len(want), len(got))
        quotes = []
        for index, ((words, world), one, other) in enumerate(zip(cases, want, got)):
            label = "case %d %s %s" % (index, json.dumps(words)[:120], world)
            one, other = one["ok"], other["ok"]
            self.assertEqual(one["code"], other["code"], label)
            self.assertEqual(reference_tokens_as_route(one["tokens"]), other.get("tokens") if one["tokens"] else None,
                             label)
            self.assertEqual(len(one["log"]), len(other["log"]), label)
            for mine, theirs in zip(one["log"], other["log"]):
                if mine[0] == "pwsh":
                    self.assertEqual([mine[0], mine[1], sorted(mine[2]), mine[3]],
                                     [theirs[0], theirs[1], sorted(theirs[2]), theirs[3]], label)
                    quotes.append((label, other["tokens"], theirs[2]["HEARTBEAT_CMD"]))
                else:
                    self.assertEqual(mine, theirs, label)
        self.assertTrue(any(one["ok"]["log"] and one["ok"]["log"][-1][0] == "sleep" for one in want))
        quoted = ask_roles([["quote", tokens] for _label, tokens, _line in quotes], profile)
        for (label, _tokens, line), reference_line in zip(quotes, quoted):
            self.assertEqual(reference_line["ok"], line, label)

    def test_the_heartbeat_writes_its_record_as_the_reference(self):
        profile = self.fresh("heartbeat")
        root = profile / "files"
        layouts = {
            "fresh": {},
            "stale": {"heartbeat.json": "old", "heartbeat.json.tmp": "older"},
            "record-is-a-folder": {"heartbeat.json/": None},
            "tmp-is-a-folder": {"heartbeat.json.tmp/": None},
            "read-only-record": {"heartbeat.json!": "old"},
            # A reader that shares delete holds the record open while it is replaced, as the Rust harness's own poll of
            # it would: os.replace's MoveFileExW alone refuses (PermissionError); std's rename would retry with POSIX
            # semantics and replace it.
            "held-by-a-reader": {"heartbeat.json@": "old"},
        }
        cases = []
        contexts = [{}, {"in_job": False, "kill_on_close": False}, {"in_job": True, "kill_on_close": True},
                    {"in_job": True, "kill_on_close": False}, {"in_job": True, "kill_on_close": None},
                    {"in_job": None, "kill_on_close": None}]
        number = 0
        for layout in layouts:
            for context in contexts:
                for pid in (5150, 0, -1, 2 ** 31, 2 ** 40):
                    number += 1
                    cases.append((layout, "%d" % number, "heartbeat.json", {"context": context, "pid": pid}))
        for name in ("missing\\heartbeat.json", "\u00e9 t \u6f22\\heartbeat.json", "sub/heartbeat.json", "h.json"):
            number += 1
            cases.append(("fresh", "%d" % number, name, {"context": contexts[1], "pid": 7}))

        held = []

        def release():
            while held:
                _kernel().CloseHandle(held.pop())

        self.addCleanup(release)

        def setup():
            release()
            shutil.rmtree(root, ignore_errors=True) if not root.exists() else (unlock(root), shutil.rmtree(root))
            for layout, folder, name, _world in cases:
                base = root / folder
                base.mkdir(parents=True)
                if name.startswith("\u00e9") or name.startswith("sub/"):
                    (base / name.replace("/", "\\").rsplit("\\", 1)[0]).mkdir(parents=True, exist_ok=True)
                for entry, content in layouts[layout].items():
                    if entry.endswith("/"):
                        (base / entry[:-1]).mkdir()
                    elif entry.endswith("@"):
                        (base / entry[:-1]).write_text(content, encoding="utf-8")
                        held.append(open_sharing_delete(base / entry[:-1]))
                    elif entry.endswith("!"):
                        (base / entry[:-1]).write_text(content, encoding="utf-8")
                        os.chmod(base / entry[:-1], stat.S_IREAD)
                    else:
                        (base / entry).write_text(content, encoding="utf-8")

        def argv(folder, name):
            return ["heartbeat", str(root / folder) + "\\" + name]

        setup()
        want = ask_roles([["role", reference_argv(argv(folder, name)), world]
                          for _layout, folder, name, world in cases], profile)
        release()
        want_files = tree(root)
        setup()
        got = advcodex.ask_rust({"world": {}, "cases": [["wm.role", argv(folder, name), world]
                                                        for _layout, folder, name, world in cases]}, profile)
        release()
        got_files = tree(root)
        unlock(root)
        for index, (case, one, other) in enumerate(zip(cases, want, got)):
            label = "case %d %s" % (index, case)
            self.assertEqual([one["ok"]["code"], one["ok"]["raised"], one["ok"]["log"]],
                             [other["ok"]["code"], other["ok"]["raised"], other["ok"]["log"]], label)
        self.assertEqual(want_files, got_files)
        self.assertTrue(any(one["ok"]["raised"] == "PermissionError" for one in want))
        self.assertTrue(any(one["ok"]["raised"] == "FileNotFoundError" for one in want))
        self.assertTrue(any(one["ok"]["code"] == 0 for one in want))


# ------------------------------------------------------------------------------------------------ the real programs
class _BasicLimits(ctypes.Structure):
    _fields_ = [("per_process_user_time", ctypes.c_longlong), ("per_job_user_time", ctypes.c_longlong),
                ("flags", wintypes.DWORD), ("minimum_working_set", ctypes.c_size_t),
                ("maximum_working_set", ctypes.c_size_t), ("active_process_limit", wintypes.DWORD),
                ("affinity", ctypes.c_size_t), ("priority_class", wintypes.DWORD), ("scheduling_class", wintypes.DWORD)]


class _ExtendedLimits(ctypes.Structure):
    _fields_ = ([("basic", _BasicLimits)]
                + [(name, ctypes.c_ulonglong) for name in ("read_operations", "write_operations", "other_operations",
                                                          "read_bytes", "write_bytes", "other_bytes")]
                + [(name, ctypes.c_size_t) for name in ("process_memory_limit", "job_memory_limit",
                                                       "peak_process_memory", "peak_job_memory")])


def _kernel():
    k = ctypes.WinDLL("kernel32", use_last_error=True)
    k.CreateJobObjectW.argtypes = [wintypes.LPVOID, wintypes.LPCWSTR]
    k.CreateJobObjectW.restype = wintypes.HANDLE
    k.SetInformationJobObject.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD]
    k.SetInformationJobObject.restype = wintypes.BOOL
    k.AssignProcessToJobObject.argtypes = [wintypes.HANDLE, wintypes.HANDLE]
    k.AssignProcessToJobObject.restype = wintypes.BOOL
    k.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    k.OpenProcess.restype = wintypes.HANDLE
    k.TerminateProcess.argtypes = [wintypes.HANDLE, wintypes.UINT]
    k.TerminateProcess.restype = wintypes.BOOL
    k.CloseHandle.argtypes = [wintypes.HANDLE]
    k.CloseHandle.restype = wintypes.BOOL
    return k


class Job:
    """A job object of the test's own: KILL_ON_JOB_CLOSE and no breakaway, the shape Codex gives its MCP servers."""

    def __init__(self):
        self.k = _kernel()
        self.handle = self.k.CreateJobObjectW(None, None)
        info = _ExtendedLimits()
        info.basic.flags = 0x2000
        if not self.handle or not self.k.SetInformationJobObject(self.handle, 9, ctypes.byref(info), ctypes.sizeof(info)):
            raise OSError("no job object")

    def adopt(self, process: subprocess.Popen) -> None:
        """Assign the suspended `process` and resume it."""
        handle = self.k.OpenProcess(0x1F0FFF, False, process.pid)
        try:
            if not handle or not self.k.AssignProcessToJobObject(self.handle, handle):
                raise OSError("not assigned")
            ntdll = ctypes.WinDLL("ntdll")
            ntdll.NtResumeProcess(wintypes.HANDLE(handle))
        finally:
            if handle:
                self.k.CloseHandle(handle)

    def close(self) -> None:
        if self.handle:
            self.k.CloseHandle(self.handle)
            self.handle = None


def terminate_pid(pid: int) -> None:
    """End a process this module's own child started (a killed parent's heartbeat), by its pid."""
    k = _kernel()
    handle = k.OpenProcess(0x0001, False, pid)
    if handle:
        try:
            k.TerminateProcess(handle, 1)
        finally:
            k.CloseHandle(handle)


BOOTSTRAP = ("import os, sys\n"
             "sys.path[:0] = sys.argv[2].split(os.pathsep)\n"
             "from codex_auto_resume_advanced.codex import wmi_escape\n"
             "wmi_escape._role(sys.argv[1], sys.argv[2], sys.argv[3:])\n")


def reference_command(words: list) -> list:
    """The reference role as its bootstrap runs it, on the reference's Python, with the tag's import roots."""
    trees = advref.trees(TAG)
    roots = os.pathsep.join(str(each) for each in trees)
    argv = reference_argv(words)
    if len(argv) >= 2:
        argv[1] = roots
    return advref.reference.command(BOOTSTRAP, *argv, paths=trees)


def rust_command(words: list) -> list:
    return [str(program()), *words]


PARENT = r'''
import subprocess, sys, time
child = subprocess.Popen(sys.argv[1:], creationflags=0x08000000, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                         stderr=subprocess.DEVNULL, close_fds=True)
print(child.pid, flush=True)
time.sleep(120)
'''


class MwProgramDiff(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        if not program().is_file():
            raise unittest.SkipTest("the measurement program is not built: run.py --build (car-adv-bin)")
        advref.package(TAG)
        cls.root = Path(tempfile.mkdtemp(prefix="advmw-"))
        cls.addClassCleanup(shutil.rmtree, cls.root, True)

    def setUp(self):
        self.started: list = []
        self.pids: list = []
        self.addCleanup(self._end_all)

    def _end_all(self):
        for pid in self.pids:
            terminate_pid(pid)
        for process in self.started:
            if process.poll() is None:
                process.kill()
            try:
                process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                pass
            for stream in (process.stdout, process.stderr):
                if stream is not None:
                    stream.close()

    def start(self, command: list, profile: Path, flags: int = 0) -> subprocess.Popen:
        process = subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                   env=advref.environment(profile, TAG), cwd=str(profile),
                                   creationflags=NO_WINDOW | flags)
        self.started.append(process)
        return process

    def both(self, words_of, flags: int = 0) -> list:
        """The reference and the program started on the same words (`words_of(side folder)`), each in a scratch folder."""
        runs = []
        for side, command_of in (("reference", reference_command), ("rust", rust_command)):
            folder = Path(tempfile.mkdtemp(prefix=side + "-", dir=self.root))
            words = words_of(folder)
            runs.append((side, folder, words, self.start(command_of(words), folder, flags)))
        return runs

    @staticmethod
    def record(path: Path, seconds: float = 30.0):
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            try:
                return json.loads(path.read_text(encoding="utf-8"))
            except (OSError, ValueError):
                time.sleep(0.1)
        return None

    def test_the_heartbeat_writes_its_job_words_waits_and_ends_zero(self):
        begun = time.monotonic()
        runs = self.both(lambda folder: ["heartbeat", str(folder / "heartbeat.json")])
        records = []
        for side, folder, _words, process in runs:
            found = self.record(folder / "heartbeat.json")
            self.assertIsNotNone(found, side)
            self.assertEqual(set(found), {"pid", "in_job", "kill_on_close"}, side)
            self.assertEqual(found["pid"], process.pid, side)
            self.assertFalse((folder / "heartbeat.json.tmp").exists(), side)
            records.append({key: value for key, value in found.items() if key != "pid"})
            self.assertEqual(list(json.loads((folder / "heartbeat.json").read_text(encoding="utf-8"))),
                             ["pid", "in_job", "kill_on_close"], side)
        self.assertEqual(records[0], records[1])
        time.sleep(2)
        for side, _folder, _words, process in runs:
            self.assertIsNone(process.poll(), "%s ended before its wait" % side)
        for side, _folder, _words, process in runs:
            self.assertEqual(process.wait(timeout=60), 0, side)
            self.assertGreaterEqual(time.monotonic() - begun, 30.0, side)
        self.assertLess(time.monotonic() - begun, 50.0)

    def test_in_a_job_that_refuses_breakaway_both_say_so_and_end_with_it(self):
        job = Job()
        self.addCleanup(job.close)
        runs = self.both(lambda folder: ["heartbeat", str(folder / "heartbeat.json")], flags=CREATE_SUSPENDED)
        for _side, _folder, _words, process in runs:
            job.adopt(process)
        records = []
        for side, folder, _words, process in runs:
            found = self.record(folder / "heartbeat.json")
            self.assertIsNotNone(found, side)
            self.assertEqual(found["pid"], process.pid, side)
            records.append((found["in_job"], found["kill_on_close"]))
        self.assertEqual(records, [(True, True), (True, True)])
        job.close()
        for side, _folder, _words, process in runs:
            process.wait(timeout=10)
            self.assertIsNotNone(process.poll(), side)

    def test_a_heartbeat_whose_parent_was_killed_writes_and_stays(self):
        for side, command_of in (("reference", reference_command), ("rust", rust_command)):
            with self.subTest(side):
                folder = Path(tempfile.mkdtemp(prefix=side + "-orphan-", dir=self.root))
                out = folder / "heartbeat.json"
                parent = self.start(advref.reference.command(PARENT, *command_of(["heartbeat", str(out)]),
                                                             paths=advref.trees(TAG)), folder)
                child = int(parent.stdout.readline().decode("ascii").strip())
                self.pids.append(child)
                parent.kill()
                parent.wait(timeout=10)
                found = self.record(out)
                self.assertIsNotNone(found)
                self.assertEqual(found["pid"], child)
                handle = _kernel().OpenProcess(0x00100000 | 0x1000, False, child)
                self.assertTrue(handle, "the heartbeat ended with its parent")
                k = _kernel()
                k.WaitForSingleObject.argtypes = [wintypes.HANDLE, wintypes.DWORD]
                k.WaitForSingleObject.restype = wintypes.DWORD
                self.assertEqual(k.WaitForSingleObject(handle, 0), 0x102)
                k.CloseHandle(handle)
                terminate_pid(child)

    def test_a_stale_record_is_replaced_and_a_record_that_cannot_be_written_ends_one(self):
        def stale(folder):
            (folder / "heartbeat.json").write_text("{\"pid\": 1}", encoding="utf-8")
            (folder / "heartbeat.json.tmp").write_text("half", encoding="utf-8")
            return ["heartbeat", str(folder / "heartbeat.json")]

        for side, folder, _words, process in self.both(stale):
            found = self.record(folder / "heartbeat.json")
            deadline = time.monotonic() + 30
            while found is not None and found.get("pid") != process.pid and time.monotonic() < deadline:
                time.sleep(0.1)
                found = self.record(folder / "heartbeat.json")
            self.assertEqual(found["pid"], process.pid, side)
            self.assertEqual(sorted(each.name for each in folder.iterdir()), ["heartbeat.json"], side)
            process.kill()

        def missing(folder):
            return ["heartbeat", str(folder / "absent" / "heartbeat.json")]

        def folder_named(folder):
            (folder / "heartbeat.json").mkdir()
            return ["heartbeat", str(folder / "heartbeat.json")]

        for make in (missing, folder_named):
            left = []
            for side, folder, _words, process in self.both(make):
                self.assertEqual(process.wait(timeout=30), 1, "%s %s" % (side, make.__name__))
                files = {}
                for path in folder.rglob("*"):
                    if path.is_file():
                        record = json.loads(path.read_text(encoding="utf-8"))
                        self.assertEqual(record.pop("pid"), process.pid)
                        files[path.relative_to(folder).as_posix()] = record
                    else:
                        files[path.relative_to(folder).as_posix()] = "<dir>"
                left.append(files)
            self.assertEqual(left[0], left[1], make.__name__)

    def test_a_helper_whose_powershell_refuses_ends_at_once(self):
        begun = time.monotonic()
        long = "C:\\" + "a" * 16000
        runs = self.both(lambda folder: ["helper", long, str(program())])
        for side, folder, _words, process in runs:
            self.assertEqual(process.wait(timeout=30), 0, side)
            self.assertEqual(list(folder.iterdir()), [], side)
        self.assertLess(time.monotonic() - begun, 25.0)

    def test_the_program_has_no_console_as_pythonw_has_none(self):
        def subsystem(path: Path) -> int:
            data = path.read_bytes()
            header = int.from_bytes(data[0x3C:0x40], "little")
            self.assertEqual(data[header:header + 4], b"PE\0\0", path)
            return int.from_bytes(data[header + 24 + 68:header + 24 + 70], "little")

        pythonw = Path(advref.reference.command("pass", paths=())[0]).with_name("pythonw.exe")
        if not pythonw.is_file():
            self.skipTest("the reference's Python has no pythonw.exe beside it")
        self.assertEqual(subsystem(pythonw), 2)                 # IMAGE_SUBSYSTEM_WINDOWS_GUI
        self.assertEqual(subsystem(program()), subsystem(pythonw))

    def test_every_dispatch_code(self):
        for words, code in (([], 1), (["bogus"], 0), (["helper"], 1), (["helper", "C:\\w"], 1), (["heartbeat"], 1),
                            (["bogus", "x", "y"], 0)):
            with self.subTest(words):
                codes = [process.wait(timeout=30) for _side, _folder, _words, process in self.both(lambda _f: words)]
                self.assertEqual(codes, [code, code])


# ------------------------------------------------------------------------------------------------ the one live chain
LIVE = r'''
import json
from codex_auto_resume_advanced.codex import wmi_escape
print(json.dumps(wmi_escape.probe()))
'''


@unittest.skipUnless(os.environ.get("CODEX_AR_LIVE_WMI") == "1" and os.name == "nt",
                     "opt-in: CODEX_AR_LIVE_WMI=1 runs the real WMI escape, as the reference's own live test")
class MwLiveTests(advcodex.AdvCodexDiff):
    def test_live_the_wmi_started_heartbeat_leaves_the_job_and_survives_on_both(self):
        if not program().is_file():
            self.skipTest("the measurement program is not built")
        profile = self.fresh("live")
        done = advref.run(LIVE, profile=profile, tag=TAG, timeout=180)
        self.assertEqual(done.returncode, 0, done.stderr[-2000:])
        reference_facts = json.loads(done.stdout.decode("utf-8"))
        got = advcodex.ask_rust({"world": {}, "cases": [["wm.live_probe", str(program())]]}, profile)
        rust_facts = got[0]["ok"]["facts"]
        for side, facts in (("reference", reference_facts), ("rust", rust_facts)):
            self.assertTrue(facts["started"], (side, reference_facts, rust_facts))
            self.assertFalse(facts["job_kills_on_close"], facts)
            self.assertTrue(facts["kill_on_close"], facts)
            self.assertTrue(facts["survived"], facts)
        self.assertEqual(reference_facts, rust_facts)
