"""CODEX_AR_CORE=rust: the watcher's `App` of `codex_auto_resume.app` as car-watcher's own App decides it (seat ui5).

`shim.install()` puts `App` below in place of `codex_auto_resume.app.App` as that module loads (`runtime.app.App`, the
class the loop's own tests start, stays the reference's). It is the reference's class with the watcher's decisions asked
of car-watcher's `App` - made over the test's own scratch home in a `car-harness serve` of this module's own
(src/rust/crates/car-harness/src/watcherapp.rs): the first read of the settings and what is in force (`settings`, `_stored`,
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
with enable_logging=False writes none). The harness always sets CAR_NO_REAL_TOAST so no toast can be
raised. CODEX_AR_APPPROXY=0 leaves App the reference's. Mutation checks only: CAR_APP_MUTATE (see `_mutated`).

Not a test module (no `test_` prefix), and stdlib only at import.
"""
from __future__ import annotations

import atexit
from contextlib import contextmanager, nullcontext
import importlib.util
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


def _beside(name):
    """A module beside this one: the shim loads by path before this folder is on sys.path."""
    spec = importlib.util.spec_from_file_location("rustdiff_" + name, Path(__file__).resolve().with_name(name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


rust_settings = _beside("rust_settings")


def wanted() -> bool:
    return os.environ.get("CODEX_AR_APPPROXY", "1") != "0"


def harness() -> Path:
    named = os.environ.get("CODEX_AR_HARNESS_EXE")
    if named:
        return Path(named)
    target = Path(os.environ["CARGO_TARGET_DIR"]) if os.environ.get("CARGO_TARGET_DIR") else ROOT / "src" / "rust" / "target"
    return target / "release" / "car-harness.exe"


def _mutated(name: str) -> bool:
    """CAR_APP_MUTATE (mutation checks only): one rule of what car-watcher answered, broken on the way back.
    `defaults` - a step made while the file could not be read hands back the defaults; `adopt` - every refresh says it adopted; `applied` - the engine
    is handed the stored settings at every refresh; `gate` - the engine is built whatever car-watcher said; `theme` -
    the host is not told the settings; `shown` - an announce's answer flipped; `attached` - the inbox says attached.
    Seat ui6: `notoast` - the toasts car-watcher raised are not run on the test's PowerShell; `noticekey` - a taken
    notice loses its key; `absent` - the test's presence says the session is locked; `clock` - the test's times are midnight;
    `nostart` - the icon car-watcher started is not handed back; `nolog` - a press's log lines are not written."""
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
            environment.update(_windows_language())
            self.process = subprocess.Popen([str(harness()), "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                            stderr=subprocess.DEVNULL, creationflags=NO_WINDOW, cwd=str(ROOT),
                                            env=environment)
        return self.process

    def session(self) -> int:
        with self.lock:
            self.next_session += 1
            return self.next_session

    def request(self, call, asks=None, **fields):
        """One call; a question the harness asks back before its reply (`{"ask": name, "args": [...]}`, seat ui6) is
        answered by `asks[name](*args)` - its value, or the class of what it raised, which is raised again here once the
        reply has come."""
        with self.lock:
            process = self.start()
            self.next_id += 1
            message = dict(fields, id=self.next_id, call=call)
            process.stdin.write((json.dumps(message, ensure_ascii=True) + "\n").encode("utf-8"))
            process.stdin.flush()
            failures = []
            while True:
                line = process.stdout.readline()
                if not line:
                    raise RuntimeError("car-harness ended (exit %s)" % process.poll())
                parsed = json.loads(line)
                if "ask" not in parsed:
                    break
                try:
                    out = {"value": (asks or {})[parsed["ask"]](*parsed.get("args", []))}
                except Exception as exc:
                    failures.append(exc)
                    out = {"raise": type(exc).__name__}
                process.stdin.write((json.dumps(out, ensure_ascii=True) + "\n").encode("utf-8"))
                process.stdin.flush()
            reply = parsed["reply"]
            if failures:
                raise failures[0]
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


def _windows_language() -> dict:
    """Seat ui6: the Windows user's most preferred UI language, as the test's process reads it, handed to the harness as
    the language override where the test's environment names none. car-watcher here asks no Windows reader yet (it hands
    every `system` choice an empty list; car-v0627-portfixb's car-platform reader comes with Integration 14), and only
    the first language counts either way (l10n.from_system), so the override answers as that reader will."""
    from codex_auto_resume import l10n
    if (os.environ.get(l10n.ENV_LANG) or "").strip():
        return {}
    try:
        tags = l10n._windows_preferred()
    except Exception:
        tags = []
    return {l10n.ENV_LANG: tags[0]} if tags else {}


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
    # The reference's two writes through `engine.store`, as App was made (seat core5: `_writes_through`).
    own_writes = {name: getattr(Reference, name) for name in ("_observe_only", "_managed_pause")}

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
            return [_notice(notifier, each) for each in self._ask("take")["notices"]]

        def detach(self) -> list:
            self._handed = None
            return [_notice(notifier, each) for each in self._ask("detach")["notices"]]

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
            # seat core5: what car-watcher holds now, against which a test's later assignment is told (`_assigned`)
            self._told = (dict(answer["settings"]), dict(answer["stored"]))
            handed = self._inbox._handed if isinstance(getattr(self, "_inbox", None), _RustInbox) else None
            for _ in range(int(answer.get("woken", 0))):
                if handed is not None:
                    handed()
            return answer

        def _assigned(self):
            """What the test assigned of `settings` / `_stored` since car-watcher last answered (seat core5:
            test_watcher_health's loop sets both before `run`), to be taken by car-watcher's App before the step."""
            told = getattr(self, "_told", None) or ({}, {})
            changed = {}
            for name, value, before in (("settings", self.settings, told[0]), ("stored", self._stored, told[1])):
                if isinstance(value, dict):
                    value = rust_settings.known(value)      # the reference's settings lack what v0.6.30 added
                    if value != before:
                        changed[name] = value
            return changed

        def _rust_step(self, call, asks=None, **fields):
            assigned = self._assigned()
            if assigned:
                fields["assigned"] = assigned
            held = self._read_managed()
            holding = _as_the_test_reads_it(self.paths.settings_file)
            with holding:
                answer = PIPE.request(call, asks=asks, session=self._rust, managed=_managed(held), **fields)
            answer["held"] = not isinstance(holding, nullcontext)
            if "raised" in answer and len(answer) == 1:
                raise RuntimeError("car-watcher's App said %s at %s" % (answer["raised"], call))
            self.managed = held if answer.get("managed") == list(held.codes()) else self.managed
            return self._adopt(answer)

        # ------------------------------------------------------------------ the routed steps
        def refresh_settings(self, engine) -> bool:
            if getattr(self, "_rust", None) is None:
                return super().refresh_settings(engine)
            answer = self._rust_step("app.refresh", engine=engine is not None, store=self._writes_through(engine))
            applied = list(answer.get("applied", []))
            if _mutated("applied") and engine is not None and not applied:
                applied = [[self._stored, None]]
            if engine is not None:
                for _values, _keys in applied:
                    engine.apply_policy(self._stored, self.managed)
            adopted = any(event.get("kind") == "settings" for event in answer.get("events", []))
            return True if _mutated("adopt") else adopted

        def _writes_through(self, engine) -> bool:
            """Whether car-watcher's reload writes Observe only and the administrator's pause into the state (seat core5):
            where the reference writes them, through `engine.store` - so only for an engine whose store is the state at
            this home's own state folder, and never where the test stood in for either write itself (`_observe_only`,
            `_managed_pause` patched on the instance or the class)."""
            held = getattr(engine, "store", None)
            folder = getattr(held, "state_dir", None)
            if engine is None or folder is None:
                return False
            for name, own in own_writes.items():
                if name in self.__dict__ or getattr(type(self), name) is not own:
                    return False
            try:
                return Path(folder).resolve() == Path(self.paths.state_dir).resolve()
            except (OSError, TypeError, ValueError):
                return False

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

        def _start_tray(self, stop):
            """car-watcher's start_tray (seat ui6): whether the icon is wanted, and what its `surfaces` event carries; the
            host's answer is the icon made here as the C# host makes it from that event (HostSurfaces.Start), with the
            wires the host's own sources give it (`_host_wires`), its start() the answer car-watcher waits for."""
            if getattr(self, "_rust", None) is None or os.name != "nt":
                return super()._start_tray(stop)
            made = []

            def surfaces(event):
                icon_tray = self._host_icon(event)
                made.append(icon_tray)
                return bool(icon_tray.start())

            answer = self._rust_step("app.start_tray", asks={"surfaces": surfaces})
            if _mutated("nostart") or not answer.get("started") or not made:
                return None
            self._tray = made[0]
            return made[0]

        def _host_icon(self, event):
            """tray.Tray made as HostSurfaces.Start makes the TrayIcon: the icon, catalog, edition and demo name the event
            carries, the days, the log, and the host's actions - the card stack's inbox (TrayIcon posts cards_attached),
            its buttons (CardStack posts notice_action, which car-watcher's press answers: `_notice_action`) and its
            ending (CardStack posts notice_complete: notifier.complete) - where the host's sources wire them; the rest of
            the icon's actions as the reference's App hands them (the host posts each to the watcher)."""
            from codex_auto_resume import config
            from codex_auto_resume.control import Control
            from codex_auto_resume.runtime.app import StopEvent
            from codex_auto_resume.ui import tray
            home = self.paths.home
            wires = _host_wires()

            def toggle(paused):
                Control(self.paths, plug=self.plug).set_enabled(bool(paused))

            icon = Path(event.get("icon") or (config.PROJECT_ROOT / "assets" / "codex-auto-resume.ico"))
            try:
                names = self.source()
            except Exception:
                names = None
            kwargs = dict(icon_path=icon, strings=dict(event.get("strings") or {}), days=True,
                          on_open=lambda: tray.open_dashboard(home), on_toggle=toggle,
                          on_pending=lambda: tray.open_dashboard(home, "pending"),
                          on_stop=lambda: StopEvent(str(self.paths.state_dir)).signal(),
                          control=Control(self.paths, plug=self.plug), pending_source=names,
                          on_dashboard=lambda row=None: tray.open_dashboard(home, "pending", row=row),
                          log=self.logger.info, demo_name=event.get("demo"), on_demo=self._demo,
                          edition=event.get("edition"))
            if wires["inbox"]:
                kwargs["inbox"] = self._inbox
            if wires["action"]:
                kwargs["on_notice_action"] = self._notice_action
            if wires["complete"]:
                kwargs["on_notice_complete"] = notifier.complete
            return tray.Tray(**kwargs)

        def _notice_action(self, uri):
            """car-watcher's card press (seat ui6: surface::activate_with through car-harness app.notice_action): its one
            word; its log lines go to this App's log, the Dashboard and a chat are opened by the test's tray.open_dashboard
            and tray.open_chat (asked back), and a notice it announces meets the test's presence and PowerShell. A test
            that patched notifier.activate holds the reference's own wiring of it, so it is the reference's (super)."""
            if getattr(self, "_rust", None) is None or _patched("activate"):
                return super()._notice_action(uri)
            from codex_auto_resume import pwsh
            from codex_auto_resume.ui import tray
            asks = {"open_dashboard": lambda home, page: tray.open_dashboard(Path(home), page),
                    "open_chat": lambda home, thread: tray.open_chat(Path(home), thread)}
            answer = self._rust_step("app.notice_action", asks=asks, uri=uri, presence=_presence_of(notifier),
                                     powershell=pwsh.executable() is not None, times=[])
            _run_toasts(pwsh, answer)
            lines = [] if _mutated("nolog") else answer.get("lines", [])
            for line in lines:
                self.logger.info(line)
            return answer.get("result")

        def _notifier(self, source):
            # The reference's own by name, not `super()`: a test calls `App._notifier(host, source)` unbound on a host of
            # its own (test_notice_card's SimpleNamespace), which zero-argument super() refuses (Integration 16).
            if getattr(self, "_rust", None) is None:
                return Reference._notifier(self, source)
            reference = Reference._notifier(self, source)

            def announce(event, detail):
                # A test that patched what car-watcher's announce replaces (the notice's building, its delivery, the
                # toast above PowerShell) holds the reference's own wiring of it: that announce is the reference's.
                if _patched("build", "deliver", "show_content", "show"):
                    return reference(event, detail)
                try:
                    identity = source.identity(detail.get("thread_id"))
                except Exception:
                    identity = None
                # Seat ui6: the test's presence and PowerShell stand in for this PC's (car-watcher notices.rs
                # StandIn): what `notifier._presence()` answers as the test has it, and whether `pwsh.executable()`
                # finds one; each toast car-watcher raised is then run on the test's own `pwsh.run`.
                from codex_auto_resume import pwsh
                presence = _presence_of(notifier)
                answer = self._rust_step("app.announce", event=event, detail=dict(detail),
                                         identity=_identity(identity), presence=presence,
                                         powershell=pwsh.executable() is not None, times=_times_of(detail))
                if "raised" in answer:
                    raise RuntimeError("car-watcher's announce raised %s" % answer["raised"])
                _run_toasts(pwsh, answer)
                shown = bool(answer["shown"])
                return (not shown) if _mutated("shown") else shown
            return announce

    from codex_auto_resume import notify, pwsh
    for name, held in (("activate", notifier), ("build", notifier), ("deliver", notifier), ("show_content", notify),
                       ("show", notify), ("run", pwsh)):
        _REFERENCE.setdefault(name, (held, getattr(held, name)))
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


# The reference's own functions the routes replace or stand in for, as the modules held them when App was made.
_REFERENCE = {}


def _patched(*names) -> bool:
    """Whether the test has put something of its own in place of any of these reference functions now."""
    return any(getattr(_REFERENCE[name][0], name) is not _REFERENCE[name][1] for name in names if name in _REFERENCE)


def _run_toasts(pwsh, answer):
    """Each toast car-watcher raised through its stand-in PowerShell, run on the test's own `pwsh.run` - only where the
    test stood one in: the real PowerShell is never started from here (the harness has none either; a test that reached
    it would fail tests/no_real_toast.py's guard)."""
    runs = [] if _mutated("notoast") or not _patched("run") else list(answer.get("runs", []))
    for script, values, timeout in runs:
        code = pwsh.run(script, dict(values), timeout=timeout)
        if code != 0:
            raise RuntimeError("the test's PowerShell answered %r where car-watcher's stand-in answered 0" % (code,))


def _host_wires():
    """Read the native tray's posts, including the path that actually owns the card stack."""
    source = Path(os.environ.get("CAR_APP_GUI_ROOT") or ROOT / "src/rust/crates/car-tray/src")

    def posts(name, call):
        try:
            return call in (source / name).read_text(encoding="utf-8")
        except OSError:
            return False

    return {"inbox": posts("surfaces.rs", "self.cards.is_some().then_some(Action::CardsAttached)"),
            "action": posts("card.rs", "actions.ask(Action::NoticeAction(uri.clone())"),
            "complete": posts("cards.rs", "self.actions.post(Action::NoticeComplete {")}


def _frozen(value):
    """A JSON list as the reference's frozen notice holds it: a tuple, all the way down."""
    if isinstance(value, list):
        return tuple(_frozen(each) for each in value)
    return value


def _notice(notifier, value):
    """A notice car-watcher's inbox handed back (car-surface `Notice::to_value`) as the reference's notifier.Notice
    (seat ui6): its actions and content tuples of pairs, as `build` freezes them."""
    fields = dict(value)
    for name in ("actions", "content"):
        fields[name] = _frozen(fields.get(name, []))
    if _mutated("noticekey"):
        fields["key"] = None
    return notifier.Notice(**fields)


def _presence_of(notifier):
    """`notifier._presence()` as the test has it (it patches it), read once for the announce: its answers, or None
    where it raised (the reference's `deliver` reads a raising probe as no answers)."""
    try:
        answers = dict(notifier._presence() or {})
    except Exception:
        return None
    if _mutated("absent"):
        answers["session_locked"] = True
    return answers


def _times_of(detail):
    """`notify._local_time(when)` as the test has it (it patches it) for every moment the detail names, as
    [when, text] pairs: car-watcher's notice speaks those hours and minutes (car-harness TestClock)."""
    from codex_auto_resume import notify
    said = []
    for value in dict(detail).values():
        if isinstance(value, (int, float)) and not isinstance(value, bool):
            try:
                said.append([value, str(notify._local_time(value))])
            except Exception:
                continue
    if _mutated("clock"):
        said = [[when, "00:00"] for when, _text in said]
    return said
