"""The forwarders of seat proxy5b for the courier's rounds: car-adv's `courier::channels`, `courier::outbox` and
`courier::main` through advserve's `p5b` call (examples/advserve/ops_proxy5b2.rs), each with the reference's signature.

What the test hands is asked back here: its Secrets (proxy5b_courier's asked backend), its opener (seat proxy4b4's
asked opener), its smtplib stand-in at the session's level - `SMTP(host, port, timeout=)` / `SMTP_SSL(..., context=)`,
`starttls(context=)`, `login`, `send_message` (the message car-adv flattened, parsed back into an EmailMessage),
`quit` - what it raises sorted in the order of the reference's `except` clauses; and `courier.main`'s seams (the runtime
its factory makes, the mutex, `paused`, `clock`, `sleep`). Nothing handed: no opener (refused), no SMTP (a wire that
connects nowhere), no courier process, no Credential Manager.

    courier.channels  lines, send, test, drain, pair    (car_adv::courier::channels; `mail` is proxy4b4's)
    courier.outbox    enqueue, refusals_today          (car_adv::courier::outbox)
    courier.__main__  main                             (car_adv::courier::main::main_with; `--serve` too, seat
                                                        proxy5b3: the resident's mutex here, `server=` and `rounds`)
"""
from __future__ import annotations

import sys

from .pipe import PIPE, plain
from . import proxy5b_courier as _courier

_PACKAGE = "codex_auto_resume_advanced."


def _module(name):
    return sys.modules[_PACKAGE + name]


def _reference(module, name):
    found = getattr(_module(module), name)
    return getattr(found, "__advproxy_reference__", None) or found


def _catalogs():
    from .proxy4a_pure import _catalogs as where
    return where()


def _smtp_error(error):
    """What the test's stand-in raised, as car-adv's smtp::Error - the reference's `except` clauses in their order."""
    import smtplib
    import socket
    import ssl
    if isinstance(error, smtplib.SMTPNotSupportedError):
        return {"error": "not_supported"}
    if isinstance(error, smtplib.SMTPAuthenticationError):
        return {"error": "authentication", "code": 535}
    if isinstance(error, smtplib.SMTPResponseException):
        code = error.smtp_code if isinstance(error.smtp_code, int) and not isinstance(error.smtp_code, bool) else 0
        return {"error": "response", "code": code}
    if isinstance(error, (smtplib.SMTPRecipientsRefused, smtplib.SMTPSenderRefused)):
        return {"error": "recipients"}
    if isinstance(error, (ssl.SSLError, ssl.CertificateError)):
        return {"error": "tls"}
    if isinstance(error, (smtplib.SMTPException, socket.timeout, TimeoutError, OSError)):
        return {"error": "smtp"}
    raise error


