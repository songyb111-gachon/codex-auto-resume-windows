"""An older version's UsageStop run over car-adv's
usage_pause - test_advanced_usagestop_doubt_legacy and test_advanced_usagestop_legacy_hold.

Those tests read engine/usagestop.py from the v0.6.25 and v0.6.26-beta tags and `patch.multiple(UsageStop, ...)` every
callable of the old class onto the class, or call one old method (`_waiting`) with the runtime's code: the downgrade a
person makes, run on the state this version writes. The old methods are the tags' Python by design - the test's subject;
everything of v0.6.26 is car-adv's:

* the forwarded `UsageStop` (proxy5a2_hooked.py) carries every name of the old classes, so `patch.multiple` finds each;
  a replaced `tick` is asked of the test as any replaced hook is (advserve hooked.rs), and is handed core's own view (the
  id the test gave car-adv's tick, `{"ask": "hooked", "view"}`), which the old errand keeps for its run;
* the runtime's usage_pause code (worlds.py `RustCode`) answers each name the test replaced on the class with that
  function bound to the code (`replaced`), as the reference's instance finds its class's patched method;
* what the old methods read of the code is car-adv's: `_scoped` (proxy5a3_chat.CodeScoped: car-adv's Scoped of the
  capability), the base class's `_mark()`, `holding()` and `_count(code)` (`base`: car-adv's code, through the code whose
  replaced hook is asking - advserve hooked.rs `method_call` - else the runtime's), `paths` (the runtime's); `_stop`,
  `_start` and `_home` are what the test set on the code (None where it set none, so the old code falls back to the
  test's patched `ipc.stop_turn`/`start_turn` as the reference's does);
* the old class's own memory (`_notices`, `_backoff`, `_stopped`, `_unsure`, `_missing`) is v0.6.26's `__init__`'s empty
  values, one per code made (`SLOTS`) - handed, never run: the old methods are what fill them.

An errand the replaced tick returns (the old `_StopErrand`) is the test's object: car-adv runs it in core's guard (runtime
`_object` "run", advserve ProxyThing).
"""
from __future__ import annotations

import inspect

from .pipe import PIPE, plain

CAPABILITY = "usage_pause"
# v0.6.26's UsageStop.__init__ values of the slots the old methods keep their memory in (engine/usagestop.py).
SLOTS = {"_notices": list, "_backoff": dict, "_stopped": list, "_unsure": dict, "_missing": dict}
# The base class's (UsagePause) methods the old methods call on the code: car-adv's.
BASE = ("_mark", "holding", "_count")


def _forwarded():
    from .proxy5a2_hooked import _classes
    return _classes().get(CAPABILITY)


def replaced(code, name):
    """The test's function at `name` on the forwarded UsageStop (an older version's method `patch.multiple` put there),
    bound to `code`; None where the class holds its own (or nothing) at that name."""
    made = _forwarded()
    if made is None:
        return None
    value = vars(made).get(name)
    if not inspect.isfunction(value) or value.__module__ == made.__module__:
        return None
    return value.__get__(code)


def base(code, name):
    """The base class's `name` of usage_pause's code, car-adv's (advserve hooked.rs `stop_method`)."""
    def call(*arguments):
        runtime = code._runtime
        args = [plain(each) for each in arguments]
        found = PIPE.request(runtime._session, "p5a2", method="hooked.method", capability=CAPABILITY, name=name,
                             args=args)
        if isinstance(found, dict) and found.get("not_inner"):
            found = runtime._call("code_call", CAPABILITY, name, args)
        return found
    return call


def attribute(code, name):
    """What usage_pause's RustCode answers for `name` for an older version's methods (module docstring), else None."""
    if code.capability != CAPABILITY:
        return None
    found = replaced(code, name)
    if found is not None:
        return found
    if name in SLOTS:
        made = SLOTS[name]()
        object.__setattr__(code, name, made)
        return made
    if name in BASE:
        return base(code, name)
    if name == "paths":
        return code._runtime.paths
    return None


def view_of(runtime, line):
    """Core's view a replaced hook is handed: the one the test gave car-adv's tick (by its id), else None."""
    number = line.get("view")
    views = getattr(runtime, "_views", None) or {}
    return views.get(number) if isinstance(number, int) else None
