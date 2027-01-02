"""The installer proofs' test double: the Rust core the stub cannot be yet, v0.6.26's engine, and both
watchers, on scratch homes only.

Three roles, one file:

* `core` - the Rust core. The stub `codex-auto-resume.exe` hands every command here where CODEX_AUTO_RESUME_TEST_CORE
  names an interpreter and CODEX_AUTO_RESUME_TEST_CORE_SCRIPT this file (car-bin `core_stub`); the stub sets
  CODEX_AUTO_RESUME_TEST_CORE_EXE, which is how this role is told. It answers the commands install.ps1, the bootstrap
  and car-legacy hand on with plugin_setup.py's codes and lines (the contract the real core keeps, P5/P6): `claim-home`,
  `verify-home`, `setup [--keep-state] [--no-startup] [--watcher-was-stopped] [--edition-from E]` (0, 2 unconfirmed,
  4 left stopped, 5 started again), `stop`, `watcher-running` (0 running, 1 none can - as car-bin answers - where
  the engine keeps v0.6.26's 2), `doctor`, `uninstall [--purge]`, `remove-entry`, `downgrade-state --to N
  --stop-watcher`, `desktop-shortcut make|remove`, `engine-trusted` (1; 0 with
  CAR_DOUBLE_ENGINE_TRUSTED set), `enter-edition E`. Its advanced features are one file, config\\advanced\\armed: on while
  it is there. Entering the advanced edition from the standard one (`enter-edition standard`, or setup's
  `--edition-from standard`) removes it. Its uninstall that keeps the state notes the edition it took away, and its
  setup takes the note back, as car-bin's do.
  Its registrations are the Rust ones: the Run value `"<home>\\app\\bin\\CodexAutoResume.exe" --home
  "<home>" run` - with --home, which is how v0.6.26's startup.belongs_to knows it as this installation's - and the
  link handler `"<home>\\app\\bin\\codex-auto-resume.exe" --home "<home>" activate "%1"`.
* `engine` - v0.6.26's plugin_setup.py, run by a real Python at runtime\\python.exe of a v0.6.26-shaped home (the
  test's app\\scripts\\plugin_setup.py is a shim to this role). The same commands, registering v0.6.26's own shapes
  (its startup.command_line and notification_command) and writing watcher-launcher.py and runtime.json as its
  install_launcher does.
* `watch --flavour python|rust` - a watcher: it takes the home's watcher mutex and ends when the home's stop event is
  set. Each flavour names them by its own rule: the Python one by the tag's win/sync.py, the Rust one
  by car-platform's `names` (asked of its dev-only probe, CAR_DOUBLE_PROBE), each made test-only by CAR_DOUBLE_NAMES
  in place of the product's prefix - so the two exclude each other only because the two rules agree, as the
  handover needs. The Rust one also ends once its own program is no longer where it started (an installer that cannot
  see it moved app\\ aside). `--role names` prints both. The Python one
  runs as runtime\\pythonw.exe <home>\\watcher-launcher.py run (a shim), the Rust one as app\\bin\\CodexAutoResume.exe
  (a copy of pythonw.exe the test puts there for P6's host), so install.ps1 finds each by what it is.

Every decision about ownership is v0.6.26's own: config.Paths' owns_home and claim_home and startup.belongs_to, from
the tag (CAR_DOUBLE_REFERENCE, tests/released.py's package). Nothing real is touched:

* a home outside CAR_DOUBLE_SCRATCH is refused (exit 1) before anything is read;
* the registry is a JSON file (CAR_DOUBLE_REGISTRY): {"run", "protocol", "entries": {name: {InstallLocation,
  UninstallString}}} - never HKCU;
* the mutex and the stop event carry CAR_DOUBLE_NAMES, a test-only prefix, in place of the product's
  `Local\\codex-auto-resume-` (the digest after it is the naming rule's own); a watcher ends by itself after
  CAR_DOUBLE_LIFETIME seconds (600), and within a moment of the end of the process CAR_DOUBLE_OWNER names, the test that was cut off;
* every child is started with CREATE_NO_WINDOW and no inherited handle.

CAR_DOUBLE_FAIL lists `role:command` pairs that end with 1 (a setup that does not complete). CAR_DOUBLE_RUN_NO_HOME=1
makes the core register its Run value without --home: the shape the downgrade proof shows v0.6.26 would not know.
CAR_DOUBLE_WATCHER_SCHEMA=N makes the Python watcher an older version's: it ends with 4, holding nothing, over a state
whose schema is above N (v0.6.10's EXIT_SCHEMA_NEWER; tests/test_rust_install_undo_state.py).
CAR_DOUBLE_ENGINE_SETUP_WORDS lists, comma-separated, the only options the engine's `setup` takes - an older version's
parser: any other is refused with argparse's 2 and nothing done (v0.5.x has no --keep-state; tests/test_rust_oldup.py).
CAR_DOUBLE_DOWNGRADE_CORE names a built Rust core: the core's `downgrade-state` then stops the double's watcher as before
and hands the words to that core, run on the same home behind every CAR_NO_REAL_* guard, so the state is really converted
(tests/test_rust_oldproof.py); unset, it converts nothing.
Each call is one JSON line in CAR_DOUBLE_LOG, with the core that handed it on (`core`: the archive's or the installed one).

Not a test module (no `test_` prefix), so discovery does not collect it.
"""
from __future__ import annotations

