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
REPLACEABLE = ("claim_steer",)


def replacement(name):
    """The test's replacement of `name` on the state's forwarder class, else None (runtime.py's own is not one)."""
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
