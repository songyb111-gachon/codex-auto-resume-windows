"""The forwarders of seat proxy5b2 (proxy completion part 5, the REST, continued): engine/remote.py's Resident and rules,
car-adv's through advserve's `p5b3` call (examples/advserve/ops_proxy5b3.rs), each with the reference's signature.

**The Resident scoped-object seam.** `Resident(paths, capability, running=, launch=)` a test makes itself is car-adv's
`engine::remote::Resident`: `bind(scoped)` hands it the test's object, each read car-adv makes of its scope (`now`,
`journal_times`, `count`) asked back of that object by name; `tick` and `resident` answer DEFER or an errand, whose `run`
is car-adv's. Whether a resident answers its mutex and how one is started are asked here at each look - what the test
handed (`running=`, `launch=`) or set since (`code._running = ...`), else its patch of the module's `_running` / `_start`
made before the code was, else car-adv's own (its mutex probe of the test's home; `launch::start`, which under the proxy
asks the test's patch of courier.launch.start and else starts nothing - no courier process is ever spawned).

The runtime's own local_api and telegram_remote codes ask the same of the test's `code._running` / `code._launch`
(seams `p5b3_running`, `p5b3_launch`, registered in worlds.SEAMS below).

    engine.remote     setup_time, starts, stopped, Resident        (car_adv::engine::remote)
    courier.resident  serve                                       (seat proxy5b3: car_adv::courier::resident::serve)
"""
from __future__ import annotations

import os
import sys

from .pipe import PIPE, plain

_PACKAGE = "codex_auto_resume_advanced."


def _module(name):
    return sys.modules[_PACKAGE + name]


def _patched(module, name):
    from . import worlds
    found = sys.modules.get(_PACKAGE + module)
    return worlds._patched(found, name) if found is not None else None


def _seam(found, paths):
    """A hand the test set or handed, called as the reference calls it: `{"value": its answer}`; none, car-adv's own."""
    if found is None:
        return {"default": True}
    return {"value": bool(found(paths))}


def _world(owner, line):
    """A world car-adv's own `launch::start` asks while a forwarder's errand runs (proxy4b4's `p4b4_launch`): the test's
    patch of courier.launch.start called with the code's paths, else nothing started."""
    from . import worlds
    return worlds.SEAMS[line["seam"]](owner, line.get("capability"), None, *(line.get("args") or []))


class _Times:
    """The test's `journal_times`, asked back while car-adv's `starts` / `stopped` read it."""

    def __init__(self, journal_times):
        self.journal_times = journal_times

    def answer(self, line):
        if line.get("ask") == "p5b3" and line.get("name") == "journal_times":
            return plain(list(self.journal_times(*line["args"])))
        raise LookupError(line.get("ask"))

    def raised(self, reply):
        return _raised(reply)


def _raised(reply):
    name, message = reply.get("raised"), reply.get("message") or ""
    made = __builtins__.get(name) if isinstance(__builtins__, dict) else getattr(__builtins__, name, None)
    if isinstance(made, type) and issubclass(made, BaseException):
        return made(message) if message else made()
    return RuntimeError("%s: %s" % (name, message))


def _home(paths):
    try:
        return os.fspath(paths.home)
    except (AttributeError, TypeError):
        return None


# ------------------------------------------------------------------ engine.remote's rules

def setup_time(paths):
    home = _home(paths)
    if home is None:
        return None
    return PIPE.request(PIPE.session(_Times(None)), "p5b3", method="remote.setup_time", args=[home])


def _rule(method, journal_times, now, since):
    asker = _Times(journal_times)
    number = PIPE.session(asker)
    return PIPE.request(number, "p5b3", method=method, args=[now, since])


def starts(journal_times, now, since=None) -> list:
    return _rule("remote.starts", journal_times, now, since)


def stopped(journal_times, now, since=None) -> bool:
    return _rule("remote.stopped", journal_times, now, since)


# ------------------------------------------------------------------ engine.remote.Resident

