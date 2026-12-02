"""Seat proxy5a: `codex.headless` forwarded - the one run a process may have, car-adv's (advserve call `p5a`,
ops_proxy5a.rs `follower.*` / `route.*`).

* `Follower(poll=...)` is car-adv's `Follower` (its clock this process's monotonic one, as `time.monotonic`); `live`,
  `stop`, `told`, `drain` and a test's `follower._run = {...}` (car-adv test seam `Follower::set_live`) reach it.
* `HeadlessRun(capability, key=, session=, follower=, seconds=, mode=, model=, app_running=, owe=)` is car-adv's
  route: the test's factory is asked for the session (`route_open`), each call of it asked of what it made (worlds.py
  `_object`: a raise is the session's own), `still_unloaded`, `app_running` and `owe` asked back. car-adv's follower
  follows the turn on a thread of its own: its asks of the session wait for this process's next request to advserve,
  which answers them (advserve wire.rs `serve_workers`) - the test's thread answers, as it answers every ask.
* `stop_all(follower, seconds)` is car-adv's; its waits answer the follower thread's asks.
* The module's INTERRUPT_SECONDS, APP_LOOK_SECONDS and EMPTY_REFUSED as the test sets them reach car-adv on every
  request while the module is loaded (pipe.py: `with_module_values`), and car-adv's EMPTY_REFUSED is put back from each
  reply (`from_reply`) - the reference's code reads and writes its module's.

Every forwarder made here is kept for the process (`_LIVE`): a route a test let go may still be followed, and its
session's asks must find it.
"""
from __future__ import annotations

import sys
import time

from .pipe import PIPE, plain
from . import proxy5d2_headless as _proxy5d2_headless

MODULE = "codex_auto_resume_advanced.codex.headless"
# The reference's defaults, bound where its functions are defined (`poll=POLL_SECONDS`,
# `seconds=INTERRUPT_SECONDS + 5`): a test's patch of the module's constant does not move them there either.
POLL_SECONDS = 0.5
STOP_ALL_SECONDS = 15.0 + 5
_LIVE = []


def with_module_values(fields, depth):
    """A request's fields with the module's values as the test has them (the outermost request only: a nested one is
    made while car-adv may have set EMPTY_REFUSED, which its reply says)."""
    module = sys.modules.get(MODULE)
    if module is None or depth != 1:
        return fields
    return dict(fields, headless={"interrupt": float(module.INTERRUPT_SECONDS),
                                  "app_look": float(module.APP_LOOK_SECONDS),
                                  "empty_refused": bool(module.EMPTY_REFUSED)})


def from_reply(line):
    module = sys.modules.get(MODULE)
    if module is not None and isinstance(line, dict) and "empty_refused" in line:
        module.EMPTY_REFUSED = bool(line["empty_refused"])


def _run_end():
    from codex_auto_resume_advanced.vocabulary import RunEnd
    return RunEnd


class _Asked:
    def raised(self, reply):
        from .runtime import _Session
        return _Session.raised(self, reply)


class Follower(_Asked):
    """car-adv's Follower, one per instance."""

    # Integration 15: `Follower._restore(session, thread_id, model)` is car-adv's codex::headless::restore (seat proxy5d2,
    # test_advanced_stage4_routes' RestoreTests)
    _restore = staticmethod(_proxy5d2_headless.restore)

    def __init__(self, clock=time.monotonic, poll=POLL_SECONDS):
        if clock is not time.monotonic:
            raise TypeError("advproxy: a Follower clock of the test's own is not forwarded")
        object.__setattr__(self, "clock", clock)
        object.__setattr__(self, "poll", poll)
        object.__setattr__(self, "_session", PIPE.session(self))
        _LIVE.append(self)
        self._call("new", poll=float(poll))

    def _call(self, method, **fields):
        return PIPE.request(self._session, "p5a", method="follower." + method, follower=self._session, **fields)

    def answer(self, line):
        raise LookupError(line.get("ask"))

    def __setattr__(self, name, value):
        if name == "_run":
            # a test's `follower._run = {...}`: car-adv's follower holds that run (test seam Follower::set_live)
            self._call("set_run", run=None if value is None else plain(value))
            return
        object.__setattr__(self, name, value)

    def live(self):
        return self._call("live")

    def stop(self, key=None, reason=None):
        reason = _run_end().INTERRUPTED if reason is None else reason
        return bool(self._call("stop", key=plain(key), reason=str(_run_end()(reason))))

    def told(self, key, capability, end, model_restored=None) -> None:
        self._call("told", key=plain(key), capability=capability, end=str(end), model_restored=model_restored)

    def drain(self, capability) -> list:
        return list(self._call("drain", capability=capability))

    def start(self, *unused, **unused_keywords):
        raise TypeError("advproxy: Follower.start is car-adv's route's own")


def _follower_number(follower):
    return follower._session if isinstance(follower, Follower) else None


def stop_all(follower=None, seconds=STOP_ALL_SECONDS) -> None:
    PIPE.request(0, "p5a", method="follower.stop_all", follower=_follower_number(follower), seconds=float(seconds))


class HeadlessRun(_Asked):
    """car-adv's route, one per instance; its session and looks asked of this object."""

    takes_words = True
    _READ = ("refused", "on_default", "model")

    def __init__(self, capability, *, key, session, follower=None, seconds=3600, mode="turn", model=None,
                 app_running=None, owe=None):
        self.capability, self.key, self._open, self.owe = capability, key, session, owe
        self.follower = follower
        self.seconds, self.mode, self.app_running = seconds, mode, app_running
        self._still = None
        self._session = PIPE.session(self)
        _LIVE.append(self)
        PIPE.request(self._session, "p5a", method="route.new", capability=capability, key=plain(key),
                     follower=_follower_number(follower), seconds=float(seconds), mode=mode,
                     model=model, app_running=app_running is not None, owe=owe is not None)

    def __getattr__(self, name):
        if name in HeadlessRun._READ:
            found = PIPE.request(self.__dict__["_session"], "p5a", method="route.attr", name=name)
            if name == "refused" and found is not None:
                return _run_end()(found)
            return found
        raise AttributeError(name)

    def resume(self, thread_id, *, launch_guard=None, still_unloaded=None, words=None, client_id=None):
        if launch_guard is not None:
            raise TypeError("advproxy: a launch guard of the test's own is not forwarded")
        self._still = still_unloaded
        # what the test set on the route since it was made (`route.owe = owe`) is what car-adv's resume meets
        return PIPE.request(self._session, "p5a", method="route.resume", thread_id=plain(thread_id),
                            still_unloaded=still_unloaded is not None, words=plain(words),
                            client_id=plain(client_id), app_running=self.app_running is not None,
                            owe=self.owe is not None)

    def answer(self, line):
        if line.get("ask") != "world":
            raise LookupError(line.get("ask"))
        from . import worlds
        seam, args = line.get("seam"), line.get("args") or []
        if seam == "route_open":
            try:
                made = self._open(args[0])
            except Exception as error:   # noqa: BLE001 - said as the session's own raise, or re-raised
                return worlds._session_error(error)
            return worlds._keep(self, made)
        if seam == "object":
            return worlds._object(self, "headless_route", None, *args)
        if seam == "route_look":
            name = args[0]
            if name == "still_unloaded":
                return plain(self._still())
            if name == "app_running":
                return plain(self.app_running())
            if name == "owe":
                return plain(self.owe(*args[1:]))
        raise LookupError(seam)
