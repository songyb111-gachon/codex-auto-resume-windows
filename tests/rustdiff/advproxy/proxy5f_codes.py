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
HOOKS = {"reset_message": ("gate",)}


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