import ctypes
from ctypes import wintypes
import json
import os
from pathlib import Path
import subprocess
import sys
import time

NO_WINDOW = 0x08000000
WAIT_OBJECT_0, WAIT_ABANDONED, WAIT_TIMEOUT = 0, 0x80, 0x102
SYNCHRONIZE, EVENT_MODIFY_STATE = 0x00100000, 0x0002
OWNER_TEXT = "Created by codex-auto-resume. Deleting this file makes `uninstall` skip this directory.\n"
# car-bin setup/claim.rs: compared as Windows compares names.
OCCUPIED_NAMES = ("app", "runtime", "config", "logs", "runtimes", "uninstall", "accounts", "codexautoresumesettings.exe",
                  "codex-auto-resume.ico", "watcher-launcher.py", "runtime.json")
ENTRY_NAMES = {"standard": "CodexAutoResume", "advanced": "CodexAutoResumeAdvanced"}

_kernel = ctypes.WinDLL("kernel32", use_last_error=True)
_kernel.CreateMutexW.restype = wintypes.HANDLE
_kernel.CreateMutexW.argtypes = (ctypes.c_void_p, wintypes.BOOL, wintypes.LPCWSTR)
_kernel.OpenMutexW.restype = wintypes.HANDLE
_kernel.OpenMutexW.argtypes = (wintypes.DWORD, wintypes.BOOL, wintypes.LPCWSTR)
_kernel.CreateEventW.restype = wintypes.HANDLE
_kernel.CreateEventW.argtypes = (ctypes.c_void_p, wintypes.BOOL, wintypes.BOOL, wintypes.LPCWSTR)
_kernel.OpenEventW.restype = wintypes.HANDLE
_kernel.OpenEventW.argtypes = (wintypes.DWORD, wintypes.BOOL, wintypes.LPCWSTR)
_kernel.WaitForSingleObject.restype = wintypes.DWORD
_kernel.WaitForSingleObject.argtypes = (wintypes.HANDLE, wintypes.DWORD)
_kernel.OpenProcess.restype = wintypes.HANDLE
_kernel.OpenProcess.argtypes = (wintypes.DWORD, wintypes.BOOL, wintypes.DWORD)
_kernel.SetEvent.argtypes = (wintypes.HANDLE,)
_kernel.ResetEvent.argtypes = (wintypes.HANDLE,)
_kernel.ReleaseMutex.argtypes = (wintypes.HANDLE,)
_kernel.CloseHandle.argtypes = (wintypes.HANDLE,)
_kernel.CreateFileW.restype = wintypes.HANDLE
_kernel.CreateFileW.argtypes = (wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, ctypes.c_void_p, wintypes.DWORD,
                                wintypes.DWORD, wintypes.HANDLE)