class _Errand:
    """car-adv's errand of a forwarder's tick: `run(guard)` runs it (the resident's errand enters no guard)."""

    def __init__(self, code, number):
        self._code, self._number = code, number

    def run(self, guard):
        PIPE.request(self._code._session, "p5b3", method="errand.run", errand=self._number)
        return None


class Resident:
    """car-adv's `Resident` for this instance; its scope the test's object, its two hands asked here."""

    def __init__(self, paths, capability, *, running=None, launch=None):
        self.paths = paths
        self.capability = capability
        self._scoped = None
        self._running = running or _patched("engine.remote", "_running")
        self._launch = launch or _patched("engine.remote", "_start")
        self._told = False
        self._session = PIPE.session(self)
        PIPE.request(self._session, "p5b3", method="resident.new", capability=capability, home=_home(paths))

    def answer(self, line):
        ask = line.get("ask")
        if ask == "standin":
            return plain(getattr(self._scoped, line["method"])(*line.get("args") or []))
        if ask == "world":
            return _world(self, line)
        if ask == "p5b3" and line.get("name") == "running":
            return _seam(self.__dict__.get("_running"), self.paths)
        if ask == "p5b3" and line.get("name") == "launch":
            return _seam(self.__dict__.get("_launch"), self.paths)
        raise LookupError(ask)

    def raised(self, reply):
        return _raised(reply)

    def bind(self, scoped):
        self._scoped = scoped
        PIPE.request(self._session, "p5b3", method="resident.bind", capability=self.capability)

    def _said(self, found):
        from codex_auto_resume.domain.plug import DEFER
        if "defer" in found:
            return DEFER
        if "errand" in found:
            return _Errand(self, found["errand"])
        return found.get("value")

    def tick(self, view):
        return self._said(PIPE.request(self._session, "p5b3", method="resident.tick"))

    def resident(self, view):
        return self._said(PIPE.request(self._session, "p5b3", method="resident.resident"))


# ------------------------------------------------------------------ the runtime's codes' hands (worlds.SEAMS)

def _code_hand(code, attribute, module_name):
    found = code.__dict__.get(attribute) if code is not None else None
    return found if found is not None else _patched("engine.remote", module_name)


def _running_seam(runtime, capability, code):
    """local_api's / telegram_remote's `_running(paths)`: the code's `_running` the test set, else its patch of
    engine.remote._running, else car-adv's own mutex probe of the test's home."""
    return _seam(_code_hand(code, "_running", "_running"), runtime.paths)


def _launch_seam(runtime, capability, code):
    """`_launch(paths)`: the code's `_launch` the test set, else its patch of engine.remote._start, else car-adv's
    `launch::start(paths, "--serve")` (proxy4b4's world: the test's patch of courier.launch.start, else nothing)."""
    return _seam(_code_hand(code, "_launch", "_start"), runtime.paths)


def _push_hand(code, attribute, module_name):
    found = code.__dict__.get(attribute) if code is not None else None
    return found if found is not None else _patched("engine.push", module_name)


def _paused_seam(runtime, capability, code):
    """push_notices' `_paused(paths)`: the code's `_paused` the test set, else its patch of engine.push._paused, else
    car-adv's read of the test's home; its answer as it came (`is not False` reads it)."""
    found = _push_hand(code, "_paused", "_paused")
    if found is None:
        return {"default": True}
    said = found(runtime.paths)
    return {"value": said if isinstance(said, bool) else None}


def _push_launch_seam(runtime, capability, code, now):
    """push_notices' `_launch(paths, now)`: the code's `_launch` the test set, else its patch of engine.push._start, else
    car-adv's `launch::start_due` (proxy4b4's world: the test's patch of courier.launch.start_due, else nothing)."""
    found = _push_hand(code, "_launch", "_start")
    if found is None:
        return {"default": True}
    return {"value": bool(found(runtime.paths, now))}


# ------------------------------------------------------------------ engine.push's rules

