"""Seat proxy5a: the run kinds - headless_run, compact_continue, model_fallback (and silent_continuation's code) - on
car-adv, their world asked of the test (advserve ops_proxy5a.rs `run_world`).

The runtime's code of each (`runtime._code_of(...)`, a RustCode) and a code a test makes itself (`HeadlessRunCode(None,
follower=...)`, `CompactContinue(None, turns=..., session=..., follower=..., app_running=...)`, `ModelFallback(...)`,
`SilentContinuation(None)`) answer the same seams, each read of what the test set on the code as the reference's own
code reads it:

    run_open       `code._open(capability)`: the session; none set - no session opens (the reference's default is
                   a live session against the Codex the watcher drives, never opened here)
    run_follower   `code.follower`: an advproxy Follower (its session), else the process's own
    run_app        `code._app()`: none set - the look raises (the reference's default reads this PC's processes)
    run_latest     `code._turns.latest(thread)`, else `Turns(inuse.home(paths))` of the code's own module (guarded:
                   never this PC's Codex home, never outside the run)
    run_turn_code  the same reader's `turn_code(thread, turn)`
    run_unheld     `code._unheld(thread)`: none set - the look raises
"""
from __future__ import annotations

from .pipe import PIPE, plain

MODULES = {"headless_run": "engine.headless", "compact_continue": "engine.compact",
           "model_fallback": "engine.fallback", "silent_continuation": "engine.silent"}


def _worlds():
    from . import worlds
    return worlds


def _set(code, name):
    return code.__dict__.get(name) if code is not None else None


def _run_open(runtime, capability, code, asking):
    worlds = _worlds()
    opener = _set(code, "_open")
    if opener is None:
        raise OSError("advproxy: no live session is opened")
    try:
        made = opener(asking)
    except Exception as error:   # noqa: BLE001 - said as the session's own raise, or re-raised
        return worlds._session_error(error)
    return worlds._keep(runtime, made)


def _run_follower(runtime, capability, code):
    """advproxy's Follower: its session; none set: None (the process's own); an object of the test's own: asked by
    name (`run_follow`)."""
    from .proxy5a_headless import Follower
    found = _set(code, "follower")
    if found is None:
        return None
    return found._session if isinstance(found, Follower) else {"own": True}


def _run_follow(runtime, capability, code, method, arguments):
    """The test's own follower's `live()`, `stop(key, reason)`, `drain(capability)`."""
    return plain(getattr(_set(code, "follower"), method)(*arguments))


def _run_app(runtime, capability, code):
    look = _set(code, "_app")
    if look is None:
        raise OSError("advproxy: this PC's processes are never read")
    return plain(look())


def _reader(runtime, capability, code):
    found = _set(code, "_turns")
    if found is not None:
        return found
    worlds = _worlds()
    return worlds._module(capability).Turns(worlds._default_home(runtime, capability))


def _run_latest(runtime, capability, code, thread):
    return _worlds()._plain_turn(_reader(runtime, capability, code).latest(thread))


def _run_turn_code(runtime, capability, code, thread, turn):
    return plain(_reader(runtime, capability, code).turn_code(thread, turn))


def _run_unheld(runtime, capability, code, thread):
    look = _set(code, "_unheld")
    if look is None:
        raise OSError("advproxy: no holder look of this PC's")
    return plain(look(thread))


SEAMS = {"run_open": _run_open, "run_follower": _run_follower, "run_follow": _run_follow, "run_app": _run_app, "run_latest": _run_latest,
         "run_turn_code": _run_turn_code, "run_unheld": _run_unheld}


# ------------------------------------------------------------------ a run kind's code a test makes itself

class _MadeRoute:
    """A route a test-made code answered P16 with: car-adv's, what it was made with read back."""

    def __init__(self, found):
        self.__dict__.update({name: found.get(name) for name in ("mode", "seconds", "model", "capability", "key")})
        self.route = found["route"]

    def resume(self, *unused, **unused_keywords):
        raise TypeError("advproxy: a test-made code's route is not resumed here")


def _route_class():
    from .proxy5a_headless import HeadlessRun

    class MadeRoute(_MadeRoute, HeadlessRun):
        __init__ = _MadeRoute.__init__
        resume = _MadeRoute.resume

        def __getattr__(self, name):
            raise AttributeError(name)
    return MadeRoute


