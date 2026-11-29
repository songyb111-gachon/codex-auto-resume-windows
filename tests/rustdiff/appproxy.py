"""CODEX_AR_CORE=rust: the watcher's `App` of `codex_auto_resume.app` as car-watcher's own App decides it (seat ui5).

`shim.install()` puts `App` below in place of `codex_auto_resume.app.App` as that module loads (`runtime.app.App`, the
class the loop's own tests start, stays the reference's). It is the reference's class with the watcher's decisions asked
of car-watcher's `App` - made over the test's own scratch home in a `car-harness serve` of this module's own
(rust/crates/car-harness/src/watcherapp.rs): the first read of the settings and what is in force (`settings`, `_stored`,
`_settings_good`), `refresh_settings` (whether an edit is adopted, a failed read kept, what the engine is handed), the
gate of `engine` (no engine on defaults a failed read left), `_notifier(source)`'s announce (whether a notification is
shown at all, and by which route) and the card inbox (`_inbox`: car-watcher's events' inbox, attached, posted to and
taken from there). What the test hands in is asked back as the reference asks it: the administrator's keys
(`_read_managed()`, which the test patches) before every step, the engine it handed (`apply_policy` called with what
car-watcher's App handed its engine), the source's identity of a thread. What the reference's App does for the icon's
host - the popup's look and the interface language taken up from the settings - is done here from what car-watcher's
App queued for its host (its `settings` events), and at construction from its settings in force.

A settings file the test made unreadable (it patches `Path.read_text` to raise for that path) is made unreadable for
car-watcher too: the file is held open with no sharing while the step runs, so its own read meets a sharing violation
(PermissionError, as the patch's error is). App's own log goes to this module's scratch folder (the reference's App
with enable_logging=False writes none). The harness runs with a SystemRoot that holds no PowerShell: no toast can be
raised. CODEX_AR_APPPROXY=0 leaves App the reference's. Mutation checks only: CAR_APP_MUTATE (see `_mutated`).

Not a test module (no `test_` prefix), and stdlib only at import.
"""
from __future__ import annotations

import atexit
from contextlib import contextmanager, nullcontext
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import threading
import weakref

NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
ROOT = Path(__file__).resolve().parents[2]
MODULE = "codex_auto_resume.app"


def wanted() -> bool:
    return os.environ.get("CODEX_AR_APPPROXY", "1") != "0"


def harness() -> Path:
    named = os.environ.get("CODEX_AR_HARNESS_EXE")
    if named:
        return Path(named)
    target = Path(os.environ["CARGO_TARGET_DIR"]) if os.environ.get("CARGO_TARGET_DIR") else ROOT / "rust" / "target"
    return target / "release" / "car-harness.exe"


def _mutated(name: str) -> bool:
    """CAR_APP_MUTATE (mutation checks only): one rule of what car-watcher answered, broken on the way back.
    `defaults` - a step made while the file could not be read hands back the defaults; `adopt` - every refresh says it adopted; `applied` - the engine
    is handed the stored settings at every refresh; `gate` - the engine is built whatever car-watcher said; `theme` -
    the host is not told the settings; `shown` - an announce's answer flipped; `attached` - the inbox says attached."""
    return name in os.environ.get("CAR_APP_MUTATE", "").split(",")


