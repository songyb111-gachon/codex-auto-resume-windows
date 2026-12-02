"""Seat proxy5a2: the goal continuation and the marker-free channel a test makes itself, codex.goals' reader and
protocol.submitted - car-adv's (advserve call `p5a2`, ops_proxy5a2.rs).

* `GoalContinuation(paths, session=, home=, view=, measured=, clock=)` is car-adv's code, its world asked of this
  object as the runtime's code's is (worlds.py `session`, `goal_read`, `m2b`, `clock`: the object is its own
  `runtime`). Its `_goal`, `_m2b` and `_session` are the reference's own reads of the world - the goals database through
  the forwarded `Goals`, M2b through the forwarded `m2b_passed`, the session the test's - and a test's
  `patch.object(GoalContinuation, "_session", ...)` is what both this and the runtime's code meet (worlds.py `_class`).
  `resume` and `send` are car-adv's route and channel (test seam `GoalContinuation::hands`); a launch guard the test
  hands is entered and left as car-adv asks (`guard`, test seam markerfree `LaunchGuard`), core's look asked (`still`:
  `look() is True`, a raise a no - the reference's `_yes`).
* `MarkerFreeContinuation(paths, session=)`: car-adv's, its session the test's opener; `markerfree.make` is the
  reference's factory of this class.
* `m2b_passed(view, measured)`: car-adv's, M2b's entry handed with whether it is a tuple.
* `Goals(home)`: car-adv's `codex::goals`; `_connect` is the reference's (read-only) opener, called with the file car-adv
  chose before it reads (`patch.object(Goals, "_connect", wraps=...)` sees which); Goal and GoalsUnavailable the
  reference's.
* `submitted(session, method, params)`: car-adv's `session::submitted` over the test's session, written now and read when
  the answer is asked.
"""
from __future__ import annotations

import os
from pathlib import Path
import sqlite3
import time

from .pipe import PIPE, plain

_LIVE = []


def _worlds():
    from . import worlds
    return worlds


def _request(number, method, **fields):
    return PIPE.request(number, "p5a2", method=method, **fields)


def _home_of(paths):
    home = getattr(paths, "home", None)
    return None if home is None else str(home)


class _OwnWorld:
    """A code a test made itself: its own `runtime` for worlds.py's SEAMS (`paths`, `__dict__`), and the guard and the
    look of the call it is in."""

    _guard = None
    _still = None
    _number = 0

    def raised(self, reply):
        from .runtime import _Session
        return _Session.raised(self, reply)

    def answer(self, line):
        kind = line.get("ask")
        if kind == "world":
            worlds = _worlds()
            return plain(worlds.SEAMS[line["seam"]](self, line["capability"], self, *(line.get("args") or [])))
        if kind == "guard":
            guard = self.__dict__.get("_guard")
            if line.get("method") == "enter":
                return guard.__enter__() is True
            if line.get("raised"):
                failure = RuntimeError("advproxy: the block inside the launch guard raised")
                guard.__exit__(RuntimeError, failure, None)
            else:
                guard.__exit__(None, None, None)
            return None
        if kind == "still":
            look = self.__dict__.get("_still")
            try:
                return look() is True
            except Exception:   # noqa: BLE001 - the reference's `_yes`: a look that raises is no
                return False
        raise LookupError(kind)


def _session_of(code, capability):
    """The reference's `_session()`: the code's `_open()` where it has one, else `Session(inuse.backend(paths),
    capability=...)` - that backend guarded (worlds.py `_default_backend`: never an engine or a Codex home outside the
    run). `code` is the forwarder or worlds.py's shadow of the runtime's code."""
    opened = code._open
    if opened is not None:
        return opened()
    from codex_auto_resume_advanced.codex import protocol
    worlds = _worlds()
    module = worlds._module(capability)
    return getattr(module, "Session", protocol.Session)(worlds._default_backend(module, code.paths),
                                                       capability=capability)


def _said(found):
    from .proxy4a_codes import _said as said
    return said(found)