_kernel.WriteFile.argtypes = (wintypes.HANDLE, ctypes.c_void_p, wintypes.DWORD, ctypes.POINTER(wintypes.DWORD),
                              ctypes.c_void_p)


class Refused(Exception):
    pass


def environment(name: str) -> str:
    value = os.environ.get(name, "")
    if not value:
        raise Refused("%s is not set: the double runs only for a test" % name)
    return value


def inside(child: Path, parent: Path) -> bool:
    child_text, parent_text = os.path.normcase(str(child)), os.path.normcase(str(parent))
    return child_text == parent_text or child_text.startswith(parent_text.rstrip("\\") + "\\")


def home_path() -> Path:
    """The installation home - CODEX_AUTO_RESUME_PLUGIN_HOME, as install.ps1 and plugin_setup.py read it - and only one
    inside the test's scratch folder."""
    scratch = Path(environment("CAR_DOUBLE_SCRATCH")).resolve()
    home = Path(environment("CODEX_AUTO_RESUME_PLUGIN_HOME")).resolve()
    if not inside(home, scratch) or home == scratch:
        raise Refused("%s is outside the test's scratch folder %s" % (home, scratch))
    return home


def reference():
    """v0.6.26's config and startup modules, from the tag (tests/released.py's package)."""
    source = environment("CAR_DOUBLE_REFERENCE")
    if source not in sys.path:
        sys.path.insert(0, source)
    from codex_auto_resume import config, startup  # noqa: E402  (the tag's)
    return config, startup


def log(role: str, words: list, **said) -> None:
    path = os.environ.get("CAR_DOUBLE_LOG")
    if not path:
        return
    record = {"role": role, "words": words, "pid": os.getpid(), "at": time.time()}
    record.update(said)
    append(path, (json.dumps(record) + "\n").encode("utf-8"))


def append(path: str, data: bytes) -> None:
    """`data` at the end of `path` in one write. Python's "a" mode on Windows seeks to the end and then writes, so the
    core's and the watcher's doubles writing at once could overwrite part of each other's line, and the reader met a
    piece of a record (CI run 50698550133, rust / package). A handle with FILE_APPEND_DATA alone has Windows put each
    write at the end as one piece."""
    handle = _kernel.CreateFileW(path, 0x0004, 0x7, None, 4, 0x80, None)  # FILE_APPEND_DATA, share all, OPEN_ALWAYS
    if handle in (None, wintypes.HANDLE(-1).value):
        raise ctypes.WinError(ctypes.get_last_error())
    try:
        written = wintypes.DWORD(0)
        if not _kernel.WriteFile(handle, data, len(data), ctypes.byref(written), None) or written.value != len(data):
            raise ctypes.WinError(ctypes.get_last_error())
    finally:
        _kernel.CloseHandle(handle)


PRODUCT_PREFIX = "Local\\codex-auto-resume-"
FLAVOURS = {"engine": "python", "core": "rust", "python": "python", "rust": "rust"}
_NAMES: dict = {}


def test_only(name: str) -> str:
    """A product object name made test-only: its `Local\\codex-auto-resume-` replaced by CAR_DOUBLE_NAMES and `-`, so the
    digest the naming rule worked out is kept whole and nothing of the product's can ever be opened."""
    prefix = environment("CAR_DOUBLE_NAMES")
    if not prefix.startswith("Local\\car-double-"):
        raise Refused("CAR_DOUBLE_NAMES must be a test-only name")
    if not name.startswith(PRODUCT_PREFIX):
        raise Refused("%r is not a product object name" % name)
    return prefix + "-" + name[len(PRODUCT_PREFIX):]


def python_names(home: Path) -> tuple:
    """v0.6.26's watcher mutex and stop event for `home`: the tag's own win/sync.py, given the state folder the tag's
    config.Paths names, as its runtime/app.py makes them."""
    config, _ = reference()
    from codex_auto_resume.win import sync  # noqa: E402  (the tag's)
    state = str(config.Paths(home).state_dir)
    return test_only(sync.Mutex(state).name), test_only(sync.StopEvent(state).name)


