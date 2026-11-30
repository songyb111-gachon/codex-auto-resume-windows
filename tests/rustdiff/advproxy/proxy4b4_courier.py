"""The forwarders of seat proxy4b4: the courier's address checks and its one way to a service, car-adv's
(`courier::address`, `courier::http`) through advserve's `p4b4` call (examples/advserve/ops_proxy4b4.rs), each with the
reference's signature.

    courier.address   checked_url, checked_smtp, checked_token, checked_mailbox, host_problem
    courier.http      request, post, get    (over the test's own opener, asked: `_Asker.open`)
    courier.channels  mail                  (over smtplib's socket as the test patched it, asked: `_Asker._connect`)
    courier.feed      parse, save, touch, read, unreached, refresh   (refresh over the test's opener, asked)

car-adv makes the request; the test's opener (its fake, or urllib's over a loopback server of its own) is called here
with the urllib `Request` car-adv made, and its reply read here as urllib's is (`reply.read(most)`, `http._stop`,
`reply.close()`); how it failed is said in car-adv's closed words (`http::Fault`), and a raise car-adv only passes on
comes back as the very object. A request handed no opener is refused by advserve (nothing here reaches the network).
A refusal is the reference's AddressRefused, a failure its `http.Failed`, raised `from None` as the reference's are.
"""
from __future__ import annotations

import sys

from .pipe import PIPE, plain

_PACKAGE = "codex_auto_resume_advanced.courier."


def _module(name):
    return sys.modules[_PACKAGE + name]


def _reference(module, name):
    found = getattr(_module(module), name)
    return getattr(found, "__advproxy_reference__", None) or found


def _primitive(value):
    """What crosses as a value a check reads: a text, a number, a truth value or None; anything else as None (which every
    check refuses as the reference refuses a value that is not a text)."""
    return value if value is None or isinstance(value, (str, int, float, bool)) else None


class _Asker:
    """The test's side of one `p4b4` call: its opener and its replaced check, asked; the last raise of the test's own."""

    def __init__(self, opener=None):
        self.opener, self.kept = opener, None

    def raised(self, reply):
        return RuntimeError("%s: %s" % (reply.get("raised"), reply.get("message") or ""))

    def answer(self, line):
        if line["name"] == "connect":
            return self._connect(line)
        if line["name"] == "hostname":
            # smtplib's `socket.getfqdn()`, asked when car-adv's session names this PC: after the 220, as smtplib's
            # `__init__` asks it (seat proxy5b3; asked before the call, it was timed by the test and not by the time in all)
            import socket
            return {"hostname": socket.getfqdn()}
        if line["name"] == "check":
            try:
                _module("http").checked_url(line["url"])
            except BaseException as error:     # noqa: BLE001 - the replacement's raise, kept to come back whole
                self.kept = error
                return {"raised": type(error).__name__}
            return {"ok": True}
        return self._open(line["request"], line["most"])

    def _connect(self, line):
        """smtplib's `socket.create_connection((host, port), timeout)` as the test has it patched: the port of this PC's
        loopback it reached (the probe closed; car-adv connects there itself), else None. Unpatched, nothing is
        called - the reference's would reach the network."""
        import socket
        made = socket.create_connection
        if getattr(made, "__module__", None) == "socket":
            return {"loopback": None}
        sock = made((line["host"], line["port"]), line["timeout"])
        try:
            peer = sock.getpeername()
        finally:
            sock.close()
        return {"loopback": peer[1] if peer[0] in ("127.0.0.1", "::1") else None}

    def _open(self, asked, most):
        import http.client as httpclient
        import socket
        import ssl
        import urllib.error
        import urllib.request
        http = _module("http")
        body = None if asked["body"] is None else bytes(asked["body"]["bytes"])
        made = urllib.request.Request(asked["url"], data=body, method=asked["method"],
                                      headers=dict((name, value) for name, value in asked["headers"]))
        try:
            reply = self.opener.open(made, timeout=asked["timeout"])
        except urllib.error.HTTPError as exc:
            http._stop(getattr(exc, "fp", None))
            try:
                exc.close()
            except Exception:
                pass
            return {"fault": {"status": exc.code if isinstance(exc.code, int) else None}}
        except urllib.error.URLError as exc:
            return {"fault": "tls" if isinstance(exc.reason, (ssl.SSLError, ssl.CertificateError)) else "timeout"}
        except (ssl.SSLError, ssl.CertificateError):
            return {"fault": "tls"}
        except (socket.timeout, TimeoutError, OSError, httpclient.HTTPException):
            return {"fault": "timeout"}
        except BaseException as error:     # noqa: BLE001 - passed on by car-adv: the very object comes back
            self.kept = error
            return {"fault": {"raised": type(error).__name__}}
        try:
            status = getattr(reply, "status", None)
            status = status if isinstance(status, int) and not isinstance(status, bool) else None
            if http._class(200 if status is None else status) != "2xx":
                read = {"bytes": []}                      # a refusal is never read (the opener's contract)
            else:
                try:
                    read = {"bytes": list(reply.read(most))}
                except (socket.timeout, TimeoutError, OSError, httpclient.HTTPException):
                    read = {"fault": "timeout"}
                except BaseException as error:     # noqa: BLE001
                    self.kept = error
                    read = {"fault": {"raised": type(error).__name__}}
            return {"status": status, "body": read, "expired": bool(http._stop(reply))}
        finally:
            close = getattr(reply, "close", None)
            if callable(close):
                try:
                    close()
                except Exception:
                    pass


