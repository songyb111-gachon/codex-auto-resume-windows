"""Seat proxy5f3: the state methods a test replaces on the class with a function of its own (`patch.object(type(
runtime.state), "claim_steer", lambda state, steer_id: False)`), named in each request (pipe.py `with_replaced`) so
car-adv asks the test's function where it calls that method while the request runs (advserve ops_proxy5f3.rs
`Replaced`; answered by proxy5f3_steer.py's `patched` seam). Nothing of the proxy is imported at load: pipe.py loads
this module with every request.
"""
from __future__ import annotations

import sys

# The state methods car-adv asks a test's class-level replacement of (car-adv engine/steer.rs), each a class attribute
# `_proxy5f3_<name>` of runtime.StateProxy (runtime.py).
# Integration 15 part 2: `record_moved` too (proxy5f3's note: test_advanced_reset_message's last test replaces it with a
# plain function that raises StateError, which car-adv's runtime/moved.rs asks in its own write's place).
REPLACEABLE = ("claim_steer", "record_moved")
# The same methods replaced on the runtime's state itself (`patch.object(runtime.state, "record_moved", function)`),
# told by runtime.py's StateProxy as it is set and taken away; a Mock that raises stays a fault (its `faults`).
INSTANCE = {}


def told(name, value) -> None:
    """`state.<name> = value` on a runtime's state (or its removal, `value` None)."""
    if name not in REPLACEABLE:
        return
    effect = getattr(value, "side_effect", None)
    raises = isinstance(effect, BaseException) or (isinstance(effect, type) and issubclass(effect, BaseException))
    if value is None or raises or not callable(value):
        INSTANCE.pop(name, None)
    else:
        INSTANCE[name] = value


def replacement(name):
    """The test's replacement of `name` - on the runtime's state itself, else on the state's forwarder class - as a
    function of (state, *arguments), else None (runtime.py's own is not one)."""
    if name in INSTANCE:
        function = INSTANCE[name]
        return lambda state, *arguments: function(*arguments)
    forwarders = sys.modules.get(__spec__.parent + ".runtime")
    if forwarders is None:
        return None
    found = vars(forwarders.StateProxy).get(name)
    own = getattr(forwarders, "_proxy5f3_" + name, None)
    return None if found is None or found is own else found


def with_replaced(fields: dict) -> dict:
    """The request's fields, with `state_replaced` while a test replaced one of REPLACEABLE on the class."""
    if "codex_auto_resume_advanced.state" not in sys.modules:
        return fields
    named = [name for name in REPLACEABLE if replacement(name) is not None]
    return dict(fields, state_replaced=named) if named else fields
