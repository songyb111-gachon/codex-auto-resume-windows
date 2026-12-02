"""Seat proxy5a3: a state read a test replaced on the runtime's state itself (`runtime.state.continuations_in_flight =
lambda: [...]`, test_advanced_records_order) - what car-adv's `Runtime::records` reads is the test's function, asked
at each read (advserve runtime call `replace`, `{"ask": "replaced"}`; car-adv test seam `Faults::replace`), until the
test takes it away. A Mock that raises stays a fault (runtime.py `StateProxy.__setattr__`)."""
from __future__ import annotations

from .pipe import plain

# The reads car-adv's Runtime::records makes of its state (advserve ops_proxy5a3.rs REPLACEABLE).
REPLACEABLE = ("messages_in_flight", "continuations_in_flight", "prompts_in_flight", "chats_in_flight")


def told(state, name, value) -> None:
    """`state.<name> = value` (or its removal, `value` None): car-adv's runtime told whether to ask the test."""
    if name not in REPLACEABLE:
        return
    effect = getattr(value, "side_effect", None)
    raises = isinstance(effect, BaseException) or (isinstance(effect, type) and issubclass(effect, BaseException))
    state._owner._call("replace", name, callable(value) and not raises)


def replaced(runtime, line):
    """`{"ask": "replaced", "method"}`: the test's function's rows, now."""
    found = runtime.state.__dict__.get(line["method"])
    return plain(list(found()))