def _said(found, asker=None):
    """car-adv's answer: its value, or the reference's raise."""
    if "ok" in found:
        return found["ok"]
    if "refused" in found:
        raise _module("address").AddressRefused(found["refused"]) from None
    if "failed" in found:
        raise _module("http").Failed(found["failed"], found.get("status")) from None
    named = found.get("raised")
    if asker is not None and asker.kept is not None and type(asker.kept).__name__ == named:
        raise asker.kept
    if named == "ValueError":
        raise ValueError("body")
    raise RuntimeError(named)


def _call_raw(method, *arguments, asker=None, session=None, **fields):
    """car-adv's answer as it came (`{"ok"}`, `{"refused"}`, ...)."""
    asker = asker or _Asker()
    number = PIPE.session(asker)
    found = PIPE.request(session or number, "p4b4", method=method, asker=number,
                         args=[plain(each) for each in arguments], **fields)
    return found


def _call(method, *arguments, asker=None, session=None, **fields):
    asker = asker or _Asker()
    return _said(_call_raw(method, *arguments, asker=asker, session=session, **fields), asker)


# ------------------------------------------------------------------ courier.address

def checked_url(url) -> str:
    return _call("address.url", url if isinstance(url, str) else None)


def checked_smtp(blob) -> dict:
    if isinstance(blob, dict) and all(isinstance(key, str) for key in blob):
        blob = {key: _primitive(value) for key, value in blob.items()}
    else:
        blob = None
    return dict(_call("address.smtp", blob))


def checked_token(token, *, shape=None) -> str:
    address = _module("address")
    if shape is None:
        named = None
    elif shape is address.TELEGRAM_TOKEN:
        named = "telegram_token"
    elif shape is address.TELEGRAM_CHAT:
        named = "telegram_chat"
    else:                          # a shape of the test's own: a pattern car-adv's closed shapes cannot hold
        return _reference("address", "checked_token")(token, shape=shape)
    return _call("address.token", token if isinstance(token, str) else None, named)


def checked_mailbox(address) -> str:
    return _call("address.mailbox", address if isinstance(address, str) else None)


def host_problem(host):
    return _call("address.host", host if isinstance(host, str) else None)


# ------------------------------------------------------------------ courier.http

_UNSET = object()


def _default(name, key):
    return (_reference("http", name).__kwdefaults__ or {})[key]


def _replaced_check() -> bool:
    found = getattr(_module("http"), "checked_url", None)
    return found is not checked_url and found is not _reference("address", "checked_url")


def _request(method, url, body, headers, verb, timeout, opener, most):
    asker = _Asker(opener)
    return _call(method, asker=asker, url=url if isinstance(url, str) else None,
                 body=None if body is None else ({"bytes": list(body)} if type(body) is bytes else {"other": True}),
                 headers=[[str(name), str(value)] for name, value in dict(headers or {}).items()],
                 verb=verb, timeout=timeout, most=most, opener=opener is not None,
                 check_replaced=_replaced_check())


def request(url, body=None, headers=None, *, method="POST", timeout=_UNSET, opener=None, most=_UNSET) -> bytes:
    timeout = _default("request", "timeout") if timeout is _UNSET else timeout
    most = _default("request", "most") if most is _UNSET else most
    return bytes(_request("http.request", url, body, headers, method, timeout, opener, most)["bytes"])


def post(url, body, headers, *, timeout=_UNSET, opener=None) -> str:
    timeout = _default("post", "timeout") if timeout is _UNSET else timeout
    if body is None:               # no body: car-adv's `post` carries one, so its `request` (POST) is asked, as the reference's
        _request("http.request", url, None, headers, "POST", timeout, opener, _default("request", "most"))
        return "2xx"
    return _request("http.post", url, body, headers, "POST", timeout, opener, _default("request", "most"))