class _Pipe:
    """One `car-harness serve` for this module's Apps, started at the first; its scratch folder holds their logs."""

    def __init__(self):
        self.lock, self.process, self.next_id, self.next_session = threading.RLock(), None, 0, 0
        self.folder = None

    def start(self):
        if self.process is None or self.process.poll() is not None:
            if self.folder is None:
                self.folder = Path(tempfile.mkdtemp(prefix="car-appproxy-"))
                (self.folder / "SystemRoot").mkdir()
                (self.folder / "LocalAppData").mkdir()
            environment = dict(os.environ, SystemRoot=str(self.folder / "SystemRoot"),
                               LOCALAPPDATA=str(self.folder / "LocalAppData"), CAR_NO_REAL_ENGINE="1")
            self.process = subprocess.Popen([str(harness()), "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                            stderr=subprocess.DEVNULL, creationflags=NO_WINDOW, cwd=str(ROOT),
                                            env=environment)
        return self.process

    def session(self) -> int:
        with self.lock:
            self.next_session += 1
            return self.next_session

    def request(self, call, **fields):
        with self.lock:
            process = self.start()
            self.next_id += 1
            message = dict(fields, id=self.next_id, call=call)
            process.stdin.write((json.dumps(message, ensure_ascii=True) + "\n").encode("utf-8"))
            process.stdin.flush()
            line = process.stdout.readline()
            if not line:
                raise RuntimeError("car-harness ended (exit %s)" % process.poll())
            reply = json.loads(line)["reply"]
            if not reply.get("ok"):
                raise RuntimeError("car-harness refused %s: %s" % (call, reply.get("error")))
            return reply.get("value")

    def close(self, session):
        try:
            if self.process is not None and self.process.poll() is None:
                self.request("app.close", session=session)
        except (OSError, RuntimeError, ValueError):
            pass

    def end(self):
        if self.process is not None:
            try:
                self.process.stdin.close()
                self.process.wait(timeout=10)
            except (OSError, subprocess.TimeoutExpired):
                self.process.kill()
        if self.folder is not None:
            shutil.rmtree(self.folder, ignore_errors=True)


PIPE = _Pipe()
atexit.register(PIPE.end)


def _managed(held) -> dict:
    """managed.Managed as the harness reads it (bridge.rs managed_of)."""
    fields = getattr(held, "__dataclass_fields__", None) or {}
    out = {}
    for name in fields:
        value = getattr(held, name)
        out[name] = [dict(each) for each in value] if name == "quiet_hours" else value
    return out


@contextmanager
def _held_open(path):
    """The file at `path` open with no sharing while the block runs: every other open of it fails as one another
    program holds fails (ERROR_SHARING_VIOLATION, 32)."""
    import ctypes
    from ctypes import wintypes
    kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel32.CreateFileW.restype = wintypes.HANDLE
    kernel32.CreateFileW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, ctypes.c_void_p,
                                     wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE]
    kernel32.CloseHandle.argtypes = [wintypes.HANDLE]
    generic_read, open_existing, invalid = 0x80000000, 3, wintypes.HANDLE(-1).value
    handle = kernel32.CreateFileW(str(path), generic_read, 0, None, open_existing, 0, None)
    if not handle or handle == invalid:
        raise OSError(ctypes.get_last_error(), "the settings file could not be held for the step")
    try:
        yield
    finally:
        kernel32.CloseHandle(handle)


def _as_the_test_reads_it(path):
    """Held for the step where the test's own read of the settings file fails now (its patched `Path.read_text`)."""
    try:
        Path(path).read_text(encoding="utf-8")
    except FileNotFoundError:
        return nullcontext()
    except OSError:
        return _held_open(path) if Path(path).is_file() else nullcontext()
    return nullcontext()


def install(module) -> None:
    """`codex_auto_resume.app.App` becomes the class below, made on the reference's own."""
    if not wanted() or getattr(module.App, "rust_app", False):
        return
    module.App = _make(module.App)


