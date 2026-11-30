"""Seat proxy5f3: steer_send on car-adv (test_advanced_steer_send) - its code's world asked of the test, the code's
`steer_waiting` a test calls itself, and `engine.steer.outcome` - through advserve's `p5f3` (ops_proxy5f3.rs).

    p5f3_steer   one look of the reference's `SteerSend._refusal`, or its one write, as the reference makes it at the
                 time of the ask: `(code._status or latest_status)(home, thread)`, `latest_started(home, thread)`,
                 `(code._holders or holders)(home, thread)`, `(code._app_holds or held_by_app)(paths, thread)` and
                 `(code._steer or ipc.steer_turn)(thread, words, message=, gate=guard)` - each looked up in
                 engine.steer when asked, so a test's `patch.object(steer_engine, ...)` is what car-adv meets. The home
                 is `code._home or inuse.home(paths)` (the reference's `_codex_home`), handed only to what the test
                 patched or set. A look the test did not patch is REFUSED here, never the reference's own: no Codex
                 history read, no Restart Manager, no backend, no IPC pipe of this PC (None, not held, no pipe).
    p5f3_guard   core's guard a test hands `code.steer_waiting(view, guard)`: `with guard() as permitted` entered and
                 left by number while car-adv's errand runs.
    patched      seat page's seam (page_seams.py), with these rules more: car-adv asks the test's patch of
                 `control.steer.latest_status` with no home where it names none (the proxy refuses the lane's default
                 one), and the reference's own `inuse.home(runtime.paths)` is handed to the patch - or its raise said;
                 surfaces' private readers are proxy5f3_rows'; and `state.<method>` is the test's replacement of that
                 state method on the class (REPLACEABLE), called on the runtime's state.

A request names the state methods a test replaced on the class (`state_replaced`, `with_replaced`), so car-adv asks
them while it runs (advserve ops_proxy5f3.rs `Replaced`). `runtime.arming.sweep(core_view)` is car-adv's over the test's
view, asked by its id.
"""
from __future__ import annotations

import importlib
import sys

from . import page_seams, worlds
from .pipe import PIPE, plain

STEER = "codex_auto_resume_advanced.engine.steer"
IPC = "codex_auto_resume_advanced.codex.ipc"


def _engine():
    return importlib.import_module(STEER)


def _own(function, module, name) -> bool:
    """Whether `function` is the reference's own `module.name` (not a test's replacement)."""
    return (getattr(function, "__module__", None) == module and getattr(function, "__name__", None) == name
            and getattr(function, "__qualname__", name) == name)


def _home(runtime, code):
    """`code._home or inuse.home(paths)`: the reference's `_codex_home`, for a patched look only."""
    found = worlds._set(code, "_home")
    if found is not None:
        return found
    return importlib.import_module("codex_auto_resume_advanced.codex.inuse").home(runtime.paths)


def _looked(runtime, code, attribute, name):
    """The look the reference makes, `code.<attribute> or engine.steer.<name>`, or None where it is its own."""
    found = worlds._set(code, attribute) or getattr(_engine(), name)
    return None if _own(found, STEER, name) else found


def _steer_look(runtime, capability, code, name, *args):
    if name == "steer":
        thread, words, client, gate = args
        act = worlds._set(code, "_steer") or _engine().ipc.steer_turn
        if _own(act, IPC, "steer_turn"):
            # the reference's own write would open this PC's Codex app pipe: refused as a pipe that is not there
            return plain(sys.modules[IPC].Stop.NO_PIPE)
        return plain(act(thread, words, message=client, gate=worlds._gate(runtime, gate)))
    (thread,) = args
    if name == "app_holds":
        look = _looked(runtime, code, "_app_holds", "held_by_app")
        return look is not None and look(runtime.paths, thread) is True
    if name == "started":
        look = _engine().latest_started
        look = None if _own(look, STEER, "latest_started") else look
    else:
        attribute, function = {"status": ("_status", "latest_status"), "holders": ("_holders", "holders")}[name]
        look = _looked(runtime, code, attribute, function)
    if look is None:
        return None                                  # refused: nothing of this PC is read
    found = look(_home(runtime, code), thread)
    if name == "holders":
        return 0 if not found else 1                 # the reference reads it only as `if not count`
    return plain(found)