class _Asker(_courier._Asker):
    """The test's side of one round: its Secrets, opener, smtplib stand-in, clock and sleep, and main's seams."""

    def __init__(self, secrets=None, runtime=None, *, opener=None, smtp=None, clock=None, sleep=None, seams=None):
        super().__init__(secrets, runtime)
        from .proxy4b4_courier import _Asker as OpenerAsker
        self.opened = OpenerAsker(opener)
        self.smtp, self.clock, self.sleep, self.seams = smtp, clock, sleep, seams or {}
        self.server = self.context = self.lock = self.made = self.serving = None

    def answer(self, line):
        name = line["name"]
        if name.startswith("smtp."):
            return self._smtp(name[5:], line)
        if name == "clock":
            import time
            return (self.clock or time.time)()
        if name == "sleep":
            import time
            (self.sleep or time.sleep)(line["seconds"])
            return None
        if name in ("runtime", "paused", "lock", "unlock", "work"):
            return self._main(name, line)
        if name in ("server", "close", "addresses"):
            # `--serve`'s server factory, the test's (seat proxy5b3): asked with the runtime main made
            if self.serving is None:
                from .proxy5b3_resident import ServeAsker
                self.serving = ServeAsker(None, self.seams.get("server"))
            self.serving.runtime = self.runtime
            return self.serving.answer(line)
        if name.startswith("secret.") or name in ("code", "start", "run"):
            return super().answer(line)
        return self.opened.answer(line)

    def _smtp(self, name, line):
        try:
            if name == "open":
                if self.context is None:
                    self.context = _module("courier.http").context()
                if line["ssl"]:
                    self.server = self.smtp.SMTP_SSL(line["host"], line["port"], timeout=line["timeout"],
                                                     context=self.context)
                else:
                    self.server = self.smtp.SMTP(line["host"], line["port"], timeout=line["timeout"])
            elif name == "starttls":
                self.server.starttls(context=self.context)
            elif name == "login":
                self.server.login(line["user"], line["password"])
            elif name == "send_message":
                import email
                import email.policy
                self.server.send_message(email.message_from_bytes(bytes(line["message"]), policy=email.policy.default))
            elif name == "quit":
                try:
                    self.server.quit()
                except Exception:      # noqa: BLE001 - the reference's `except Exception: pass`
                    pass
        except Exception as error:     # noqa: BLE001 - sorted as the reference's clauses sort it
            return _smtp_error(error)
        return {"ok": True}

    def _paths(self, line):
        from codex_auto_resume import config
        return config.Paths(line["home"])

    def _main(self, name, line):
        seams = self.seams
        if name == "runtime":
            paths = self._paths(line)
            if seams.get("runtime") is not None:
                made = seams["runtime"](paths)
            else:
                from .runtime import Runtime
                import time
                made = Runtime(paths, clock=seams.get("clock") or time.time)
            self.made = made
            self.runtime = made
            found = getattr(made, "_session", None)
            if not isinstance(found, int):
                raise TypeError("a runtime of the reference's own")
            return found
        if name == "work":
            from . import worlds
            patched = worlds._patched(_module("courier.__main__"), "work")
            if patched is None:
                return {"patched": False}
            try:
                found = patched(self._paths(line), dict(line["found"]), **seams)
            except Exception:              # noqa: BLE001 - the reference's `except Exception: return EXIT_REFUSED`
                return {"patched": True, "raised": True}
            return {"patched": True, "value": found if isinstance(found, int) and not isinstance(found, bool) else None}
        if name == "paused":
            paths = self._paths(line)
            found = seams["paused"](paths) if "paused" in seams else _reference("courier.__main__", "_paused")(paths)
            return found if isinstance(found, bool) else None
        if name == "lock":
            paths = self._paths(line)
            # `--serve` takes the resident's own mutex (seat proxy5b3), as the reference's main does
            default = _reference("courier.resident", "mutex") if line.get("serve") else _reference("courier.__main__",
                                                                                                   "mutex")
            made = (seams.get("mutex") or default)(paths)
            try:
                made.__enter__()
            except Exception as error:     # noqa: BLE001 - the reference's `except Exception`
                return "mutex_busy" if str(error) == "mutex_busy" else "refused"
            self.lock = made
            return None
        if self.lock is not None:
            self.lock.__exit__(None, None, None)
            self.lock = None
        return None


def _said(found):
    """car-adv's answer: its value, or the reference's raise."""
    if "ok" in found:
        return found["ok"]
    if "refused" in found:
        raise _module("courier.address").AddressRefused(found["refused"]) from None
    if "failed" in found:
        raise _module("courier.http").Failed(found["failed"], found.get("status")) from None
    named = found.get("raised")
    if named == "NotSaved":
        raise _module("courier.keep").NotSaved() from None
    made = __builtins__.get(named) if isinstance(__builtins__, dict) else getattr(__builtins__, named, None)
    if isinstance(made, type) and issubclass(made, BaseException):
        raise made() from None
    raise RuntimeError(named)


def _call(method, *arguments, asker, session=0, **fields):
    number = PIPE.session(asker)
    directory, language = _catalogs()
    return _said(PIPE.request(session or number, "p5b", method=method, asker=number, catalogs=directory,
                              language=language, args=[plain(each) for each in arguments], **fields))


def _rust(runtime) -> bool:
    return _courier._rust(runtime)


# ------------------------------------------------------------------ courier.channels