def rust_names(home: Path) -> tuple:
    """The Rust watcher's: car-platform's `names::watcher_names`, asked of its probe (CAR_DOUBLE_PROBE, a dev-only
    example that is never shipped) for the same state folder and the same profile."""
    config, _ = reference()
    probe = Path(environment("CAR_DOUBLE_PROBE"))
    if not probe.is_file():
        raise Refused("CAR_DOUBLE_PROBE names %s, which is not a file" % probe)
    request = {"op": "names", "userprofile": os.environ.get("USERPROFILE", ""),
               "state": str(config.Paths(home).state_dir), "codex_home": os.environ.get("CODEX_HOME", "")}
    done = subprocess.run([str(probe)], input=(json.dumps(request) + "\n").encode("utf-8"), capture_output=True,
                          timeout=60, creationflags=NO_WINDOW)
    lines = done.stdout.decode("utf-8", "replace").splitlines()
    reply = json.loads(lines[0]) if lines else {"error": "no answer (exit %s)" % done.returncode}
    if "error" in reply:
        raise Refused("the probe: %s" % reply["error"])
    return test_only(reply["ok"]["mutex"]), test_only(reply["ok"]["stop"])


def names(home: Path, flavour: str) -> tuple:
    """The watcher mutex and stop event of `flavour` - 'python' (v0.6.26's engine and watcher) or 'rust' (the core and
    the host) - each by its own naming rule: never one name the two share by construction, so a
    handover proof holds only where the two rules agree."""
    flavour = FLAVOURS[flavour]
    key = (flavour, os.path.normcase(str(home)))
    if key not in _NAMES:
        _NAMES[key] = python_names(home) if flavour == "python" else rust_names(home)
    return _NAMES[key]


def held(mutex_name: str) -> bool:
    handle = _kernel.OpenMutexW(SYNCHRONIZE, False, mutex_name)
    if not handle:
        return False
    try:
        answer = _kernel.WaitForSingleObject(handle, 0)
        if answer in (WAIT_OBJECT_0, WAIT_ABANDONED):
            _kernel.ReleaseMutex(handle)
            return False
        return answer == WAIT_TIMEOUT
    finally:
        _kernel.CloseHandle(handle)


def wait_ended(pid: int, seconds: float) -> bool:
    """Whether the process `pid` has ended, waiting up to `seconds`. Only waits: nothing is ever ended here."""
    handle = _kernel.OpenProcess(SYNCHRONIZE, False, pid)
    if not handle:
        return True
    try:
        return _kernel.WaitForSingleObject(handle, int(seconds * 1000)) == WAIT_OBJECT_0
    finally:
        _kernel.CloseHandle(handle)


def alone() -> bool:
    """Whether the test this double works for has ended without stopping it."""
    owner = os.environ.get("CAR_DOUBLE_OWNER", "")
    return owner.isdigit() and wait_ended(int(owner), 0)


def signal_stop(event_name: str) -> bool:
    handle = _kernel.OpenEventW(EVENT_MODIFY_STATE, False, event_name)
    if not handle:
        return False
    try:
        return bool(_kernel.SetEvent(handle))
    finally:
        _kernel.CloseHandle(handle)


# ------------------------------------------------------------------------------------------------ the registry
def registry_path() -> Path:
    path = Path(environment("CAR_DOUBLE_REGISTRY")).resolve()
    if not inside(path, Path(environment("CAR_DOUBLE_SCRATCH")).resolve()):
        raise Refused("the registry stand-in must be in the scratch folder")
    return path


def load_registry() -> dict:
    path = registry_path()
    if not path.is_file():
        return {"run": None, "protocol": None, "entries": {}}
    data = json.loads(path.read_text(encoding="utf-8-sig") or "{}")
    data.setdefault("run", None)
    data.setdefault("protocol", None)
    if not isinstance(data.get("entries"), dict):
        data["entries"] = {}
    return data


def save_registry(data: dict) -> None:
    registry_path().write_text(json.dumps(data, indent=2), encoding="utf-8")


