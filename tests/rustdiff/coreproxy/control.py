"""The methods of
the control layer's mixins - what a person asks for (`control.actions.ActionsMixin`), the lists
(`control.records.RecordsMixin`), the seen failure (`control.seen.SeenMixin`), the power action's file and its writers
(`control.poweraction.PowerActionMixin`), the continuation's preview (`control.preview.PreviewMixin`) and the log search
(`control.tools.ToolsMixin`) - under CODEX_AR_CORE=rust are car-control's own (car-harness coreproxy_control.rs), as the
settings methods are forwarded too (settings.py `_control_install`).

As each mixin's module loads, `patch` hands the reference's mixin to `_install`, which returns its subclass whose
forwarded methods

* bind their arguments to the reference's signature (the reference's TypeError for a call it would refuse),
* send the object's `Paths` as it holds them now, the test's world (settings.py `_world`: the clock, the version, the
  administrator's keys, the languages, the install lock - each read from the reference's own functions, so a test that
  stands in for one stands in for it here) and the method's arguments in the reference's order,
* raise what car-control refuses as the reference's ControlError (with its code), any other raise as its class, and
* hand car-control what the reference reads of the object itself, read the reference's way: `watcher_running()` for
  the lists (WATCHED), the WakeEvent's answer where the reference signals it (WAKES), and a labels' source as the
  session of the LocalSource the codex area opened (coreproxy_codex.rs `with_source`),
* refuse (`Refused`) what JSON cannot carry exactly or car-control cannot be handed: a plug of the edition's own where
  the reference asks it (PLUG_ASKED), a `source` of the test's own, a `history` limit other than the reference's
  default, a `now` that is not a number.

Nothing falls back to the reference. What stays the reference's (table.py `waits`): the private helpers a test reaches
into, `rescan_pending` (it takes the test's own judge, a callable), `set_project_rule` (it reads a project through the
test's source), `power_options` and `arm_power_action` (they ask the power port a test replaces on its instance),
`state_access`, `host_app` and `show_demo` (Windows reads and a process), and the watcher's start, stop and status
(`control.watcher`, `control.codexstart`: processes, the mutex and the Run key, which a test patches in Python).
"""
from __future__ import annotations

import importlib
import inspect
import os
import sys

from . import PIPE, Refused
from .settings import _held, _world, exact, raised

CALL = "coreproxy.control.call"
_CONFIG = "codex_auto_resume.config"
_ERRORS = "codex_auto_resume.control.errors"


def _number_or_none(value, name):
    """A `now` the reference reads with `float(now)`: a real number crosses as itself, None as None; anything else (a
    numeric text, a bool) the proxy does not read for it - refused, never converted."""
    if value is None or (type(value) in (int, float)):
        return value
    raise Refused("the core proxy carries %s as a number or None only, not a %s" % (name, type(value).__name__))


def _source(arguments):
    """The labels' source as car-control can be handed it: None, or a `LocalSource` the codex area opened in this
    process (codex.py: its `_coreproxy_session`, car-codex's own source in car-harness). A source of the test's own (a
    stand-in, one whose `identity` raises) is refused: car-control would read Codex's labels, never the test's."""
    source = arguments.get("source")
    if source is None:
        return None
    session = getattr(source, "_coreproxy_session", None)
    if type(session) is not int:
        raise Refused("the core proxy cannot hand car-control a source of the test's own (%s); only a LocalSource the "
                      "codex area opened" % type(source).__name__)
    return session


def _history(arguments):
    if arguments.get("limit") != 200 or type(arguments.get("limit")) is not int or arguments.get("include_hidden"):
        raise Refused("car-control's history reads the reference's defaults only (limit=200, include_hidden=False)")
    return [_source(arguments)]


def _list_pending(arguments):
    return [bool(arguments["include_terminal"]), _source(arguments)]


def _acknowledge(arguments):
    return [_number_or_none(arguments["now"], "now"), bool(arguments["baseline"])]


def _now_at(index, name="now"):
    def prepare(arguments):
        values = list(arguments.values())
        values[index] = _number_or_none(values[index], name)
        return values
    return prepare


def _preview(arguments):
    """[category, changes, thread_id, once_words]; `now`, where given, becomes the world's clock (preview.py reads
    `float(now)` where it would read `time.time()`)."""
    now = _number_or_none(arguments["now"], "now")
    world = {"now": float(now)} if now is not None else {}
    return [arguments["category"], arguments["changes"], arguments["thread_id"], arguments["once_words"]], world


