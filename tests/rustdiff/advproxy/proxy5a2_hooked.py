"""Seat proxy5a2: a shipped code's hook a test patched with a FUNCTION of its own (`patch.object(UsageStop, "tick",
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
    return getattr(value, "__qualname__", None) == "%s.%s" % (made.__qualname__, name)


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
    found = function(code, _HookView())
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
    """usage_pause's code class as a test patches it: its hooks car-adv's (`inner`)."""

    def tick(self, view):
        return inner(self, "tick")

    def records(self, view):
        return inner(self, "records")