def get(url, *, timeout=_UNSET, opener=None, headers=None, most=_UNSET) -> bytes:
    timeout = _default("get", "timeout") if timeout is _UNSET else timeout
    most = _default("get", "most") if most is _UNSET else most
    return bytes(_request("http.get", url, None, headers, "GET", timeout, opener, most)["bytes"])


# ------------------------------------------------------------------ courier.channels

def mail(settings, event, text, *, smtp=None) -> str:
    """car-adv's `channels::mail` over an asked wire (advserve `AskedWire`): its time in all the test's MAIL_SECONDS,
    STARTTLS the test's context (a stand-in that is no `ssl.SSLContext` wraps without TLS). A test's own smtplib stand-in
    (`smtp=`) drives smtplib's objects, which car-adv's SMTP session is not: the reference's own mail."""
    if smtp is not None:
        return _reference("channels", "mail")(settings, event, text, smtp=smtp)
    import ssl
    made = _module("http").context()
    return _call("channels.mail", settings, str(event), text, whole=_module("channels").MAIL_SECONDS,
                 plain=not isinstance(made, ssl.SSLContext))


# ------------------------------------------------------------------ courier.launch, asked (the world car-adv's starts ask)

def _launch_seam(runtime, capability, code, kind, now, extra):
    """car-adv's `launch::start` / `start_due` ask here (advserve `launch_world`): the test's patch of `launch.start` /
    `launch.start_due` is called with the runtime's paths, as the reference's caller calls it; unpatched, nothing is
    started - the reference's own would start a courier process on this PC. A raise of the patch is a start that did
    not happen."""
    from . import worlds
    launch = sys.modules.get(_PACKAGE + "launch")
    patched = worlds._patched(launch, kind) if launch is not None else None
    if patched is None:
        return {"started": False}
    try:
        found = patched(runtime.paths, *extra) if kind == "start" else patched(runtime.paths, now, *extra)
    except Exception:              # noqa: BLE001
        return {"started": False}
    return {"started": bool(found)}


# ------------------------------------------------------------------ courier.feed (the status feed)

def _state_session(state):
    found = getattr(state, "_session", None)
    return found if isinstance(found, int) and found else None


def _feed_found(found):
    from codex_auto_resume_advanced.vocabulary import FeedWord
    return FeedWord(found[0]), FeedWord(found[1]), found[2]


def _feed_said(found):
    if isinstance(found, dict) and found.get("raised") == "RecursionError":
        raise RecursionError("maximum recursion depth exceeded")
    return _said(found)


def feed_parse(raw) -> tuple:
    found = _feed_said(_call_raw("feed.parse", {"bytes": list(raw)} if isinstance(raw, bytes) else None))
    return _feed_found(found)


def feed_unreached(row) -> bool:
    return bool(_call("feed.unreached", row if isinstance(row, dict) else None))


def feed_save(state, found, now) -> None:
    session = _state_session(state)
    if session is None:
        return _reference("feed", "save")(state, found, now)
    _call("feed.save", [str(each) for each in found[:2]] + [found[2]], now, session=session)


def feed_touch(state, now) -> None:
    session = _state_session(state)
    if session is None:
        return _reference("feed", "touch")(state, now)
    _call("feed.touch", now, session=session)


def feed_read(state):
    session = _state_session(state)
    if session is None:
        return _reference("feed", "read")(state)
    found = _call("feed.read", session=session)
    return dict(found) if isinstance(found, dict) else found


def feed_refresh(runtime, *, opener=None, now=None):
    from .runtime import Runtime
    if not isinstance(runtime, Runtime):
        return _reference("feed", "refresh")(runtime, opener=opener, now=now)
    found = _feed_said(_call_raw("feed.refresh", session=runtime._session, asker=_Asker(opener),
                                 opener=opener is not None, now=now))
    return None if found is None else _feed_found(found)


def _feed_launch_seam(runtime, capability, code, now):
    """The status feed's `_launch(paths, now)` (advserve worlds.rs `feed_launch`): the code's `_launch` the test set,
    else `launch.start_due(paths, now, "--feed")` as the test patched it - unpatched, nothing is started."""
    launch = (code.__dict__.get("_launch") if code is not None else None)
    if callable(launch):
        launch(runtime.paths, now)
        return True
    return _launch_seam(runtime, capability, code, "start_due", now, ["--feed"])["started"]


def _register():
    from . import worlds
    worlds.SEAMS.setdefault("p4b4_launch", _launch_seam)
    worlds.SEAMS.setdefault("p4b4_feed_launch", _feed_launch_seam)


_register()
