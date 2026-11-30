"""Seat page: the two module functions of the advanced edition's control package that the C# page's tests patch, as
car-adv's - and the test's patch of each asked back while car-adv's bridge runs (car-adv `asked`, advserve
`ops_page.rs`).

    control.steer.latest_status(home, thread)   car-adv's control::steer::latest_status (op page.latest_status)
    control.sendnow.wake(paths)                 car-adv's control::sendnow::wake (op page.wake)

The reference's control code looks these up when it calls them, so `patch.object(steer, "latest_status", ...)` (test_
advanced_page_steer) and `patch.object(sendnow, "wake", return_value=True)` (test_advanced_page_options, _resets) decide
what car-adv's advanced-steer and every wake of the watcher answer, and the patch is called as the reference calls it.
While advserve answers a surface call it asks `{"ask": "world", "seam": "patched", "args": [name, args]}`: answered here
with the patch's value (or the class it raised) where the test replaced the name, else "not patched" - and car-adv then
calls its own. The reference's own function is never called here.

A home that is this PC's own Codex home (`%USERPROFILE%\\.codex`) is never read: latest_status answers None for it, as
the reference's answers None for any home it cannot read (seat proxy4a2's rule, worlds._not_this_pcs).
"""
from __future__ import annotations

import os
from pathlib import Path
import sys

from . import worlds
from .pipe import PIPE, plain

MODULES = {"control.steer.latest_status": ("codex_auto_resume_advanced.control.steer", "latest_status"),
           "control.sendnow.wake": ("codex_auto_resume_advanced.control.sendnow", "wake")}


def _op(name, *arguments):
    return PIPE.request(0, "op", op=name, args=[plain(each) for each in arguments])


def _this_pcs(home) -> bool:
    real = Path(os.environ.get("USERPROFILE") or os.path.expanduser("~")) / ".codex"
    try:
        return Path(os.fspath(home)).resolve() == real.resolve()
    except (OSError, TypeError, ValueError):
        return False


def latest_status(home, thread):
    """engine.steer.latest_status as control.steer holds it: the status of `thread`'s latest turn in `home`, or None."""
    if home is None or _this_pcs(home):
        return None
    return _op("page.latest_status", os.fspath(home), thread)


def wake(paths) -> bool:
    """sendnow.wake(paths): wake the watcher of `paths` (the named event of its state folder), as car-adv does."""
    return bool(_op("page.wake", os.fspath(paths.home)))


def _patched(dotted):
    """The test's replacement of `dotted`, or None: the module's own name, or this forwarder, is not a patch."""
    module_name, name = MODULES[dotted]
    module = sys.modules.get(module_name)
    if module is None:
        return None
    found = getattr(module, name, None)
    if found is None or found is globals().get(name) or getattr(found, "__advproxy_reference__", None) is not None:
        return None
    if getattr(found, "__module__", None) == module_name and getattr(found, "__name__", None) == name:
        return None
    return found


def _seam(runtime, capability, code, dotted, args):
    """`{"patched": False}`, or the patch called as the reference calls it: `{"patched": True, "value"}` or its raise's
    class (`{"patched": True, "raised": class}`)."""
    patch = _patched(dotted) if dotted in MODULES else None
    if patch is None:
        return {"patched": False}
    arguments = list(args or [])
    if dotted == "control.sendnow.wake":
        arguments = [runtime.paths]                  # wake(runtime.paths), as each caller in control/ hands it
    try:
        return {"patched": True, "value": plain(patch(*arguments))}
    except Exception as error:                       # what the reference meets: the patch's raise, by its class
        return {"patched": True, "raised": type(error).__name__}


worlds.SEAMS.setdefault("patched", _seam)   # proxy5f3_steer.py's wrapper of it may be there first
