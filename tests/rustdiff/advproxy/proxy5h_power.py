"""Seat proxy5h: power_after_tasks' asked world (advserve ops_proxy5h.rs `power_code`, refused.rs ASKED), registered in
worlds.SEAMS by one line there. What the reference's `PowerAfterTasks(paths)` (the runtime's code, `make(paths)`) reads is
what car-adv's code meets:

* `p5h_power_records` - `self._records()`: the code's `_records` the test set, else the module's `core_records(paths)` -
  the name looked up at each call, as the reference's `lambda: core_records(paths)` does, so a test's
  `patch.object(powertasks, "core_records", ...)` is what is met; the unpatched one reads core's store in the test's
  scratch paths.
* `p5h_power_turns` - `self.turns()`: the code's `_turns` the test set, else `PowerAfterTasks.turns(code)` as the test
  patched it, else (the reference's own method) `Turns(inuse.home(paths))` of the run's own Codex home only (worlds.py
  `_not_this_pcs` and `_inside_run`: this PC's Codex home is never read). The history is kept by number with whether it
  has a `latest` (`getattr(turns, "latest", None)`).
* `p5h_power_turn` - the kept history's `status(thread, turn)` or `latest(thread)`'s `turn_id`; what it raises is raised.
"""
from __future__ import annotations

import importlib
import types

from .pipe import plain

MODULES = {"power_after_tasks": "engine.powertasks"}


def _module():
    return importlib.import_module("codex_auto_resume_advanced.engine.powertasks")


def _worlds():
    from . import worlds
    return worlds


def _records(runtime, capability, code):
    own = _worlds()._set(code, "_records")
    found = own() if own is not None else _module().core_records(runtime.paths)
    return plain(list(found))


def _reference_turns(method) -> bool:
    function = getattr(method, "__func__", method)
    return (isinstance(function, types.FunctionType) and function.__qualname__ == "PowerAfterTasks.turns"
            and function.__module__ == _module().__name__)


def _turns(runtime, capability, code):
    worlds = _worlds()
    found = worlds._set(code, "_turns")
    if found is None:
        method = _module().PowerAfterTasks.turns
        if _reference_turns(method):
            from codex_auto_resume_advanced.codex import inuse
            from codex_auto_resume_advanced.codex.turns import Turns
            home = worlds._inside_run(worlds._not_this_pcs(inuse.home(runtime.paths)), "Codex home")
            found = Turns(home)
        else:
            found = method(worlds._Shadow(runtime, code))
    kept = worlds._keep(runtime, found)
    return {"object": kept["object"], "latest": callable(getattr(found, "latest", None))}


def _turn(runtime, capability, code, number, method, thread, turn):
    found = runtime.__dict__.get("_world_objects", {})[number]
    if method == "status":
        return plain(found.status(thread, turn))
    newest = found.latest(thread)
    return plain(getattr(newest, "turn_id", None))


SEAMS = {"p5h_power_records": _records, "p5h_power_turns": _turns, "p5h_power_turn": _turn}
