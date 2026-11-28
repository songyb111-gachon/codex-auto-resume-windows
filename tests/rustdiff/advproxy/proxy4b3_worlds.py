"""The worlds of seat proxy4b3 (proxy completion part 4, the REST families, continued again): the seams car-adv asks the
test back for (`{"ask": "world", "seam": ...}`, worlds.py `answer`), registered in worlds.SEAMS by one line there.

    p4b3_follow  car-adv's `follow::Replaced` (advserve ops_proxy4b3.rs): whether the test replaced the reference's
                 `control.follow._records` or `control.follow.read_turns`, and what the replacement answers - the rows
                 of `_records(runtime, thread)`, or `read_turns(home)(thread, record)` with the home the test names
                 (p4b2_home's rule; None where it names none). Unreplaced, `{"patched": False}`: car-adv's own reader
                 runs; the reference's own function is never called here.
    p4b3_place   car-adv's `images::replaced_place` (advserve ops_proxy4b3.rs): the test's replacement of the
                 reference's `images.place`, called with the runtime's paths, the prompt and the images (`{"patched":
                 True}`, or its raise by class); unreplaced, `{"patched": False}`: car-adv's own place runs.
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


def _place(runtime, capability, code, prompt, chosen):
    from . import worlds
    images = importlib.import_module("codex_auto_resume_advanced.images")
    replaced = worlds._patched(images, "place")
    if replaced is None:
        return {"patched": False}
    try:
        replaced(runtime.paths, prompt, list(chosen))
    except Exception as error:     # noqa: BLE001 - the bridge's `except` around the place: state_unavailable
        return {"patched": True, "raised": type(error).__name__}
    return {"patched": True, "raised": None}


def called_whole(runtime, found, method, arguments):
    """`protocol.submitted(session, method, params)` for a session with no `submit` (a test's FakeSession): the request
    is called whole at the submit, and its answer - or its raise - handed back at the receive by its sequence."""
    from .pipe import plain
    held = runtime.__dict__.setdefault("_world_called_whole", {})
    if method == "submit":
        method_name, params = arguments[0], arguments[1] if len(arguments) > 1 else None
        sequence = runtime.__dict__.get("_world_called_whole_next", 0) + 1
        runtime.__dict__["_world_called_whole_next"] = sequence
        try:
            held[sequence] = (True, found.call(method_name, params))
        except Exception as error:     # noqa: BLE001 - handed back at the receive, as submitted's `again`
            held[sequence] = (False, error)
        return sequence
    _method, sequence = arguments[0], arguments[1]
    ok, value = held.pop(sequence)
    if not ok:
        raise value
    return plain(value)


SEAMS = {"p4b3_follow": _follow, "p4b3_place": _place}