# ------------------------------------------------------------------------------------------------ shapes
def edition_of(home: Path) -> str:
    package = home / "app" / "src" / "codex_auto_resume_advanced" / "__init__.py"
    return "advanced" if package.is_file() else "standard"


def run_value(role: str, home: Path, startup) -> str:
    if role == "engine":
        return startup.command_line(home / "watcher-launcher.py", None, launcher=home / "runtime" / "pythonw.exe")
    host = home / "app" / "bin" / "CodexAutoResume.exe"
    words = [str(host)] + ([] if os.environ.get("CAR_DOUBLE_RUN_NO_HOME") == "1" else ["--home", str(home)]) + ["run"]
    return " ".join(startup.quote_argument(word) for word in words)


def protocol_value(role: str, home: Path, startup) -> str:
    if role == "engine":
        argv = [str(home / "runtime" / "pythonw.exe"), *startup.NO_REMOTE_DEBUG, str(home / "watcher-launcher.py"),
                "activate"]
    else:
        argv = [str(home / "app" / "bin" / "codex-auto-resume.exe"), "--home", str(home), "activate"]
    return " ".join(startup.quote_argument(argument) for argument in argv) + ' "%1"'


def shim(target: Path, *role: str) -> None:
    """A Python file that runs this double in `role`, with the words it was started with."""
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text("import runpy, sys\nsys.argv = [%r, '--role', %s] + sys.argv[1:]\nrunpy.run_path(%r, "
                      "run_name='__main__')\n" % (__file__, ", ".join(repr(word) for word in role), __file__),
                      encoding="utf-8")


# ------------------------------------------------------------------------------------------------ the watcher
def start_watcher(role: str, home: Path) -> str:
    """'already-running', 'running', 'failed' or 'no-host'."""
    mutex, _ = names(home, role)
    if held(mutex):
        return "already-running"
    if role == "engine":
        program, words = home / "runtime" / "pythonw.exe", [str(home / "watcher-launcher.py"), "run"]
        words = ["-X", "disable-remote-debug"] + words
    else:
        program = home / "app" / "bin" / "CodexAutoResume.exe"
        words = [__file__, "--role", "watch", "--flavour", "rust", "--home", str(home)]
    if not program.is_file():
        return "no-host"
    subprocess.Popen([str(program)] + words, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                     stderr=subprocess.DEVNULL, close_fds=True, creationflags=NO_WINDOW, cwd=str(home))
    deadline = time.monotonic() + 20
    while time.monotonic() < deadline:
        if held(mutex):
            return "running"
        time.sleep(0.1)
    return "failed"


def stop_watcher(role: str, home: Path, seconds: float = 30) -> bool:
    mutex, stop = names(home, role)
    if not held(mutex):
        return True
    signal_stop(stop)
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if not held(mutex):
            return True
        time.sleep(0.1)
    return False


def own_image(path: str):
    """The file at `path` as (volume, file index), or None where nothing is there: which file a name holds now."""
    try:
        found = os.stat(path)
    except OSError:
        return None
    return (found.st_dev, found.st_ino)


def schema_newer(home: Path):
    """The state's schema where it is newer than CAR_DOUBLE_WATCHER_SCHEMA - the schema the Python version this home's
    watcher stands in for reads (v0.6.10's 3, say) - else None. Unset, every state is read (v0.6.26's watcher, schema 5,
    the newest there is)."""
    own = os.environ.get("CAR_DOUBLE_WATCHER_SCHEMA", "")
    state = home / "config" / "state.sqlite"
    if not own or not state.is_file():
        return None
    import sqlite3
    connection = sqlite3.connect("file:%s?mode=ro" % state.as_posix(), uri=True)
    try:
        version = connection.execute("PRAGMA user_version").fetchone()[0]
    finally:
        connection.close()
    return version if version > int(own) else None


