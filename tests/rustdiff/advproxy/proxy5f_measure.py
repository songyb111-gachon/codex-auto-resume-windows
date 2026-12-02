"""Seat proxy5f: `Turns.latest` replaced by a test, asked by car-adv's measure (advserve `p4b2`, the helper
`Turns.latest` of proxy4b3_helpers' ask).

`patch.object(turns.Turns, "latest", newest)` (test_advanced_measure_v020's SteerTests and Steer2Tests) replaces the
history's latest turn the reference's probes read as `turns.Turns(home).latest(thread)`. Under the proxy
`codex.turns.Turns` is proxy4a_turns' class and the probe is car-adv's, which reads the history itself - so a
`measure.run` names `Turns.latest` among its replaced helpers while the class's own method is not proxy4a_turns'
(`replaced`), and car-adv's `Context::latest_of` asks it (`answer`): the replacement called as the reference calls it,
on a `Turns(home)`; a turn crosses as its fields (the ones it has), None as None, a raise by its class.
"""
from __future__ import annotations

from . import proxy4a_turns
from .pipe import plain

HELPERS = ("Turns.latest",)
_OWN = proxy4a_turns.Turns.__dict__["latest"]
FIELDS = ("turn_id", "status", "errored", "completed_at", "final_agent", "ordinal")


def replaced() -> list:
    return [] if proxy4a_turns.Turns.__dict__.get("latest") is _OWN else ["Turns.latest"]


def answer(line):
    home, thread = (list(line.get("args") or []) + [None, None])[:2]
    found = proxy4a_turns.Turns(home).latest(thread)
    if found is None:
        return None
    return {name: plain(getattr(found, name)) for name in FIELDS if hasattr(found, name)}
