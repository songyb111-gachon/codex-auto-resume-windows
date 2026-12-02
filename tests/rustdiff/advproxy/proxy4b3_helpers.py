"""A private helper of the reference's `measure` a test replaced, asked back (seat proxy4b3, advserve ops_proxy4b3.rs).

`patch.object(measure, "_look", lambda ctx, thread: (True, 1))` replaces what the reference's probes call by name; under
the proxy the probe is car-adv's, so each `measure.run` names the helpers a test has replaced (`replaced`) and car-adv's
`measure::World::patched` asks only those (`answer`), with the reference's arguments (`ctx` as None, which no test's
replacement reads). A helper no test replaced is car-adv's own.
"""
from __future__ import annotations

import inspect
import sys

from .pipe import plain

MODULE = "codex_auto_resume_advanced.measure"
# The private helpers car-adv's measure asks (measure_held.rs, measure_history.rs): every one a test patches by name.
HELPERS = ("_lock_users", "_look", "_recorded_in", "_client_recorded", "_fresh_client_ids", "_latest_kinds",
           "_turn_in_history", "_turns_after", "_holder")


def _own(module, name) -> bool:
    found = getattr(module, name, None)
    return (inspect.isfunction(found) and found.__module__ == MODULE and found.__name__ == name
            and found.__code__.co_filename == getattr(module, "__file__", None))


def replaced() -> list:
    """The helpers of HELPERS that are not the reference module's own function now."""
    module = sys.modules.get(MODULE)
    if module is None:
        return []
    from . import proxy5f_measure        # seat proxy5f: Turns.latest replaced
    return [name for name in HELPERS if hasattr(module, name) and not _own(module, name)] + proxy5f_measure.replaced()


def answer(line):
    """The test's replacement called with car-adv's arguments, its answer as car-adv reads it."""
    helper = line["helper"]
    from . import proxy5f_measure
    if helper in proxy5f_measure.HELPERS:
        return proxy5f_measure.answer(line)
    if helper not in HELPERS:
        raise AttributeError(helper)
    return plain(getattr(sys.modules[MODULE], helper)(*list(line.get("args") or [])))