def _make(Reference):
    from codex_auto_resume import l10n, notifier, settings as policy

    class _RustInbox(notifier.Inbox):
        """`App._inbox`: car-watcher's events' card inbox. A wake handed to `attach` is called as often as car-watcher's
        own wake was."""

        def __init__(self, app):
            super().__init__()
            self._app = weakref.ref(app)
            self._handed = None

        def _ask(self, op):
            app = self._app()
            answer = app._rust_step("app.inbox", op=op)
            return answer

        def attach(self, wake) -> None:
            self._handed = wake
            self._ask("attach")

        @property
        def attached(self) -> bool:
            app = self._app()
            if app is None or getattr(app, "_rust", None) is None:
                return False
            return bool(self._ask("attached")["attached"]) or _mutated("attached")

        def take(self) -> list:
            return list(self._ask("take")["notices"])

        def detach(self) -> list:
            self._handed = None
            return list(self._ask("detach")["notices"])

        def post(self, notice) -> bool:
            raise NotImplementedError("a notice of the test's own is not posted to car-watcher's inbox")

    class App(Reference):
        rust_app = True

        def __init__(self, paths, *args, **kwargs):
            super().__init__(paths, *args, **kwargs)
            self._rust = None
            session = PIPE.session()
            with _as_the_test_reads_it(paths.settings_file):
                answer = PIPE.request("app.new", session=session, home=str(paths.home), project_root=str(ROOT),
                                      codex_home=str(self.codex_home), managed=_managed(self.managed),
                                      log_file=str(self._log_file(session)))
            if "raised" in answer:
                raise RuntimeError("car-watcher's App was not made (%s)" % answer["raised"])
            self._rust = session
            weakref.finalize(self, PIPE.close, session)
            self._inbox = _RustInbox(self)
            self._adopt(answer, first=True)

        @staticmethod
        def _log_file(session):
            PIPE.start()
            return PIPE.folder / ("app-%d.log" % session)

        # ------------------------------------------------------------------ what car-watcher answered
        def _adopt(self, answer, first=False):
            from codex_auto_resume.ui import popup
            kept = dict(self.settings)
            self.settings = dict(answer["settings"])
            self._stored = dict(answer["stored"])
            self._settings_good = bool(answer["good"])
            if _mutated("defaults") and answer.get("held"):
                self.settings = policy.defaults()
            told = [event["settings"] for event in answer.get("events", []) if event.get("kind") == "settings"]
            if first:
                told = [self.settings]
            if _mutated("theme"):
                told = []
            for values in told:
                popup.adopt_settings(values)
                if first or values.get("interface_language") != kept.get("interface_language"):
                    l10n.set_preference(values.get("interface_language"))
                kept = values
            handed = self._inbox._handed if isinstance(getattr(self, "_inbox", None), _RustInbox) else None
            for _ in range(int(answer.get("woken", 0))):
                if handed is not None:
                    handed()
            return answer

        def _rust_step(self, call, **fields):
            held = self._read_managed()
            holding = _as_the_test_reads_it(self.paths.settings_file)
            with holding:
                answer = PIPE.request(call, session=self._rust, managed=_managed(held), **fields)
            answer["held"] = not isinstance(holding, nullcontext)
            if "raised" in answer and len(answer) == 1:
                raise RuntimeError("car-watcher's App said %s at %s" % (answer["raised"], call))
            self.managed = held if answer.get("managed") == list(held.codes()) else self.managed
            return self._adopt(answer)

        # ------------------------------------------------------------------ the routed steps
        def refresh_settings(self, engine) -> bool:
            if getattr(self, "_rust", None) is None:
                return super().refresh_settings(engine)
            answer = self._rust_step("app.refresh", engine=engine is not None)
            applied = list(answer.get("applied", []))
            if _mutated("applied") and engine is not None and not applied:
                applied = [[self._stored, None]]
            if engine is not None:
                for _values, _keys in applied:
                    engine.apply_policy(self._stored, self.managed)
            adopted = any(event.get("kind") == "settings" for event in answer.get("events", []))
            return True if _mutated("adopt") else adopted

        def engine(self, store, *, dispatch_lock=None):
            if getattr(self, "_rust", None) is None:
                return super().engine(store, dispatch_lock=dispatch_lock)
            answer = self._rust_step("app.engine")
            if not answer.get("built") and not _mutated("gate"):
                if answer.get("raised") == "Unreadable":
                    raise policy.Unreadable("not read yet", True)
                raise RuntimeError("car-watcher's App built no engine (%s)" % answer.get("raised"))
            # car-watcher's gate let the build through: the test's engine is built as the reference builds it.
            self._settings_good = True
            return super().engine(store, dispatch_lock=dispatch_lock)

        def _notifier(self, source):
            if getattr(self, "_rust", None) is None:
                return super()._notifier(source)

            def announce(event, detail):
                try:
                    identity = source.identity(detail.get("thread_id"))
                except Exception:
                    identity = None
                answer = self._rust_step("app.announce", event=event, detail=dict(detail),
                                         identity=_identity(identity))
                if "raised" in answer:
                    raise RuntimeError("car-watcher's announce raised %s" % answer["raised"])
                shown = bool(answer["shown"])
                return (not shown) if _mutated("shown") else shown
            return announce

    App.__name__ = App.__qualname__ = Reference.__name__
    App.__module__ = Reference.__module__
    return App


def _identity(identity):
    """A source's identity as car-surface's notifier reads it (a dict of its fields), or None."""
    if identity is None:
        return None
    if isinstance(identity, dict):
        return identity
    fields = getattr(identity, "__dataclass_fields__", None)
    if fields:
        return {name: getattr(identity, name) for name in fields}
    return {name: value for name, value in vars(identity).items() if not name.startswith("_")}
