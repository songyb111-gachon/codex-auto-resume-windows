"""The worlds of seat proxy4b3 (proxy completion part 4, the REST families, continued again): the seams car-adv asks the
test back for (`{"ask": "world", "seam": ...}`, worlds.py `answer`), registered in worlds.SEAMS by one line there.

    p4b3_follow  car-adv's `follow::Replaced` (advserve ops_proxy4b3.rs): whether the test replaced the reference's
                 `control.follow._records` or `control.follow.read_turns`, and what the replacement answers - the rows
                 of `_records(runtime, thread)`, or `read_turns(home)(thread, record)` with the home the test names
                 (p4b2_home's rule; None where it names none). Unreplaced, `{"patched": False}`: car-adv's own reader
                 runs; the reference's own function is never called here.
"""
from __future__ import annotations

import importlib


def _follow(runtime, capability, code, kind, *args):
    from . import worlds
    follow = importlib.import_module("codex_auto_resume_advanced.control.follow")
    if kind == "records":
        replaced = worlds._patched(follow, "_records")
        if replaced is None:
            return {"patched": False}
        try:
            rows = replaced(runtime, args[0])
        except Exception as error:     # noqa: BLE001 - the reference's `except Exception`: state_unavailable
            return {"patched": True, "raised": type(error).__name__}
        return {"patched": True, "rows": [dict(row) for row in rows]}
    if kind == "read_turns":
        replaced = worlds._patched(follow, "read_turns")
        if replaced is None:
            return {"patched": False}
        thread, record = args
        # the home the reference hands it is `inuse.home(runtime.paths)`: here the test's own (p4b2_home's rule), or
        # None where it named none - this PC's Codex home is never computed
        home = worlds.SEAMS["p4b2_home"](runtime, capability, code)["home"]
        found = replaced(home)(thread, record)
        return {"patched": True, "found": None if found is None else [dict(row) for row in found]}
    raise KeyError(kind)


SEAMS = {"p4b3_follow": _follow}
