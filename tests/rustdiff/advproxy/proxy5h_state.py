"""Seat proxy5h: a state method a test replaced on the runtime's state, met by car-adv's codes as the reference's.

`patch.object(runtime.state, "stamped", failing)` replaces the method on that one AdvancedState, and the reference's
`Scoped` closures look it up there at each call (`state.stamped(capability, key)`), so a code's own reads and writes meet
the replacement - which may call the method it replaced (`real(capability, key)`), and that is the state's own. Here the
state is runtime.py's StateProxy: a replacement that is not a mock made to raise (those are `faults`, as before) is told
to advserve (`p5h_replaced`, ops_proxy5h.rs `told`), and car-adv's Scoped of that state asks it back
(`{"ask": "p5h_state", "method", "args"}`, car-adv test seam `state::asked`): `answer` calls the replacement with the
reference's arguments (the capability first). A replacement's own call of the method it replaced goes to the state
proxy's method, which reaches car-adv's state directly - never a Scoped, so never asked again.

Only the methods car-adv's Scoped asks are told: `stamped`, `stamp`, `unstamp`, `counted`, `counted_since`.
"""
from __future__ import annotations

from .pipe import plain

ASKED = frozenset({"stamped", "stamp", "unstamp", "counted", "counted_since"})


def _raises(value) -> bool:
    effect = getattr(value, "side_effect", None)
    return isinstance(effect, BaseException) or (isinstance(effect, type) and issubclass(effect, BaseException))


def told(state, name, value, owner) -> None:
    """StateProxy's `name` set to `value` (None: the patch ended) on the state of `owner`, a runtime of car-adv's."""
    if name not in ASKED:
        return
    replaced = value is not None and callable(value) and not _raises(value)
    owner._call("p5h_replaced", name, replaced)


def answer(runtime, line):
    method = line["method"]
    args = list(line.get("args") or [])
    replacement = runtime.state.__dict__.get(method)
    found = replacement(*args) if replacement is not None else getattr(runtime.state, method)(*args)
    return plain(found)


# ------------------------------------------------------------------ a code's own methods a test replaced on its class
# `patch.object(anchor.WindowAnchor, "_stamp", noted)`: every request names the replaced ones (`p5h_methods`), and
# car-adv's code asks the replacement back (`{"ask": "p5h_method", "capability", "method", "args", "on"}`, car-adv test
# seam `capabilities::replaced`). The replacement is handed a stand-in of the code whose `_scoped` writes as the
# reference's Scoped does (`on() is True and state.stamp(capability, key, value)`, `on` as car-adv's Scoped has it; no
# `_scoped` where car-adv's code has none) - so the method it replaced (`real(inner, key, value)`) is the reference's.
METHODS = {"window_anchor": ("codex_auto_resume_advanced.engine.anchor", "WindowAnchor", ("_stamp", "_unstamp"))}


def _replaced_methods():
    import sys
    import types
    found = []
    for capability, (module_name, class_name, names) in METHODS.items():
        module = sys.modules.get(module_name)
        made = getattr(module, class_name, None) if module is not None else None
        if made is None:
            continue
        for name in names:
            value = vars(made).get(name)
            own = (isinstance(value, types.FunctionType) and value.__module__ == module_name
                   and value.__qualname__ == "%s.%s" % (class_name, name))
            if value is not None and not own:
                found.append([capability, name])
    return found


def with_methods(fields):
    """`fields` with the code methods a test replaced now (pipe.py, every request)."""
    found = _replaced_methods()
    return dict(fields, p5h_methods=found) if found else fields


class _OnScoped:
    """The reference's Scoped's two writes a code's `_stamp`/`_unstamp` make, over the runtime's state."""

    def __init__(self, state, capability, on):
        self._state, self._capability, self._on = state, capability, on

    def stamp(self, key, value):
        return self._on is True and self._state.stamp(self._capability, key, value)

    def unstamp(self, key):
        return self._on is True and self._state.unstamp(self._capability, key)


class _Inner:
    def __init__(self, scoped):
        self._scoped = scoped


def method_answer(runtime, line):
    import importlib
    capability = line["capability"]
    module_name, class_name, _names = METHODS[capability]
    made = getattr(importlib.import_module(module_name), class_name)
    on = line.get("on")
    inner = _Inner(None if on is None else _OnScoped(runtime.state, capability, on))
    return plain(getattr(made, line["method"])(inner, *(line.get("args") or [])))