def watch(words: list) -> int:
    flavour = words[words.index("--flavour") + 1] if "--flavour" in words else "python"
    home = Path(words[words.index("--home") + 1]).resolve() if "--home" in words else home_path()
    scratch = Path(environment("CAR_DOUBLE_SCRATCH")).resolve()
    if not inside(home, scratch):
        raise Refused("%s is outside the scratch folder" % home)
    newer = schema_newer(home) if flavour == "python" else None
    if newer is not None:
        # An older Python watcher over a state a newer version wrote: v0.6.10's runtime/loop.py ends with
        # EXIT_SCHEMA_NEWER (4), and nothing is recovered.
        log("watch", words, flavour=flavour, home=str(home), outcome="schema newer", schema=newer)
        return 4
    mutex_name, stop_name = names(home, flavour)
    mutex = _kernel.CreateMutexW(None, False, mutex_name)
    if not mutex:
        return 1
    if _kernel.WaitForSingleObject(mutex, 0) not in (WAIT_OBJECT_0, WAIT_ABANDONED):
        log("watch", words, flavour=flavour, home=str(home), outcome="mutex held by another")
        return 4
    stop = _kernel.CreateEventW(None, True, False, stop_name)
    _kernel.ResetEvent(stop)
    log("watch", words, flavour=flavour, home=str(home), outcome="started", executable=sys.executable)
    lifetime = float(os.environ.get("CAR_DOUBLE_LIFETIME", "600"))
    deadline = time.monotonic() + lifetime
    outcome = "lifetime"
    # The host's contract: it ends, as on its stop event, once its own program is no
    # longer at the path it was started from - an installer that cannot see it (v0.6.26's, run by hand) moved app\
    # aside under it, or another file is there now - so it never runs on from app.old-<stamp> holding the mutex that
    # installer's watcher needs. Looked at with every wait, five times a second. The Python watcher (v0.6.26, frozen)
    # does not.
    image = sys.executable
    started_as = own_image(image) if flavour == "rust" else None
    while time.monotonic() < deadline:
        if _kernel.WaitForSingleObject(stop, 200) == WAIT_OBJECT_0:
            outcome = "stopped"
            break
        if started_as is not None and own_image(image) != started_as:
            outcome = "moved aside"
            break
        if alone():
            outcome = "left alone"
            break
    _kernel.ReleaseMutex(mutex)
    _kernel.CloseHandle(mutex)
    _kernel.CloseHandle(stop)
    log("watch", words, flavour=flavour, home=str(home), outcome=outcome)
    return 0


# ------------------------------------------------------------------------------------------------ the commands
def fails(role: str, command: str) -> bool:
    listed = [item.strip() for item in os.environ.get("CAR_DOUBLE_FAIL", "").split(",") if item.strip()]
    return ("%s:%s" % (role, command)) in listed


def disarm(home: Path) -> None:
    (home / "config" / "advanced" / "armed").unlink(missing_ok=True)


def value_after(words: list, name: str):
    return words[words.index(name) + 1] if name in words and words.index(name) + 1 < len(words) else None


