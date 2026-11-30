"""The forwarders of seat proxy5b (proxy completion part 5, the REST): the courier's card and its keep, car-adv's through
advserve's `p5b` call (examples/advserve/ops_proxy5b.rs), each with the reference's signature.

**The asked Secrets backend.** A Secrets object the test hands (its fake Credential Manager) is car-adv's backend for the
call: car-adv's `Secrets::new(registry, backend)` asks every target back here as (capability, name) and this side calls
the test's object's `read`, `write`, `delete` - what it raises is the test's answer. No Credential Manager entry is ever
read or written: a call handed no Secrets asks the test's patch of `keep.secrets_of`, and unpatched meets an empty one of
this process's own (the reference's own would open this PC's Credential Manager).

    control.courier   view, save, forget, test, feed_refresh   (car_adv::control::courier)
    courier.keep      read, saved, chat_label, chat_name, keep_chat_name, digest, begin_pairing, pairing
                      (car_adv::courier::keep)

A card's courier start and run are the test's `start=`/`run=`, else its patch of `courier.launch.start`/`run`, else
nothing is started (the reference's would start a courier process on this PC).
"""
from __future__ import annotations

import sys

from .pipe import PIPE, plain

_PACKAGE = "codex_auto_resume_advanced."


def _module(name):
    # imported where it is not yet (seat proxy5b4): the reference's `pair_start` imports control.courier itself, and a
    # test that never did saw its pairing code fail (test_advanced_telegram's pairing card)
    import importlib
    return importlib.import_module(_PACKAGE + name)


def _reference(module, name):
    found = getattr(_module(module), name)
    return getattr(found, "__advproxy_reference__", None) or found


def _rust(runtime) -> bool:
    from .runtime import Runtime
    return isinstance(runtime, Runtime)


class _Empty:
    """A Credential Manager of this process's own, empty: what a call handed no Secrets meets here."""

    def __init__(self):
        self.kept = {}

    def read(self, capability, name):
        return self.kept.get((capability, name))

    def write(self, capability, name, secret):
        self.kept[(capability, name)] = secret

    def delete(self, capability, name):
        return self.kept.pop((capability, name), None) is not None


_EMPTY = _Empty()


def _secrets_of(runtime, secrets):
    """`_secrets(runtime, secrets)`: the test's own, else its patch of keep.secrets_of, else an empty one here."""
    if secrets is not None:
        return secrets
    import importlib
    from . import worlds
    patched = worlds._patched(importlib.import_module(_PACKAGE + "courier.keep"), "secrets_of")
    if patched is None:
        return _EMPTY
    return patched(runtime.registry if runtime is not None else None)


def _launch(name):
    from . import worlds
    return worlds._patched(_module("courier.launch"), name) if _PACKAGE + "courier.launch" in sys.modules else None


def _test_code(code):
    """`TEST_WORDS.get(code, ...)`'s key as car-adv reads it: a whole number (a bool is one, as dict keys compare), else
    None."""
    if isinstance(code, bool):
        return int(code)
    if isinstance(code, int):
        return code
    if isinstance(code, float) and code == code and code.is_integer():
        return int(code)
    return None


class _Asker:
    """The test's side of one `p5b` call: its Secrets, the card's start and run, the pairing code."""

    def __init__(self, secrets=None, runtime=None, start=None, run=None):
        self.secrets, self.runtime, self.start, self.run = secrets, runtime, start, run

    def answer(self, line):
        name = line["name"]
        if name == "secret.read":
            found = self.secrets.read(line["capability"], line["key"])
            return found if isinstance(found, str) else None
        if name == "secret.write":
            self.secrets.write(line["capability"], line["key"], line["secret"])
            return None
        if name == "secret.delete":
            return bool(self.secrets.delete(line["capability"], line["key"]))
        if name == "code":
            return "%06d" % _module("control.courier").random.randbelow(10 ** 6)
        if name == "start":
            start = self.start or _launch("start")
            return bool(start(self.runtime.paths, *line["extra"])) if start is not None else False
        if name == "run":
            run = self.run or _launch("run")
            if run is None:
                return None
            return _test_code(run(self.runtime.paths, *line["extra"], timeout=line["timeout"]))
        raise RuntimeError("no such question: %s" % name)

    def raised(self, reply):
        name, message = reply.get("raised"), reply.get("message") or ""
        if name == "SecretError":
            from codex_auto_resume_advanced.credentials import SecretError
            return SecretError(message or "secret")
        if name == "ValueError":
            return ValueError(message)
        made = __builtins__.get(name) if isinstance(__builtins__, dict) else getattr(__builtins__, name, None)
        if isinstance(made, type) and issubclass(made, BaseException):
            return made(message) if message else made()
        return RuntimeError("%s: %s" % (name, message))