def _push(method, *arguments):
    return PIPE.request(PIPE.session(_Times(None)), "p5b3", method=method, args=[plain(each) for each in arguments])


def _event(found):
    from codex_auto_resume_advanced.vocabulary import CourierEvent
    return None if found is None else CourierEvent(found)


def push_event_of(facts):
    return _event(_push("push.event_of", facts if isinstance(facts, dict) else None))


def push_picked(bits, event) -> bool:
    from codex_auto_resume_advanced.vocabulary import CourierEvent
    event = CourierEvent(event)
    return _push("push.picked", bits if type(bits) is int else None, str(event))


def push_bit(event) -> int:
    from codex_auto_resume_advanced.vocabulary import CourierEvent
    return _push("push.bit", str(CourierEvent(event)))


def _code_point(point):
    """`code.tick(view)` / `code.resident(view)` of the runtime's resident code, car-adv's (advserve `code_call`): DEFER
    or the errand, as the runtime's own tick answers it."""
    def method(code, view):
        runtime = code._runtime
        number = runtime._view_id(view)
        return runtime._said(runtime._call("code_call", code.capability, point, [], view=number), number)
    return method


# ------------------------------------------------------------------ courier.resident.serve (seat proxy5b3)

class ServeAsker:
    """The test's side of a resident's life (`serve`, `courier.main --serve`): its server factory, the servers it made
    (each `close` and `addresses` asked), its `sleep`."""

    def __init__(self, runtime=None, server=None, sleep=None):
        self.runtime, self.factory, self.sleep, self.made, self.kept = runtime, server, sleep, {}, None

    def answer(self, line):
        name = line["name"]
        if name == "sleep":
            import time
            try:
                (self.sleep or time.sleep)(line["seconds"])
            except BaseException as error:     # noqa: BLE001 - raised out of serve again, the very object
                self.kept = error
                raise
            return None
        try:
            if name == "server":
                made = self.factory(self.runtime, line["port"], line["lan"])
                number = len(self.made) + 1
                self.made[number] = made
                return {"value": number}
            found = self.made[line["object"]]
            if name == "close":
                found.close()
                return {"value": None}
            if name == "addresses":
                return {"value": plain(list(getattr(found, "addresses", None) or ()))}
        except Exception as error:     # noqa: BLE001 - the test's raise, said to car-adv by class
            return {"raised": type(error).__name__}
        raise KeyError(name)

    def raised(self, reply):
        return RuntimeError(reply.get("raised"))


def resident_serve(runtime, *, server=None, poller=None, sleep=None, rounds=None) -> int:
    """car-adv's `serve` over the test's runtime: its server factory asked (none: car-adv's own on loopback, as Roles'),
    its sleep asked, `rounds` as handed. A test's poller is not run (proxy4b3_resident.Roles)."""
    if poller is not None:
        raise NotImplementedError("advproxy: a test's poller runs on car-adv's own thread (proxy4b3_resident)")
    asker = ServeAsker(runtime, server, sleep)
    number = PIPE.session(asker)
    try:
        return int(PIPE.request(runtime._session, "p4b3", method="resident.serve", asker=number,
                                server=server is not None,
                                rounds=rounds if type(rounds) is int else None))
    except Exception:
        if asker.kept is not None:
            raise asker.kept from None      # the test's sleep raised: out of serve, its roles closed
        raise


def _register():
    from . import worlds
    for capability in ("local_api", "telegram_remote"):
        worlds.RustCode.POINTS.setdefault(capability, {}).update(tick=_code_point("tick"),
                                                                 resident=_code_point("resident"))
    worlds.SEAMS.setdefault("p5b3_running", _running_seam)
    worlds.SEAMS.setdefault("p5b3_launch", _launch_seam)
    worlds.SEAMS.setdefault("p5b3_paused", _paused_seam)
    worlds.SEAMS.setdefault("p5b3_push_launch", _push_launch_seam)


_register()
