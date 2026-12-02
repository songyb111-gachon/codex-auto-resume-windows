"""Seat proxy5i: open_to_send (engine.opentarget) - its code's world asked of the test, and the module's two candidate
rules car-adv's (advserve ops_proxy5i.rs, worlds.rs `open_world`).

The runtime's open_to_send code is car-adv's `OpenTarget` with a world whose five hands are the reference module's own
functions as the test has them at each ask (`patch.object(opentarget, "idle_seconds", ...)`): `idle_seconds`,
`handler_registered`, `app_running`, `open_link(thread_id)`, `app_holds(paths, thread)`. One the test did not replace is
never called - it would read this PC's input, its registry, its process list or its Codex app, or hand Windows a link -
and answers as car-adv's bare world does (no idle time, no handler, not known to run, not handed, not told).

    core_candidate(row, start_codex), own_candidate(row, start_codex)    car-adv's (op proxy5i.opentarget.*)
"""
from __future__ import annotations

from .pipe import PIPE, plain


def _module():
    import importlib
    return importlib.import_module("codex_auto_resume_advanced.engine.opentarget")


def _replaced(name):
    """The test's replacement of `opentarget.<name>`, else None (worlds.py `_patched`: the module's own is never called)."""
    from .worlds import _patched
    return _patched(_module(), name)


def _idle_seconds(runtime, capability, code):
    found = _replaced("idle_seconds")
    return None if found is None else found()


def _handler_registered(runtime, capability, code):
    found = _replaced("handler_registered")
    return False if found is None else found() is True


def _app_running(runtime, capability, code):
    found = _replaced("app_running")
    if found is None:
        return None
    answer = found()
    return answer if answer is True or answer is False else None


def _open_link(runtime, capability, code, thread):
    found = _replaced("open_link")
    return False if found is None else found(thread) is True


def _app_holds(runtime, capability, code, thread):
    found = _replaced("app_holds")
    if found is None:
        return None
    answer = found(runtime.paths, thread)
    return answer if answer is True or answer is False else None


SEAMS = {"open_idle_seconds": _idle_seconds, "open_handler_registered": _handler_registered,
         "open_app_running": _app_running, "open_link": _open_link, "open_app_holds": _app_holds}


def core_candidate(row, start_codex):
    from .proxy5i_retries import _PURE_SESSION
    return PIPE.request(_PURE_SESSION, "p5i", method="opentarget.core_candidate", row=plain(row),
                        start=bool(start_codex))


def own_candidate(row, start_codex) -> bool:
    from .proxy5i_retries import _PURE_SESSION
    return bool(PIPE.request(_PURE_SESSION, "p5i", method="opentarget.own_candidate", row=plain(row),
                             start=bool(start_codex)))