# module -> (the mixin's name, {method: how its bound arguments (after self) become the Rust side's, or None: as bound})
MIXINS = {
    "codex_auto_resume.control.actions": ("ActionsMixin", {
        "set_enabled": None, "set_thread_enabled": None, "cancel_interruption": None, "cancel_thread": None,
        "reset_recovery_budget": None, "request_retry_now": None, "set_interruption_recovery": None,
        "postpone": None, "unpostpone": None, "release_hold": None, "once_words": None, "set_once_words": None,
        "set_thread_tier": None, "cancel_all_pending": None, "clear_history": None}),
    "codex_auto_resume.control.records": ("RecordsMixin", {
        "list_pending": _list_pending, "history": _history, "timeline": None, "statistics": None}),
    "codex_auto_resume.control.seen": ("SeenMixin", {
        "failure_seen_at": None, "failure_unseen": None, "unconfirmed_unseen": None,
        "acknowledge_failure": _acknowledge}),
    "codex_auto_resume.control.poweraction": ("PowerActionMixin", {
        "read_power_action": _now_at(0), "power_view": None, "disarm_power_action": None,
        "stop_power_countdown": None, "power_batch_end": _now_at(2), "power_batch_finish": _now_at(1),
        "power_refused": _now_at(0), "power_show": _now_at(2)}),
    "codex_auto_resume.control.preview": ("PreviewMixin", {"preview_continuation": _preview}),
    "codex_auto_resume.control.tools": ("ToolsMixin", {"search_logs": None}),
}
# What the reference returns as a tuple, which JSON carries as a list.
TUPLES = {"read_power_action"}

# Every forwarded method, as reach counts it and CAR_COREPROXY_FAULT names it.
FORWARDED = tuple("control." + name for _, methods in MIXINS.values() for name in methods)
FAULTS = FORWARDED          # CAR_COREPROXY_FAULT=control.<method> (coreproxy_control.rs `faulted`)


def request(name, *arguments):
    """One method on the Rust side: the value, or what car-control raised as the reference's class (ControlError from
    control.errors, with its code; any other by its name, as settings.py `raised` finds it)."""
    answer = PIPE.request(CALL, name=name, args=[exact(each, name) for each in arguments], method=name)
    error = raised(answer, importlib.import_module(_ERRORS))
    if error is not None:
        raise error
    return answer


# The methods whose reference asks the edition's plug (actions.py `self.plug.conversation_off(thread)`): only there is a
# plug of the test's own refused. Every other method here never reads `self.plug` in the reference, so car-control's
# standard (null) plug answers it as the reference does whatever plug the object holds.
PLUG_ASKED = {"set_thread_enabled", "cancel_thread", "set_interruption_recovery"}

# The methods whose reference asks `self._watcher(store)` (records.py `_described`): whether the watcher runs is the
# object's own `watcher_running()` (control/watcher.py, the reference's; a test patches it), handed to car-control's
# world as the reference reads it, rather than the world's default.
WATCHED = {"list_pending", "history"}


# The methods whose reference asks a running watcher to look now (actions.py `WakeEvent(state_dir).signal()`, anything it
# raises "not woken"): the answer is the reference's own event's, asked here - where a test stands in for it, its stand-in
# - and handed to car-control's world (acting.rs `signals`), which reads it where the reference would signal.
WAKES = {"request_retry_now", "unpostpone", "release_hold"}


def _woke(control):
    actions = sys.modules.get("codex_auto_resume.control.actions") or importlib.import_module(
        "codex_auto_resume.control.actions")
    try:
        woke = actions.WakeEvent(str(control.paths.state_dir)).signal()
    except Exception:
        return False
    if type(woke) is not bool:
        raise Refused("WakeEvent.signal() answered %r, which car-control's world cannot carry exactly" % (woke,))
    return woke


def _running(control):
    running = control.watcher_running()
    if running is not None and type(running) is not bool:
        raise Refused("watcher_running() answered %r, which car-control's world cannot carry exactly" % (running,))
    return running


def _install(reference):
    """The class that replaces the reference's mixin: its subclass, the methods MIXINS names car-control's own."""
    config = importlib.import_module(_CONFIG)
    _, methods = MIXINS[reference.__module__]

    def method(name, prepare):
        original = getattr(reference, name)
        signature = inspect.signature(original)

        def forwarded(self, *args, **kwargs):
            bound = signature.bind(self, *args, **kwargs)
            bound.apply_defaults()
            arguments = dict(list(bound.arguments.items())[1:])
            changed = prepare(arguments) if prepare is not None else list(arguments.values())
            rest, over = changed if isinstance(changed, tuple) else (changed, {})
            if name in PLUG_ASKED and not getattr(self.plug, "null", False):
                raise Refused("the core proxy carries the standard edition's plug only (a plug of its own answers in "
                              "Python, which car-control cannot ask)")
            world = dict(_world(self), **over)
            if name in WATCHED:
                world["watcher_running"] = _running(self)
            if name in WAKES:
                world["signals"] = {"wake": _woke(self)}
            answer = request("control." + name, _held(self.paths, config.Paths), os.getcwd(), world,
                             str(config.PROJECT_ROOT), *rest)
            return tuple(answer) if name in TUPLES and isinstance(answer, list) else answer

        forwarded.__name__ = forwarded.__qualname__ = name
        forwarded.__doc__ = original.__doc__
        forwarded.__wrapped__ = original
        forwarded.__coreproxy__ = "control." + name
        return forwarded

    namespace = {"__module__": reference.__module__, "__qualname__": reference.__qualname__,
                 "__doc__": reference.__doc__, "__coreproxy__": "control." + reference.__name__}
    for name, prepare in methods.items():
        namespace[name] = method(name, prepare)
    return type(reference.__name__, (reference,), namespace)


class Mixin:
    """What table.py names for each mixin: `patch` hands `_install` the reference's own."""
    __coreproxy_install__ = staticmethod(_install)
