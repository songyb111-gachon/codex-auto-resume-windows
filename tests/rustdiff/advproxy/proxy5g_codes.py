"""Seat proxy5g: what a test makes or calls itself of the four codes withheld before, car-adv's (advserve call `p5g`,
ops_proxy5g.rs), every hand asked back of this object (proxy5g_worlds.py SEAMS) as the runtime's code's are.

    win.waketimer       WakeTimer(kernel=..., power=...) over the test's kernel32 and powrprof (none handed: refused,
                        never ctypes' own), filetime (the reference's integer, of any size)
    engine.wake         WakeForReset: `WakeForReset._anchor_due(wake, now)` on a test's own object, its `_scoped` asked
    engine.updatecheck  offer, said, english, encode, decode, script_of, run_check (over the test's patched
                        pwsh.executable and subprocess.Popen), IdleUpdateCheck(paths, run=..., managed=..., ...)
    engine.analytics    UsageAnalytics(paths, homes=..., source=..., clock=..., local=...)
"""
from __future__ import annotations

import os
from pathlib import Path

from .pipe import PIPE, plain


def _home(paths):
    home = getattr(paths, "home", None)
    return None if home is None else os.fspath(home)


class _Asked:
    """A forwarder whose car-adv object asks it back: its world's seams (proxy5g_worlds.py, this object the code) and
    its `_scoped` stand-in by name."""

    _standin = None

    def raised(self, reply):
        from .runtime import _Session
        return _Session.raised(self, reply)

    def answer(self, line):
        kind = line.get("ask")
        arguments = line.get("args") or []
        if kind == "world":
            from .proxy5g_worlds import SEAMS
            return plain(SEAMS[line["seam"]](self, line.get("capability"), self, *arguments))
        if kind == "standin":
            found = self._standin
            for name in line["method"].split("."):
                found = getattr(found, name)
            return plain(found(*arguments))
        raise LookupError(kind)

    def _p5g(self, method, **fields):
        return PIPE.request(self._session, "p5g", method=method, **fields)


# ---------------------------------------------------------------- win.waketimer

class WakeTimer(_Asked):
    """win/waketimer's WakeTimer, car-adv's: its kernel32 and powrprof calls made on the test's `kernel` and `power`
    as the reference makes them through ctypes; one not handed is refused (no real timer, no power setting read)."""

    def __init__(self, *, kernel=None, power=None):
        self._kernel_object, self._power_object = kernel, power
        self._session = PIPE.session(self)
        self._p5g("waketimer.new", kernel=kernel is not None, power=power is not None)

    @property
    def due(self):
        return self._p5g("waketimer.due")

    def on_battery(self) -> bool:
        return self._p5g("waketimer.on_battery")

    def allowed(self) -> bool:
        return self._p5g("waketimer.allowed")

    def set(self, epoch_seconds) -> bool:
        try:
            seconds = float(epoch_seconds)          # the reference's `float(...)`, inside its own `try`
        except Exception:                           # noqa: BLE001
            return False
        return self._p5g("waketimer.set", args=[seconds])

    def cancel(self) -> bool:
        return self._p5g("waketimer.cancel")

    def close(self) -> None:
        self._p5g("waketimer.close")


def filetime(epoch_seconds) -> int:
    """`filetime(epoch_seconds)`: car-adv's integer, as the reference's (`float(...)` the reference's own)."""
    return int(PIPE.request(0, "p5g", method="waketimer.filetime", seconds=float(epoch_seconds)))


# ---------------------------------------------------------------- win.stopflag

def event_name(paths) -> str:
    """`event_name(paths)`: car-adv's name of the stop event of the state folder (core's StopEvent's)."""
    return PIPE.request(0, "p5g", method="stopflag.event_name", state_dir=str(paths.state_dir))


class StopFlag(_Asked):
    """win/stopflag's StopFlag, car-adv's: its kernel32 calls made on the test's `kernel` (the name it is handed is the
    test's own scratch state folder's); none handed: refused.rs's NoEvents - no named event is ever made or opened."""

    def __init__(self, paths, *, kernel=None):
        self._kernel_object = kernel
        self._session = PIPE.session(self)
        self._p5g("stopflag.new", state_dir=str(paths.state_dir), kernel=kernel is not None)

    def hold(self) -> bool:
        return self._p5g("stopflag.hold")

    def signalled(self) -> bool:
        return self._p5g("stopflag.signalled")

    def wait(self, seconds) -> bool:
        return self._p5g("stopflag.wait", seconds=float(seconds))

    def release(self) -> None:
        self._p5g("stopflag.release")


# ---------------------------------------------------------------- engine.supervise

class _Looks(_Asked):
    def __init__(self):
        self.paths = None
        self._session = PIPE.session(self)


def supervise_view(runtime) -> dict:
    """`supervise.view(runtime)`: car-adv's over the runtime's own answer (crash_restart armed or not) and its logs
    folder, core's `_process_there` asked (proxy5g_worlds.py p5g_process_there)."""
    from codex_auto_resume_advanced.vocabulary import ArmingState
    try:
        armed = runtime.states().get("crash_restart") == ArmingState.ARMED
        logs = os.fspath(runtime.paths.logs_dir)
    except (OSError, ValueError, AttributeError):
        return {}
    looks = _Looks()
    return PIPE.request(looks._session, "p5g", method="supervise.view", armed=armed, logs_dir=logs)


