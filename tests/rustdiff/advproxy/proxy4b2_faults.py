"""State methods a test patched to raise on the class (seat proxy4b2): `patch.object(AdvancedState, "journal",
side_effect=StateError(...))` patches the forwarder class (runtime.AdvancedState), which no instance's `__setattr__`
sees, so each request names them (`state_faults`) and advserve's runtime `faults` raise them for its duration
(examples/advserve/ops_proxy4b2.rs ClassFaults; car-adv `runtime::faults::install_class`). pipe.py calls
`with_class_faults` once per request.
"""
from __future__ import annotations

import sys


def _raises(value) -> bool:
    effect = getattr(value, "side_effect", None)
    return isinstance(effect, BaseException) or (isinstance(effect, type) and issubclass(effect, BaseException))


def class_faults() -> list:
    from .runtime import FAULT_NAMES, AdvancedState
    from .runtime import StateProxy
    classes = [AdvancedState, StateProxy]       # seat proxy5g: the runtime's own state's class too
    reference = AdvancedState.__dict__.get("__advproxy_reference__")
    if reference is not None:
        classes.append(reference)
    named = set()
    for each in classes:
        for name, value in vars(each).items():
            if not name.startswith("_") and _raises(value):
                named.add(FAULT_NAMES.get(name, name))
    # a module function of watchlog's patched to raise (`patch.object(watchlog, "exported", side_effect=...)`)
    watchlog = sys.modules.get("codex_auto_resume_advanced.watchlog")
    if watchlog is not None and _raises(vars(watchlog).get("exported")):
        named.add("watchlog.exported")
    return sorted(named)


def with_class_faults(fields: dict) -> dict:
    if "codex_auto_resume_advanced.state" not in sys.modules:
        return fields
    named = class_faults()
    return dict(fields, state_faults=named) if named else fields
