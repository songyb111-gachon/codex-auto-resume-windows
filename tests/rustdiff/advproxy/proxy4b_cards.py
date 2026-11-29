"""The forwarders of seat proxy4b (proxy completion part 4, the REST families): module functions of the advanced package
a test calls by name, as car-adv's through advserve's `p4b` call (examples/advserve/ops_proxy4b.rs), each with the
reference's signature. What the reference reads of core's own modules (`pairing._OWN`, `pairing._app_main`,
`pairing.engine_row`) car-adv asks back here, answered with the test's core as it stands at the ask - so a test's patch
of core is what car-adv meets. A runtime of any other kind than car-adv's goes to the reference's own function.

    control.chat    limit_full                (car_adv::control::chat)
    codex.swap      other_engines             (car_adv::codex::swap::other_engines_with)
    images          kind                      (car_adv::images::kind)
    control.earlycheck  view, check           (car_adv::control::earlycheck; a patched sendnow.wake asked back)
"""
from __future__ import annotations

import sys

from .pipe import PIPE, plain


def _reference(module, name):
    found = getattr(sys.modules["codex_auto_resume_advanced." + module], name)
    return getattr(found, "__advproxy_reference__", None) or found


def _rust(runtime) -> bool:
    from .runtime import Runtime
    return isinstance(runtime, Runtime)


class _Asker:
    """The test's side of one `p4b` call: car-adv's questions answered by `answers[name](**fields)`."""

    def __init__(self, **answers):
        self.answers = answers

    def answer(self, line):
        return plain(self.answers[line["name"]](line))

    def raised(self, reply):
        name, message = reply.get("raised"), reply.get("message") or ""
        made = __builtins__.get(name) if isinstance(__builtins__, dict) else getattr(__builtins__, name, None)
        if isinstance(made, type) and issubclass(made, BaseException):
            return made(message) if message else made()
        return RuntimeError("%s: %s" % (name, message))


def _call(method, *arguments, session=0, **answers):
    asker = _Asker(**answers)
    number = PIPE.session(asker)
    try:
        return PIPE.request(session or number, "p4b", method=method, asker=number,
                            args=[plain(each) for each in arguments])
    finally:
        del asker


# ------------------------------------------------------------------ control.chat

def chat_limit_full(runtime, now) -> bool:
    if not _rust(runtime):
        return _reference("control.chat", "limit_full")(runtime, now)
    return bool(_call("chat.limit_full", now, session=runtime._session))


# ------------------------------------------------------------------ codex.swap

def _own(_line):
    from codex_auto_resume.codex import pairing
    with pairing._OWN_LOCK:
        return [mark[0] for mark in pairing._OWN]


def _app_main(line):
    from codex_auto_resume.codex import pairing
    return pairing._app_main(line["rows"])["pid"]


def _engine_row(line):
    from codex_auto_resume.codex import pairing
    return bool(pairing.engine_row(line["row"]))


def swap_other_engines(rows, *, app_open) -> bool:
    return bool(_call("swap.other_engines", rows if isinstance(rows, list) else None, bool(app_open),
                      own=_own, app_main=_app_main, engine_row=_engine_row))


# ------------------------------------------------------------------ images

def images_kind(data):
    """`{"bytes": [...]}` for bytes or a bytearray; anything else crosses as None, which car-adv answers None for."""
    found = _call("images.kind", {"bytes": list(data)} if isinstance(data, (bytes, bytearray)) else None)
    return found


# ------------------------------------------------------------------ control.earlycheck

def _folder(store):
    """The folder of core's store a test hands (`store.state_dir`), None for none - car-adv opens core's state there,
    as the reference reads the store it is handed; a store of any other kind (no folder) goes to the reference."""
    if store is None:
        return None, True
    folder = getattr(store, "state_dir", None)
    return (str(folder), True) if folder is not None else (None, False)


def earlycheck_view(runtime, store=None) -> dict:
    folder, known = _folder(store)
    if not _rust(runtime) or not known:
        return _reference("control.earlycheck", "view")(runtime, store=store)
    return dict(_call("earlycheck.view", folder, session=runtime._session))


def earlycheck_check(runtime, store=None) -> dict:
    folder, known = _folder(store)
    if not _rust(runtime) or not known:
        return _reference("control.earlycheck", "check")(runtime, store=store)
    return dict(_call("earlycheck.check", folder, session=runtime._session))


# ------------------------------------------------------------------ the wake (control.sendnow.wake)

def _wake_seam(runtime, capability, code, state_dir):
    """car-adv's `sendnow::wake` asks here (advserve `ops_proxy4b::wake`): a test's patch of `control.sendnow.wake`
    answers; unpatched, car-adv signals its own event of the scratch home, as before."""
    import sys as _sys
    from . import worlds
    module = _sys.modules.get("codex_auto_resume_advanced.control.sendnow")
    patched = worlds._patched(module, "wake") if module is not None else None
    if patched is None:
        return {"patched": False}
    try:
        return {"patched": True, "value": bool(patched(runtime.paths))}
    except Exception as error:     # noqa: BLE001 - the reference's `try: wake(paths) except Exception`
        return {"patched": True, "raised": type(error).__name__}


def _register():
    from . import worlds
    worlds.SEAMS.setdefault("p4b_wake", _wake_seam)


_register()