def lines(event, category=None, task=None, at=None, locale=None) -> list:
    return list(_call("channels.lines", str(event), category, task, at, asker=_Asker(), locale=locale))


def send(channel, row, secrets, *, opener=None, smtp=None, locale=None) -> str:
    asker = _Asker(secrets, opener=opener, smtp=smtp)
    return _call("channels.send", channel if isinstance(channel, str) else None, row if isinstance(row, dict) else None,
                 asker=asker, locale=locale, opener=opener is not None, smtp=smtp is not None)


def test(runtime, channel, secrets, *, opener=None, smtp=None) -> int:
    if not _rust(runtime):
        return _reference("courier.channels", "test")(runtime, channel, secrets, opener=opener, smtp=smtp)
    asker = _Asker(secrets, runtime, opener=opener, smtp=smtp)
    return int(_call("channels.test", channel if isinstance(channel, str) else None, asker=asker,
                     session=runtime._session, opener=opener is not None, smtp=smtp is not None))


def drain(runtime, secrets, *, opener=None, smtp=None, now=None) -> int:
    if not _rust(runtime):
        return _reference("courier.channels", "drain")(runtime, secrets, opener=opener, smtp=smtp, now=now)
    asker = _Asker(secrets, runtime, opener=opener, smtp=smtp)
    return int(_call("channels.drain", now, asker=asker, session=runtime._session, opener=opener is not None,
                     smtp=smtp is not None))


def pair(runtime, secrets, *, opener=None, clock=None, sleep=None) -> int:
    if not _rust(runtime):
        return _reference("courier.channels", "pair")(runtime, secrets, opener=opener, clock=clock, sleep=sleep)
    asker = _Asker(secrets, runtime, opener=opener, clock=clock, sleep=sleep)
    return int(_call("channels.pair", asker=asker, session=runtime._session, opener=opener is not None))


# ------------------------------------------------------------------ courier.outbox

def outbox_enqueue(state, channels, event, category, task, at) -> int:
    session = _courier._state_session(state)
    if session is None:
        return _reference("courier.outbox", "enqueue")(state, channels, event, category, task, at)
    return int(_call("outbox.enqueue", list(channels) if isinstance(channels, (list, tuple)) else None,
                     event, category, task, at, asker=_Asker(), session=session))


def outbox_refusals_today(state, channel, now) -> int:
    session = _courier._state_session(state)
    if session is None:
        return _reference("courier.outbox", "refusals_today")(state, channel, now)
    return int(_call("outbox.refusals_today", channel, now, asker=_Asker(), session=session))


# ------------------------------------------------------------------ courier.__main__

def main(argv=None, **seams) -> int:
    argv = sys.argv[1:] if argv is None else list(argv)
    secrets = seams.get("secrets") or _courier._secrets_of(None, None)
    asker = _Asker(secrets, opener=seams.get("opener"), smtp=seams.get("smtp"), clock=seams.get("clock"),
                   sleep=seams.get("sleep"), seams=seams)
    try:
        rounds = seams.get("rounds")
        return int(_call("courier.main", [str(each) for each in argv], asker=asker,
                         opener=seams.get("opener") is not None, smtp=seams.get("smtp") is not None,
                         server=seams.get("server") is not None, rounds=rounds if type(rounds) is int else None))
    finally:
        _close_made(asker, seams)


def _close_made(asker, seams):
    """A runtime main made itself (no `runtime` seam) closed now, as the reference's goes when its round ends: its
    state file is let go before the test's folder is taken away."""
    made, asker.made, asker.runtime = asker.made, None, None
    if made is None or seams.get("runtime") is not None:
        return
    found = getattr(made, "_session", None)
    if isinstance(found, int):
        PIPE.request(0, "close", sessions=[found])


def parse(argv):
    """`parse(argv)`: car-adv's; an argv with a word that is not a text is refused there as here (no flag is one)."""
    argv = list(argv)
    if not all(isinstance(each, str) for each in argv):
        return None
    found = _call("courier.parse", argv, asker=_Asker())
    return dict(found) if isinstance(found, dict) else found