# ---------------------------------------------------------------- engine.wake

class _Standing(_Asked):
    def __init__(self, scoped):
        self._standin = scoped
        self._session = PIPE.session(self)


class WakeForReset:
    """engine.wake's WakeForReset: car-adv's. A test calls `WakeForReset._anchor_due(wake, now)` on an object of its
    own whose `_scoped` answers `armed`, `options_of` and `stamped_of`: car-adv's code bound to that `_scoped`."""

    def __init__(self, paths, *, timer=None, start=None):
        raise TypeError("advproxy: a test's own WakeForReset is not forwarded; the runtime's code is (worlds.py)")

    def _anchor_due(self, now):
        standing = _Standing(getattr(self, "_scoped", None))
        return PIPE.request(standing._session, "p5g", method="wake.anchor_due", now=now,
                            home=_home(getattr(self, "paths", None)))


# ---------------------------------------------------------------- engine.updatecheck

def _printed(printed):
    return printed if isinstance(printed, str) else str(printed or "")


def offer(code, printed):
    found = PIPE.request(0, "p5g", method="update.offer", args=[plain(code), _printed(printed)])
    return None if found is None else (found[0], found[1])


def said(answered, why=None) -> str:
    if answered is not None:
        code, printed = answered
        answered = [plain(code), _printed(printed)]
    return PIPE.request(0, "p5g", method="update.said", args=[answered, why if isinstance(why, str) else None])


def english(why) -> str:
    return PIPE.request(0, "p5g", method="update.english", args=[why if isinstance(why, str) else None])


def encode(version):
    return PIPE.request(0, "p5g", method="update.encode", args=[plain(version)])


def decode(value):
    found = PIPE.request(0, "p5g", method="update.decode", args=[plain(value)])
    return None if found is None else (found[0], found[1])


def script_of(paths) -> Path:
    return Path(PIPE.request(0, "p5g", method="update.script_of", home=os.fspath(paths.home)))


class _Hands(_Asked):
    """run_check's hands: this process's patched `pwsh.executable`, `os.environ`, patched `subprocess.Popen`."""

    def __init__(self):
        self.paths = None
        self._session = PIPE.session(self)


def run_check(script, home, seconds=None, said=None):
    """car-adv's run_check over the test's hands (proxy5g_worlds.py p5g_exe, p5g_environ, p5g_popen): what it answered,
    and why it did not, put on `said` as the reference's puts it."""
    from codex_auto_resume_advanced.engine import updatecheck
    why = said if isinstance(said, list) else []
    hands = _Hands()
    found = PIPE.request(hands._session, "p5g", method="update.run_check", script=str(script), home_text=str(home),
                         seconds=updatecheck.CHECK_SECONDS if seconds is None else seconds)
    why.extend(found["said"])
    answered = found["answered"]
    return None if answered is None else (answered[0], answered[1])


class IdleUpdateCheck(_Asked):
    """engine.updatecheck's IdleUpdateCheck, car-adv's: `run`, `managed`, `start`, `installed`, `log` the test handed
    asked as the runtime's code's are (proxy5g_worlds.py); its `_check()` and `_line` car-adv's."""

    def __init__(self, paths, *, run=None, managed=None, start=None, installed=None, log=None):
        self.paths = paths
        for name, value in (("_run", run), ("_managed", managed), ("_start", start), ("_installed", installed),
                            ("_log", log)):
            if value is not None:
                self.__dict__[name] = value
        self._session = PIPE.session(self)
        self._p5g("update.new", home=_home(paths))

    def bind(self, scoped):
        self._standin = scoped
        self._p5g("update.bind")

    def _check(self):
        self._p5g("update.check")

    @property
    def _line(self):
        return self._p5g("update.line")

    def offered(self):
        found = self._p5g("update.offered")
        return None if found is None else (found[0], found[1])


# ---------------------------------------------------------------- engine.analytics

class _Errand:
    __slots__ = ("code",)

    def __init__(self, code):
        self.code = code

    def run(self, guard):
        return self.code.ingest()


class UsageAnalytics(_Asked):
    """engine.analytics' UsageAnalytics, car-adv's: the `homes`, `source`, `clock` and `local` the test handed asked
    (proxy5g_worlds.py); none handed: no Codex home of this PC's named (refused), car-adv's own clocks."""

    def __init__(self, paths, *, homes=None, source=None, clock=None, local=None):
        self.paths = paths
        for name, value in (("_homes", homes), ("_source", source), ("_clock", clock), ("_local", local)):
            if value is not None:
                self.__dict__[name] = value
        self._session = PIPE.session(self)
        self._p5g("analytics.new", home=_home(paths), local=local is not None)

    def bind(self, scoped):
        self._standin = scoped
        self._p5g("analytics.bind")

    def ingest(self):
        self._p5g("analytics.ingest")
        return None

    def tick(self, view):
        from codex_auto_resume.domain.plug import DEFER
        found = self._p5g("analytics.tick")
        return DEFER if "defer" in found else _Errand(self)