def command(role: str, words: list) -> int:
    if not words:
        print("usage: a command", file=sys.stderr)
        return 2
    name, rest = words[0], words[1:]
    home = home_path()
    config, startup = reference()
    log(role, words, home=str(home), core=os.environ.get("CODEX_AUTO_RESUME_TEST_CORE_EXE"))
    if fails(role, name):
        print("error: %s failed (the test asked for it)" % name)
        return 1
    paths = config.Paths(home)
    if name == "verify-home":
        if not paths.owns_home():
            print("not-owned")
            print(str(home))
            return 1
        print("owned")
        print(str(paths.home))
        return 0
    if name in ("claim-home", "setup-answers"):
        if paths.owns_home():
            print("owned")
            print(str(paths.home))
            return 0
        try:
            occupied = sorted(entry.name for entry in home.iterdir()
                              if entry.name.lower() in OCCUPIED_NAMES or ".old-" in entry.name.lower())
        except OSError:
            occupied = []
        if occupied or not paths.claim_home():
            print("not-owned")
            print(str(home))
            for entry in occupied:
                print(entry)
            return 1
        print("claimed")
        print(str(paths.home))
        return 0
    if name == "setup":
        known = os.environ.get("CAR_DOUBLE_ENGINE_SETUP_WORDS")
        if role == "engine" and known is not None:
            unknown = [word for word in rest if word not in known.split(",")]
            if unknown:
                print("usage: plugin_setup.py setup [-h] [--no-startup] [--replace-existing]", file=sys.stderr)
                print("plugin_setup.py: error: unrecognized arguments: %s" % " ".join(unknown), file=sys.stderr)
                return 2
        return setup(role, home, rest, paths, startup)
    if name == "stop":
        stopped = stop_watcher(role, home, 60)
        print("watcher: stopped" if stopped else "watcher: still running")
        return 0
    if name == "watcher-running":
        running = held(names(home, role)[0])
        print("watcher: running" if running else "watcher: stopped")
        # The Rust core answers 1 when the mutex was free (car-bin `watcher_running_code`); v0.6.26's engine
        # answered 2 for that too. The bootstrap's Stop-WatcherBeforeOlder reads only 1 as stopped.
        return 0 if running else (1 if role == "core" else 2)
    if name == "doctor":
        print("health check     : ok")
        return 0
    if name == "uninstall":
        return uninstall(role, home, rest, startup)
    if name == "remove-entry":
        registry = load_registry()
        entry = ENTRY_NAMES[edition_of(home)]
        removed = registry["entries"].pop(entry, None) is not None
        save_registry(registry)
        # And the uninstaller kept for it, as the core's remove-entry takes it (car-platform addremove::remove_kept):
        # its script, then its folder where that is empty.
        kept = home / "uninstall" / "install.ps1"
        if kept.is_file():
            kept.unlink()
            try:
                kept.parent.rmdir()
            except OSError:
                pass
            removed = True
        print("entry: removed" if removed else "entry: none")
        return 0
    if name == "downgrade-state":
        if "--stop-watcher" in rest and not stop_watcher(role, home, 60):
            print("downgrade: watcher-running")
            return 3
        real = os.environ.get("CAR_DOUBLE_DOWNGRADE_CORE")
        if role == "core" and real:
            return real_downgrade(Path(real), home, rest)
        print("downgrade: nothing")
        return 0
    if name == "desktop-shortcut" and rest[:1] in (["make"], ["remove"]):
        return 0
    if name == "enter-edition":
        disarm(home)
        print("entered: advanced")
        return 0
    if name == "engine-trusted":
        return 0 if os.environ.get("CAR_DOUBLE_ENGINE_TRUSTED") else 1
    if name in ("enable", "disable", "status", "pending", "logs", "cancel"):
        print("%s: done" % name)
        return 0
    print("error: unrecognized command %r" % name, file=sys.stderr)
    return 2


def real_downgrade(core: Path, home: Path, words: list) -> int:
    """The built core's `downgrade-state` with `words` on `home` (CAR_DOUBLE_DOWNGRADE_CORE): its lines and its code. It
    runs with the scratch's folders and no test forward, behind every CAR_NO_REAL_* guard and a Codex path where nothing
    is; its own watcher check finds nothing, as the double's watcher, named by the test-only rule, was stopped above."""
    environment = {name: value for name, value in os.environ.items()
                   if not name.upper().startswith(("CODEX_AUTO_RESUME_TEST_CORE", "CAR_DOUBLE", "PYTHON"))}
    environment.update({"CODEX_AUTO_RESUME_PLUGIN_HOME": str(home), "CODEX_AUTO_RESUME_CODEX_EXE": str(
        Path(environment["TEMP"]) / "no-codex" / "codex.exe")})
    for guard in ("ENGINE", "POWER", "LAUNCH", "PROCESSES", "SECRETS", "NETWORK", "REGISTRY", "TOAST", "IPC"):
        environment["CAR_NO_REAL_" + guard] = "1"
    done = subprocess.run([str(core), "--home", str(home), "downgrade-state", *words], env=environment,
                          stdin=subprocess.DEVNULL, capture_output=True, text=True, encoding="utf-8", errors="replace",
                          creationflags=NO_WINDOW, cwd=str(home), timeout=300)
    sys.stdout.write(done.stdout)
    sys.stderr.write(done.stderr)
    return done.returncode