_MADE = []


class _RunCode:
    CAPABILITY = ""

    def __init__(self, paths, *, turns=None, session=None, follower=None, app_running=None, unheld_now=None):
        self.paths = paths
        self._turns, self._open, self.follower, self._app, self._unheld = turns, session, follower, app_running, \
            unheld_now
        self._scoped = None
        self._session = PIPE.session(self)
        _MADE.append(self)
        home = getattr(paths, "home", None)
        self._call("new", home=None if home is None else str(home))

    def _call(self, method, **fields):
        return PIPE.request(self._session, "p5a", method="runcode." + method, capability=self.CAPABILITY, **fields)

    def raised(self, reply):
        from .runtime import _Session
        return _Session.raised(self, reply)

    def answer(self, line):
        kind = line.get("ask")
        if kind == "standin":
            method, args = line["method"], line.get("args") or []
            if method == "runs.started":
                key, thread, started_at, ends_by = args
                return plain(self._scoped.runs.started(key, thread, started_at=started_at, ends_by=ends_by))
            if method == "runs.owe":
                key, thread, model, started_at, ends_by = args
                return plain(self._scoped.runs.owe(key, thread, model, started_at=started_at, ends_by=ends_by))
            found = self._scoped
            for name in method.split("."):
                found = getattr(found, name)
            return plain(found(*args))
        if kind == "errand_guard":
            return self._errand.guard(line.get("method"))
        if kind == "world":
            worlds = _worlds()
            seam = line["seam"]
            handler = SEAMS.get(seam) or worlds.SEAMS[seam]
            return plain(handler(self, line["capability"], self, *(line.get("args") or [])))
        raise LookupError(kind)

    def bind(self, scoped):
        self._scoped = scoped
        self._call("bind")

    def _hook(self, name, *arguments):
        from .proxy4a_codes import _said
        found = self._call("hook", hook=name, args=[plain(each) for each in arguments])
        if isinstance(found, dict) and "route" in found:
            return _route_class()(found)
        return _said(found)

    def admission(self, failure):
        return self._hook("admission", failure)

    def gate(self, name, record, facts):
        return self._hook("gate", name, record, facts)

    def unloaded(self, record):
        return self._hook("unloaded", record)

    def delivery(self, record):
        return self._hook("delivery", record)

    def schedule(self, record, eligible_at):
        return self._hook("schedule", record, eligible_at)

    def tick(self, view):
        from codex_auto_resume.domain.plug import DEFER
        found = self._call("tick")
        if isinstance(found, dict) and "defer" in found:
            return DEFER
        return _RunErrand(self, found["errand"])

    def eligibility(self):
        from codex_auto_resume.domain.plug import Widening
        found = self._hook("eligibility")
        return frozenset(Widening(each) for each in found) if isinstance(found, (set, tuple, list)) else found


class _RunErrand:
    """A test-made code's P8 errand: run with the test's guards (`errand.run(guards)`: a factory of a context manager
    whose value is core's guard's answer), each entered and left as car-adv's errand asks."""

    def __init__(self, code, number):
        self.code, self.number, self._guards, self._held = code, number, None, []

    def run(self, guards):
        self.code._errand = self
        self._guards = guards
        return self.code._call("errand", errand=self.number)

    def guard(self, method):
        if method == "enter":
            held = self._guards()
            self._held.append(held)
            return held.__enter__() is True
        held = self._held.pop()
        held.__exit__(None, None, None)
        return None


class HeadlessRunCode(_RunCode):
    CAPABILITY = "headless_run"

    def __init__(self, paths, *, session=None, follower=None, app_running=None, clock=None):
        if clock is not None:
            raise TypeError("advproxy: a HeadlessRunCode clock of the test's own is not forwarded")
        super().__init__(paths, session=session, follower=follower, app_running=app_running)


class CompactContinue(_RunCode):
    CAPABILITY = "compact_continue"

    def __init__(self, paths, *, turns=None, session=None, follower=None, app_running=None):
        super().__init__(paths, turns=turns, session=session, follower=follower, app_running=app_running)


class ModelFallback(_RunCode):
    CAPABILITY = "model_fallback"


class SilentContinuation(_RunCode):
    CAPABILITY = "silent_continuation"

    def __init__(self, paths):
        super().__init__(paths)