class GoalContinuation(_OwnWorld):
    """car-adv's goal continuation, made for this instance."""

    def __init__(self, paths, *, session=None, home=None, view=None, measured=None, clock=time.time):
        self.paths = paths
        self.clock = clock
        self._open, self._home, self._view, self._measured = session, home, view, measured
        self._number = PIPE.session(self)
        _LIVE.append(self)
        _request(self._number, "goal.new", home=_home_of(paths))

    # the reference's own reads of the world (worlds.py calls them on a shadow of the runtime's code too)
    @staticmethod
    def _reference():
        return GoalContinuation.__advproxy_reference__

    def _goal(self, thread_id):
        return GoalContinuation._reference()._goal(self, thread_id)

    def _m2b(self) -> bool:
        return GoalContinuation._reference()._m2b(self)

    def _session(self):
        return _session_of(self, "goal_continuation")

    def _hook(self, name, *arguments):
        found = _request(self._number, "goal.hook", hook=name, args=[plain(each) for each in arguments])
        if isinstance(found, dict) and found.get("self"):
            return self
        return _said(found)

    def unloaded(self, record):
        return self._hook("unloaded", record)

    def gate(self, name, record, facts):
        return self._hook("gate", name, record, facts)

    def sender(self, record, backend):
        return self._hook("sender", record)

    def resume(self, thread_id, *, launch_guard=None, still_unloaded=None):
        self._guard, self._still = launch_guard, still_unloaded
        try:
            return _request(self._number, "goal.resume", thread_id=plain(thread_id), guard=launch_guard is not None,
                            still=still_unloaded is not None)
        finally:
            self._guard = self._still = None

    def send(self, thread_id, prompt, *, launch_guard=None, client_id=None):
        self._guard = launch_guard
        try:
            return _request(self._number, "goal.send", thread_id=plain(thread_id), prompt=plain(prompt),
                            client_id=plain(client_id), guard=launch_guard is not None)
        finally:
            self._guard = None


def m2b_passed(view, measured) -> bool:
    from codex_auto_resume_advanced.vocabulary import Measurement
    entry = measured.get(Measurement.M2B) if isinstance(measured, dict) else None
    return bool(_request(0, "goal.m2b_passed", view=plain(view) if isinstance(view, dict) else None,
                         entry=plain(entry), tuple=isinstance(entry, tuple)))


class MarkerFreeContinuation(_OwnWorld):
    """car-adv's marker-free continuation, made for this instance."""

    def __init__(self, paths, *, session=None):
        self.paths = paths
        self._open = session
        self._number = PIPE.session(self)
        _LIVE.append(self)
        _request(self._number, "markerfree.new", home=_home_of(paths))

    def _hook(self, name, *arguments):
        found = _request(self._number, "markerfree.hook", hook=name, args=[plain(each) for each in arguments])
        if isinstance(found, dict) and found.get("self"):
            return self
        return _said(found)

    def sender(self, record, backend):
        return self._hook("sender", record)

    def delivery(self, record):
        return self._hook("delivery", record)

    def _session(self):
        return _session_of(self, "marker_free_continuation")

    def send(self, thread_id, prompt, *, launch_guard=None, client_id=None):
        self._guard = launch_guard
        try:
            return _request(self._number, "markerfree.send", thread_id=plain(thread_id), prompt=plain(prompt),
                            client_id=plain(client_id), guard=launch_guard is not None)
        finally:
            self._guard = None


# ------------------------------------------------------------------ codex.goals

def _goals_module():
    import sys
    return sys.modules["codex_auto_resume_advanced.codex.goals"]


def _unavailable(found):
    if isinstance(found, dict) and "unavailable" in found:
        raise _goals_module().GoalsUnavailable(found["unavailable"])
    return found


class Goals:
    """car-adv's goals reader of the Codex home `home`."""

    def __init__(self, home):
        found = _unavailable(_request(0, "goals.home", home=os.fspath(home)))
        self.home = Path(found["home"])

    @staticmethod
    def _connect(path):
        return Goals.__advproxy_reference__._connect(path)

    def read(self, thread_id):
        module = _goals_module()
        newest = _unavailable(_request(0, "goals.newest", home=str(self.home)))
        try:
            type(self)._connect(Path(newest["path"])).close()
        except (sqlite3.Error, OSError, ValueError):
            raise module.GoalsUnavailable("the goals database cannot be read") from None
        found = _unavailable(_request(0, "goals.read", home=str(self.home), thread_id=plain(thread_id)))["goal"]
        if found is None:
            return None
        from codex_auto_resume_advanced.vocabulary import GoalStatus
        return module.Goal(found["goal_id"], GoalStatus(found["status"]), found["updated_at_ms"])


# ------------------------------------------------------------------ protocol.submitted

class _Held(_OwnWorld):
    """The test's session a submitted request is written in: its own runtime for the `object` seam."""

    def __init__(self, session):
        self.paths = None
        self._world_objects = {1: session}
        self._number = PIPE.session(self)
        _LIVE.append(self)


def _session_raise(found):
    from codex_auto_resume.domain.errors import AdapterError
    from codex_auto_resume_advanced.codex import protocol
    import builtins
    error = found.get("error")
    if error == "SessionRefused":
        return protocol.SessionRefused("method not permitted for this session")
    if error == "AdapterError":
        return AdapterError(found.get("code") or "adapter")
    if error == "RefusedByCodex":
        return protocol._refused_by_codex(found.get("method"), found.get("number"))
    made = getattr(builtins, str(error), None)
    return made() if isinstance(made, type) and issubclass(made, BaseException) else RuntimeError(error)


def submitted(session, method, params=None):
    held = _Held(session)
    _request(held._number, "submitted.new", object=1, request=method, params=plain(params))

    def pending():
        found = _request(held._number, "submitted.answer")
        if "answer" in found:
            return found["answer"]
        raise _session_raise(found)
    return pending