def setup(role: str, home: Path, words: list, paths, startup) -> int:
    keep = "--keep-state" in words
    no_startup = "--no-startup" in words
    was_stopped = keep and "--watcher-was-stopped" in words
    paths.ensure()
    if role == "engine":
        # v0.6.26's install_launcher: the stable launcher at the root, runtime.json, and the root claimed.
        shim(home / "watcher-launcher.py", "watch", "--flavour", "python")
        (home / "runtime.json").write_text(json.dumps({"mode": "local", "plugin_name": "codex-auto-resume",
                                                       "plugin_root": str(home / "app"), "home": str(home)},
                                                      indent=2), encoding="utf-8")
        paths.claim_home()
    else:
        if value_after(words, "--edition-from") == "standard":
            disarm(home)
        (home / "config" / "edition-left.txt").unlink(missing_ok=True)
    registry = load_registry()
    current = registry.get("run")
    enabled = bool(current) and startup.belongs_to(current, home)
    if not no_startup and (not keep or enabled):
        registry["run"] = run_value(role, home, startup)
    registry["protocol"] = protocol_value(role, home, startup)
    kept = home / "uninstall" / "install.ps1"
    if kept.is_file():
        registry["entries"][ENTRY_NAMES[edition_of(home)]] = {
            "InstallLocation": str(home),
            "UninstallString": '"%s" "--uninstall" "%s"' % (home / "CodexAutoResumeSettings.exe", kept)}
    save_registry(registry)
    startup_on = bool(registry.get("run")) and startup.belongs_to(registry["run"], home)
    if was_stopped and not startup_on:
        print("The watcher was not running before, and it does not start at sign-in, so it was left stopped.")
        print("state: %s" % home)
        return 4 if os.environ.get("CODEX_AUTO_RESUME_SETUP_SAYS_LEFT_STOPPED") == "1" else 0
    started = start_watcher(role, home)
    log(role, ["setup:watcher"], home=str(home), started=started)
    print("watcher: %s" % started)
    print("state: %s" % home)
    return 0 if started in ("running", "already-running") else 2


def uninstall(role: str, home: Path, words: list, startup) -> int:
    if not stop_watcher(role, home, 60):
        print("error: the watcher could not be stopped")
        return 1
    registry = load_registry()
    removed = "nothing (already clean)"
    if registry.get("run") and startup.belongs_to(registry["run"], home):
        registry["run"] = None
        removed = "login autostart value"
    if registry.get("protocol") and str(home).lower() in registry["protocol"].lower():
        registry["protocol"] = None
    if os.environ.get("CODEX_AUTO_RESUME_KEEP_ENTRY") != "1":
        registry["entries"].pop(ENTRY_NAMES[edition_of(home)], None)
    save_registry(registry)
    for name in ("watcher-launcher.py", "runtime.json"):
        path = home / name
        if path.is_file():
            path.unlink()
    if role == "core" and "--purge" not in words and (home / "config").is_dir():
        (home / "config" / "edition-left.txt").write_text(edition_of(home) + "\n", encoding="ascii")
    print("removed: %s" % removed)
    print("uninstalled")
    return 0


def main(argv: list) -> int:
    try:
        if argv[:1] == ["--role"] and len(argv) >= 2:
            role, words = argv[1], argv[2:]
        elif os.environ.get("CODEX_AUTO_RESUME_TEST_CORE_EXE"):
            role, words = "core", argv
        else:
            raise Refused("no role: started by neither the stub core nor a shim")
        if role == "watch":
            return watch(words)
        if role == "names":
            # The two watchers' names for the home, each by its own rule, for the test that holds them to each other.
            home = home_path()
            print(json.dumps({flavour: list(names(home, flavour)) for flavour in ("python", "rust")}))
            return 0
        if role not in ("core", "engine"):
            raise Refused("no such role %r" % role)
        return command(role, words)
    except Refused as refusal:
        print("install_double: refused: %s" % refusal, file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
