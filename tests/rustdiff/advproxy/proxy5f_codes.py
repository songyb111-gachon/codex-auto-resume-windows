"""Seat proxy5f: a hook of a shipped capability's code a test calls on the code itself, car-adv's (advserve `p5f`
`code.hook`, examples/advserve/ops_proxy5f.rs).

`runtime._code_of(definition)` is worlds.RustCode on Rust; `code.gate("usage", record, {})`
(test_advanced_reset_message) asks car-adv's code of that capability - the one the runtime made for the plug - at that
hook, with the test's arguments; DEFER, an answer word, a tuple or a value come back as the reference's
(proxy4a_codes._said), a raise as its class.
"""
from __future__ import annotations

from .pipe import PIPE, plain

# The hooks, by capability, a test calls on a shipped code.
HOOKS = {"reset_message": ("gate",), "send_now": ("schedule",)}


def hook(code, name):
    """The forwarder of `code.<name>` where HOOKS names it, else None."""
    if name not in HOOKS.get(code.capability, ()):
        return None
    from .proxy4a_codes import _said

    def called(*arguments):
        reply = PIPE.request(code._runtime._session, "p5f", method="code.hook",
                             args=[code.capability, name, [plain(each) for each in arguments]])
        return _said(reply)
    called.__name__ = name
    return called


def reset_message_session(runtime, code):
    """reset_message's `self._session()` as the reference's ResetMessage makes it (worlds.py `open` seam): a test's
    replacement of `ResetMessage._session` called on a shadow of the code (test_advanced_reset_message patches the
    class), else the code's `_open` where the test set one (test_advanced_matrix_stop_reset), else None - the seam's
    own Session over the lane-guarded `inuse.backend`."""
    import inspect
    from . import worlds
    module = worlds._module("reset_message")
    found = module.ResetMessage.__dict__.get("_session")
    own = inspect.isfunction(found) and found.__module__ == module.__name__ and found.__qualname__ == "ResetMessage._session"
    if not own and found is not None:
        return lambda: found(worlds._Shadow(runtime, code))
    return worlds._set(code, "_open")


# ------------------------------------------------------------------ a shipped code's hook patched with a function
# `patch.object(credits.ResetCredit, "schedule", self.early)` (test_advanced_send_now's BesideAnEarlyLookTests) makes
# the reference's code answer with the test's function at that hook; pipe.py's `patched_hooks` covers a patch that
# raises. Each request names the hooks patched with a function (`called_hooks`, pipe.py's `called=`), and advserve's
# hooked.rs asks the world seam `p5f_hook` at each: the test's function called as the reference's code calls its own
# method - bound to a shadow of the code (worlds._Shadow) where it is a function, as it is where it is a bound method
# or another callable - its answer said as ops_proxy4a's hooks say one.
CALLED = ("gate", "schedule", "admission", "text", "sender", "outcome", "start_route", "partition", "supervise",
          "delivery", "unloaded", "notice", "power")


def called_hooks() -> list:
    """[capability, hook] of every hook in CALLED a test has replaced with a callable on a shipped code's reference
    class (one that raises is pipe.py's `patched_hooks`)."""
    import inspect
    from .pipe import _code_classes
    found = []
    for capability, made in _code_classes():
        for name in CALLED:
            value = made.__dict__.get(name)
            if value is None or not callable(value) or (
                    inspect.isfunction(value) and value.__module__ == made.__module__
                    and value.__qualname__ == "%s.%s" % (made.__qualname__, name)):
                continue
            effect = getattr(value, "side_effect", None)
            if isinstance(effect, BaseException) or (isinstance(effect, type) and issubclass(effect, BaseException)):
                continue
            found.append([capability, name])
    return found


def _hook_seam(runtime, capability, code, hook, arguments):
    import inspect
    from codex_auto_resume.domain.plug import DEFER, Alternative
    from . import worlds
    from .pipe import _code_classes
    made = dict(_code_classes())[capability]
    found = made.__dict__[hook]
    if inspect.isfunction(found):
        found = found.__get__(worlds._Shadow(runtime, code), made)
    answer = found(*arguments)
    if answer is DEFER:
        return {"defer": True}
    if isinstance(answer, Alternative):
        return {"word": answer.value}
    if isinstance(answer, tuple):
        return {"tuple": plain(list(answer))}
    if isinstance(answer, (set, frozenset)):
        return {"set": plain(answer)}
    return {"value": plain(answer)}


SEAMS = {"p5f_hook": _hook_seam}


# ------------------------------------------------------------------ control.sendnow's code a test makes itself

def _send_now():
    from .proxy4a_codes import _Code

    class SendNow(_Code):
        """`SendNow(paths)`: car-adv's code (control::sendnow, refused.rs BARE), its P7 answered from the request
        the test's own Scoped holds (`bind(scoped)`: request, since, now asked of it)."""
        CAPABILITY = "send_now"
    return SendNow


SendNow = _send_now()


# ------------------------------------------------------------------ watchlog's two readers a test calls by name

def _watchlog_reference(name):
    import sys
    found = getattr(sys.modules["codex_auto_resume_advanced.watchlog"], name)
    return getattr(found, "__advproxy_reference__", None) or found


def _rust(runtime) -> bool:
    from .runtime import Runtime
    return isinstance(runtime, Runtime)


def watchlog_view(runtime, capability):
    """`watchlog.view(runtime, capability)`: car-adv's (advserve p5f `watchlog.view`) for a runtime of car-adv's; the
    reference's for any other."""
    if not _rust(runtime):
        return _watchlog_reference("view")(runtime, capability)
    return PIPE.request(runtime._session, "p5f", method="watchlog.view", args=[plain(capability)])


def watchlog_exported(runtime):
    """`watchlog.exported(runtime)`: car-adv's for a runtime of car-adv's; the reference's for any other."""
    if not _rust(runtime):
        return _watchlog_reference("exported")(runtime)
    return list(PIPE.request(runtime._session, "p5f", method="watchlog.exported", args=[]))