def _call(method, *arguments, asker, session=0):
    number = PIPE.session(asker)
    return PIPE.request(session or number, "p5b", method=method, asker=number,
                        args=[plain(each) for each in arguments])


# ------------------------------------------------------------------ control.courier (the card)

def card_view(runtime, *, secrets=None) -> dict:
    if not _rust(runtime):
        return _reference("control.courier", "view")(runtime, secrets=secrets)
    asker = _Asker(_secrets_of(runtime, secrets), runtime)
    return dict(_call("card.view", asker=asker, session=runtime._session))


def card_save(runtime, argument, *, secrets=None, start=None) -> dict:
    if not _rust(runtime):
        return _reference("control.courier", "save")(runtime, argument, secrets=secrets, start=start)
    asker = _Asker(_secrets_of(runtime, secrets), runtime, start=start)
    return dict(_call("card.save", argument if isinstance(argument, dict) else {}, asker=asker,
                      session=runtime._session))


def card_forget(runtime, channel, *, secrets=None) -> dict:
    if not _rust(runtime):
        return _reference("control.courier", "forget")(runtime, channel, secrets=secrets)
    asker = _Asker(_secrets_of(runtime, secrets), runtime)
    return dict(_call("card.forget", channel if isinstance(channel, str) else None, asker=asker,
                      session=runtime._session))


def card_test(runtime, channel, *, secrets=None, run=None) -> dict:
    if not _rust(runtime):
        return _reference("control.courier", "test")(runtime, channel, secrets=secrets, run=run)
    asker = _Asker(_secrets_of(runtime, secrets), runtime, run=run)
    return dict(_call("card.test", channel if isinstance(channel, str) else None, asker=asker,
                      session=runtime._session))


def card_feed_refresh(runtime, *, start=None) -> dict:
    if not _rust(runtime):
        return _reference("control.courier", "feed_refresh")(runtime, start=start)
    asker = _Asker(None, runtime, start=start)
    return dict(_call("card.feed_refresh", asker=asker, session=runtime._session))


# ------------------------------------------------------------------ courier.keep

def _state_session(state):
    found = getattr(state, "_session", None)
    return found if isinstance(found, int) and found else None


def keep_read(secrets, name):
    return _call("keep.read", name if isinstance(name, str) else None, asker=_Asker(secrets))


def keep_saved(secrets, channel) -> bool:
    return bool(_call("keep.saved", channel if isinstance(channel, str) else None, asker=_Asker(secrets)))


def keep_chat_label(chat):
    return _call("keep.chat_label", chat if isinstance(chat, dict) else None, asker=_Asker())


def keep_chat_name(secrets):
    return _call("keep.chat_name", asker=_Asker(secrets))


def keep_keep_chat_name(secrets, chat) -> bool:
    return bool(_call("keep.keep_chat_name", chat if isinstance(chat, dict) else None, asker=_Asker(secrets)))


def keep_digest(code) -> str:
    return _call("keep.digest", str(code), asker=_Asker())


def keep_begin_pairing(state, code, now) -> None:
    session = _state_session(state)
    if session is None:
        return _reference("courier.keep", "begin_pairing")(state, code, now)
    _call("keep.begin_pairing", code if isinstance(code, str) else None, now, asker=_Asker(), session=session)


def keep_pairing(state):
    session = _state_session(state)
    if session is None:
        return _reference("courier.keep", "pairing")(state)
    found = _call("keep.pairing", asker=_Asker(), session=session)
    return dict(found) if isinstance(found, dict) else found