def _guard(runtime, capability, code, number, method):
    held = runtime.__dict__.setdefault("_p5f3_guards", {})
    guard, entered = held[number]
    if method == "enter":
        made = guard()
        entered.append(made)
        return made.__enter__() is True
    made = entered.pop()
    made.__exit__(None, None, None)
    return None


# The state methods car-adv asks a test's class-level replacement of (car-adv engine/steer.rs).
REPLACEABLE = ("claim_steer",)


def _replacement(name):
    """The test's replacement of `name` on the state's forwarder class, else None (runtime.py's own is not one)."""
    from . import runtime as forwarders
    found = vars(forwarders.StateProxy).get(name)
    own = getattr(forwarders, "_proxy5f3_" + name, None)
    return None if found is None or found is own else found


def with_replaced(fields: dict) -> dict:
    """The request's fields, with `state_replaced` while a test replaced one of REPLACEABLE on the class."""
    if "codex_auto_resume_advanced.state" not in sys.modules:
        return fields
    named = [name for name in REPLACEABLE if _replacement(name) is not None]
    return dict(fields, state_replaced=named) if named else fields


def sweep(arming, core_view):
    """`Arming.sweep(core_view)`, car-adv's over the test's view."""
    runtime = arming._runtime
    PIPE.request(runtime._session, "p5f3", method="arming.sweep", args=[runtime._view_id(core_view)])
    return None


def _patched_seam(runtime, capability, code, dotted, args):
    """Seat page's `patched` seam; the steer's latest_status asked with no home gets the reference's home, and
    surfaces' private readers are proxy5f3_rows'."""
    arguments = list(args or [])
    from . import proxy5f3_rows
    found = proxy5f3_rows.answer(runtime, dotted, arguments)
    if found is not None:
        return found
    if dotted.startswith("state.") and dotted[len("state."):] in REPLACEABLE:
        replaced = _replacement(dotted[len("state."):])
        if replaced is None:
            return {"patched": False}
        try:
            return {"patched": True, "value": plain(replaced(getattr(runtime, "state", runtime), *arguments))}
        except Exception as error:                   # noqa: BLE001 - the reference's errand meets the raise
            return {"patched": True, "raised": type(error).__name__}
    if (dotted == "control.steer.latest_status" and arguments and arguments[0] is None
            and page_seams._patched(dotted) is not None):
        try:
            arguments[0] = importlib.import_module("codex_auto_resume_advanced.codex.inuse").home(runtime.paths)
        except Exception as error:                   # noqa: BLE001 - the reference raises before the patch is called
            return {"patched": True, "raised": type(error).__name__}
    return page_seams._seam(runtime, capability, code, dotted, arguments)


def outcome(word):
    """`engine.steer.outcome(word)`: car-adv's (state, reason) for the pipe's word, the reference's enums."""
    from codex_auto_resume_advanced.vocabulary import SteerReason, SteerState
    state, reason = PIPE.request(0, "p5f3", method="steer.outcome", args=[plain(word)])
    return SteerState(state), None if reason is None else SteerReason(reason)


def method(code, name):
    """`code.steer_waiting(view, guard)` of steer_send's code, car-adv's; None for any other name."""
    if code.capability != "steer_send" or name != "steer_waiting":
        return None
    runtime = code._runtime

    def steer_waiting(view, guard):
        held = runtime.__dict__.setdefault("_p5f3_guards", {})
        number = len(held) + 1
        held[number] = (guard, [])
        try:
            PIPE.request(runtime._session, "p5f3", method="code.steer_waiting",
                         args=[code.capability, runtime._view_id(view), number])
        finally:
            held.pop(number, None)
        return None
    steer_waiting.__name__ = name
    return steer_waiting


SEAMS = {"p5f3_steer": _steer_look, "p5f3_guard": _guard}
worlds.SEAMS["patched"] = _patched_seam
