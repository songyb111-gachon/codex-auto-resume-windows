"""Seat proxy5f3: surfaces' two private readers a test replaces (test_advanced_rows' KindTests), asked while car-adv's
`surfaces::rows` answers (car-adv `asked`, through seat page's `patched` seam - proxy5f3_steer.py).

    surfaces._listed           the test's patch called as the reference's `rows` calls it, `_listed(runtime, None)`
                               (no store: car-adv's status hands none): its rows, or its raise's class
    surfaces._source           the test's patch called once, `_source(runtime)`: its reader kept by number here, and its
                               `home` (the reference's `_KINDS` key)
    surfaces._source.taken     that reader's `taken(thread_id, frozenset(kinds))` as a truth, or its raise's class

Unpatched, each answers "not patched" and car-adv reads its own (core's state, the Codex home) as it does in the
product; the reference's own function is never called here.
"""
from __future__ import annotations

import sys

from .pipe import plain

SURFACES = "codex_auto_resume_advanced.surfaces"


def _patched(name):
    module = sys.modules.get(SURFACES)
    found = getattr(module, name, None) if module is not None else None
    if found is None or (getattr(found, "__module__", None) == SURFACES and getattr(found, "__name__", None) == name):
        return None
    return found


def answer(runtime, dotted, arguments):
    """The seam's answer for `dotted`, or None where `dotted` is not one of these."""
    if dotted == "surfaces._source.taken":
        number, thread, kinds = arguments
        reader = runtime.__dict__.get("_p5f3_sources", {})[number]
        try:
            return {"patched": True, "value": bool(reader.taken(thread, frozenset(kinds)))}
        except Exception as error:                   # noqa: BLE001 - the reference's rows says no kinds then
            return {"patched": True, "raised": type(error).__name__}
    if dotted not in ("surfaces._listed", "surfaces._source"):
        return None
    patch = _patched(dotted.split(".", 1)[1])
    if patch is None:
        return {"patched": False}
    try:
        if dotted == "surfaces._listed":
            return {"patched": True, "value": plain(list(patch(runtime, None)))}
        reader = patch(runtime)
        kept = runtime.__dict__.setdefault("_p5f3_sources", {})
        number = len(kept) + 1
        kept[number] = reader
        return {"patched": True, "value": {"object": number, "home": str(getattr(reader, "home", ""))}}
    except Exception as error:                       # noqa: BLE001 - what the reference meets: the patch's raise
        return {"patched": True, "raised": type(error).__name__}
