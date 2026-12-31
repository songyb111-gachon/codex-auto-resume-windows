"""A shipped code's hook a test patched with a FUNCTION of its own (`patch.object(UsageStop, "tick",
tick)`, `type(code).records = lambda self, view: [...]`), on car-adv's code (advserve hooked.rs).

* `function_hooks()` names each such hook on every request (pipe.py `patched_hooks`, as `[capability, hook,
  "__function__"]`): a plain function on the code's class that is not the class's own (its `__qualname__` is not
  `<Class>.<hook>`).
* car-adv's code of that capability asks the test then (`{"ask": "hooked", "capability", "hook"}`, Runtime.answer): the
  test's function is called with the test's code (the RustCode) and a view of car-adv's (`_HookView`), and what it
  answers is said back as a hook's answer is (runtime.py `_encode`).
* The test's function may call the class's own hook it replaced (`real = UsageStop.tick` before the patch): the
  forwarded class's own method asks car-adv's code back for its hook, on car-adv's own view, as a nested request
  (`hooked.inner`) - what it answered handed on as it is (`_Inner`: an errand stays car-adv's).
* `type(code)` of a RustCode is a class of its capability (worlds.py `RustCode.__new__`) whose attribute sets land on the
  code's class (`_code_classes`): a test's `type(code).records = ...` patches that class, as it does on the reference.

`UsageStop` (engine.usagestop) is forwarded here for that: its `tick` is car-adv's code's own.
"""
from __future__ import annotations

from .pipe import PIPE


def _classes():
    """{capability: its code class}: pipe.py's (each `make`'s return annotation) and usage_pause's, whose factory
    (engine.usage.make_pause) names none - its class is engine.usagestop's UsageStop."""
    import sys
    from .pipe import _code_classes
    found = dict(_code_classes())
    stop = sys.modules.get("codex_auto_resume_advanced.engine.usagestop")
    if stop is not None and isinstance(getattr(stop, "UsageStop", None), type):
        found.setdefault("usage_pause", stop.UsageStop)
    return found


def _own(made, name, value) -> bool:
    # Its module too - an older version's UsageStop (test_advanced_usagestop_legacy_hold `legacy`, a
    # module of its own) has the same class name, so its `tick` has the forwarder's own qualified name
    return (getattr(value, "__qualname__", None) == "%s.%s" % (made.__qualname__, name)
            and getattr(value, "__module__", None) == made.__module__)


def function_hooks() -> list:
    import inspect
    from .pipe import HOOK_NAMES
    found = []
    for capability, made in _classes().items():
        for name, value in vars(made).items():
            if name in HOOK_NAMES and inspect.isfunction(value) and not _own(made, name, value):
                found.append([capability, name, "__function__"])
    return found


class _HookView:
    """core's view as a patched hook is handed it on car-adv's side: car-adv keeps its own (the class's own hook,
    asked back, reads that one)."""

    def __getattr__(self, name):
        raise AttributeError("advproxy: the view of a patched hook is car-adv's (%s)" % name)


class _Inner:
    """What car-adv's own hook answered, kept there by number: handed back as it is."""

    def __init__(self, number):
        self.number = number


def answer(runtime, line):
    """`{"ask": "hooked"}`: the test's function for the hook, called with the test's code."""
    capability, hook = line["capability"], line["hook"]
    made = _classes()[capability]
    function = vars(made)[hook]
    code = runtime._code_of(runtime.registry.get(capability))
    # Core's own view, the one the test gave car-adv's tick (an older version's tick keeps it for its
    # errand, which reads `thread_enabled` of it); _HookView where car-adv named none
    from .inthost_legacy import view_of
    seen = view_of(runtime, line)
    found = function(code, seen if seen is not None else _HookView())
    if isinstance(found, _Inner):
        return {"inner": found.number}
    return runtime._encode(found)


def inner(code, hook):
    """The class's own hook, car-adv's: asked of the code the outer ask was made for, on car-adv's view."""
    from codex_auto_resume.domain.plug import DEFER, Alternative
    runtime = code._runtime
    found = PIPE.request(runtime._session, "p5a2", method="hooked.inner", capability=code.capability, hook=hook)
    if "inner" in found:
        return _Inner(found["inner"])
    if "defer" in found:
        return DEFER
    if "word" in found:
        return Alternative(found["word"])
    if "tuple" in found:
        return tuple(found["tuple"])
    if "set" in found:
        return set(found["set"])
    return found.get("value")


class UsageStop:
    """usage_pause's code class as a test patches it: its hooks car-adv's (`inner`).

    it also carries every other name of v0.6.25's and v0.6.26-beta's UsageStop, so a test's
    `patch.multiple(UsageStop, **vars(old.UsageStop))` finds each (inthost_legacy.py). Where it holds its own, the code's
    own memory is car-adv's (`_waiting`, `_once`, `_notice`, `notices`: advserve hooked.rs `stop_method`, on the runtime's
    code); the steps car-adv runs only inside its own tick and errand (reading Codex, the stops, the continuations after
    the reset) have no seam a test can call from outside them, and say so."""

    def tick(self, view):
        return inner(self, "tick")

    def records(self, view):
        return inner(self, "records")

    def _waiting(self):
        return _stop_own(self, "_waiting")

    def _once(self, newly):
        return _stop_own(self, "_once", newly)

    def _notice(self, kind, window):
        return _stop_own(self, "_notice", kind, window)

    def notices(self, now):
        return _stop_own(self, "notices", now)

    def _codex_home(self):
        _inside("_codex_home")

    def _source(self):
        _inside("_source")

    def _locale(self):
        _inside("_locale")

    def _running(self, view):
        _inside("_running")

    def _remember(self, thread, turn, window):
        from .proxy5a3_chat import _remember        # car-adv's `remember` (advserve ops_proxy5a3 code_call)
        return _remember(self)(thread, turn, window)

    def stop_all(self, targets, window, guard=None):
        _inside("stop_all")

    def after_reset(self, view, guard=None):
        _inside("after_reset")

    def _carry(self, row, rule, start, guard, now, failures):
        _inside("_carry")

    def _message_instead(self, row, rows, now):
        _inside("_message_instead")


def _stop_own(code, name, *arguments):
    from .inthost_legacy import base
    return base(code, name)(*arguments)


def _inside(name):
    raise NotImplementedError("advproxy: car-adv's own %s runs inside its tick and errand only" % name)

