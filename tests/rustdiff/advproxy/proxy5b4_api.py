"""The forwarders of seat proxy5b4: the loopback API and its web view, car-adv's through advserve's `p5b4` call
(examples/advserve/ops_proxy5b4.rs), each with the reference's signature.

    courier.api   Service, start, Gate, client_of, host_allowed, route_of, bind_address   (car_adv::courier::api)
    courier.page  render                                                              (car_adv::courier::page)

**The server.** `start(runtime, port, lan, service=, clock=)` is car-adv's `start_on` on 127.0.0.1 - a start asked to
bind every network is refused (the proxy binds nothing of this PC beyond its loopback; no test asks it) - and each
request is car-adv's from its first byte to its linger. What a request reads is asked of the test's `Service` here:
its Secrets (proxy5b's asked backend; none handed meets the test's patch of `keep.secrets_of`, else an empty one -
never Credential Manager), its `layer` as it stands at the ask (a test sets `service._layer` after the start; the
module's `pending_rows` / `status_document` as patched: proxy5b3_remote's `_LayerAsker`), its clock, the page's
catalog in the process's language, and the module's names a test patched: `DEADLINE`, `client_of`, `host_allowed`,
`hmac.compare_digest` (car-adv `api::Replaced`). car-adv asks them from its request threads; the pump
(proxy5b4_beside) answers them while the test's own thread waits on its socket, from the start to `close`.

A test that has the module's `Server` or `Running` replaced (a stand-in that binds nothing) is handed car-adv's
`bind_address(lan)` and its own classes, as the reference's `start` builds them.
"""
from __future__ import annotations

import importlib
import time
import types
import weakref

from . import proxy5b4_beside
from .pipe import PIPE, plain

_PACKAGE = "codex_auto_resume_advanced."


def _module(name="courier.api"):
    return importlib.import_module(_PACKAGE + name)


def _call(method, *arguments, session=0, **fields):
    return PIPE.request(session, "p5b4", method=method, args=[plain(each) for each in arguments], **fields)


# ------------------------------------------------------------------ the pure rules

def client_of(address) -> str:
    return _call("api.client_of", address if isinstance(address, str) else str(address))


def host_allowed(header, port, lan) -> bool:
    return _call("api.host_allowed", header if isinstance(header, str) else None,
                 port if type(port) is int else None, bool(lan))


def route_of(path):
    return _call("api.route_of", path if isinstance(path, str) else "")


def bind_address(lan) -> str:
    return _call("api.bind_address", bool(lan))


class Gate:
    """car-adv's `Gate`: the wrong tokens counted for each client; `clock` asked at each use."""

    def __init__(self, clock):
        self.clock = clock
        self._number = PIPE.session(self)
        PIPE.request(self._number, "p5b4", method="gate.new", asker=self._number)

    def closed(self, client=None) -> bool:
        return bool(PIPE.request(self._number, "p5b4", method="gate.closed", asker=self._number,
                                 client=_module().LOOPBACK_CLIENT if client is None else str(client)))

    def wrong(self, client=None) -> bool:
        return bool(PIPE.request(self._number, "p5b4", method="gate.wrong", asker=self._number,
                                 client=_module().LOOPBACK_CLIENT if client is None else str(client)))

    @property
    def _clients(self) -> dict:
        """The table as the reference keeps it: client -> [its wrong tokens' times, closed until], oldest first."""
        kept = PIPE.request(self._number, "p5b4", method="gate.kept", asker=self._number)
        return {client: [list(times), until] for client, times, until in kept}

    def answer(self, line):
        if line["name"] == "clock":
            return float(self.clock())
        raise KeyError(line["name"])

    def raised(self, reply):
        return RuntimeError(reply.get("raised"))


# ------------------------------------------------------------------ the service and the server

def _replaced(module, name, forwarder):
    """`module.name` where a test replaced it (something other than this module's forwarder), else None."""
    found = getattr(module, name, None)
    return None if found is forwarder else found


class Service:
    """What a request is answered from, as the reference's constructor takes it; car-adv's server asks it back."""

    def __init__(self, runtime, port, lan, *, layer=None, secrets=None, clock=None):
        self.runtime, self.port, self.lan = runtime, port, bool(lan)
        self._remote = _module("control.remote")
        self._layer = layer
        self._secrets = secrets
        self.clock = clock or time.time

    @property
    def layer(self):
        if self._layer is None:
            self._layer = self._remote.control(self.runtime.paths)
        return self._layer

    def _secrets_now(self):
        from .proxy5b_courier import _secrets_of
        return _secrets_of(self.runtime, self._secrets)

    # ------------------------------------------------------------ what car-adv's request threads ask
    def answer(self, line):
        name = line["name"]
        module = _module()
        if name == "clock":
            return float(self.clock())
        if name == "deadline":
            found = module.DEADLINE
            return {"value": found if isinstance(found, (int, float)) and not isinstance(found, bool) else None}
        if name == "client_of":
            replaced = _replaced(module, "client_of", client_of)
            return {"default": True} if replaced is None else {"value": replaced(line["address"])}
        if name == "host_allowed":
            replaced = _replaced(module, "host_allowed", host_allowed)
            if replaced is None:
                return {"default": True}
            return {"value": bool(replaced(line["header"], line["port"], line["lan"]))}
        if name == "compare":
            found = module.hmac.compare_digest
            if isinstance(found, types.BuiltinFunctionType):
                return {"default": True}
            return {"value": bool(found(bytes(line["given"]), bytes(line["token"])))}
        if name == "page":
            from codex_auto_resume import l10n
            locale = l10n.current()
            return {"catalog": plain(_module("statement").CATALOGS.catalog(locale)), "locale": locale}
        if name.startswith("layer."):
            from .proxy5b3_remote import _LayerAsker
            return _LayerAsker(self.layer).answer(line)
        from .proxy5b_courier import _Asker
        return _Asker(self._secrets_now(), self.runtime).answer(line)

    def raised(self, reply):
        from .proxy5b3_remote import _LayerAsker
        return _LayerAsker(None).raised(reply)


class _Bound:
    """`Running.server` of car-adv's server: where it is bound."""

    def __init__(self, port):
        self.server_address = ("127.0.0.1", port)


class Running:
    """car-adv's server, serving on its own threads until `close`."""

    def __init__(self, port, addresses, held):
        self._port, self.addresses, self._held = port, list(addresses), held
        self.server, self.thread = _Bound(port), None
        self._number = PIPE.session(self)
        weakref.finalize(self, held.close)

    @property
    def port(self) -> int:
        return self._port

    def close(self) -> None:
        try:
            PIPE.request(self._number, "p5b4", method="api.close", running=self._number)
        finally:
            self._held.close()

    def answer(self, line):
        raise KeyError(line["name"])

    def raised(self, reply):
        return RuntimeError(reply.get("raised"))


def _stand_ins(module) -> bool:
    """Whether the test replaced the module's Server or Running with classes of its own (they bind nothing)."""
    for name in ("Server", "Running"):
        found = getattr(module, name, None)
        if not (isinstance(found, type) and found.__module__ == module.__name__ and found.__name__ == name):
            return True
    return False


def start(runtime, port, lan, *, service=None, clock=None):
    module = _module()
    clock = clock or time.time
    service = service or module.Service(runtime, port, lan, clock=clock)
    if _stand_ins(module):
        server = module.Server((module.bind_address(lan), port), service, module.Gate(clock))
        if not port:
            service.port = server.server_address[1]
        running = module.Running(server)
        if lan:
            running.addresses = module.lan_addresses()
        return running
    if not isinstance(service, Service):
        raise TypeError("advproxy: a service of the test's own class is not served")
    held = proxy5b4_beside.Held()
    service_number = PIPE.session(service)
    running = Running.__new__(Running)
    running._number = PIPE.session(running)
    try:
        found = PIPE.request(runtime._session, "p5b4", method="api.start", asker=service_number,
                             running=running._number, port=port if type(port) is int else 0, lan=service.lan,
                             bind_lan=bool(lan))
    except BaseException:
        held.close()
        raise
    running._port, running.addresses, running._held = found["port"], list(found["addresses"]), held
    running.server, running.thread = _Bound(found["port"]), None
    running._service = service
    weakref.finalize(running, held.close)
    if not port:
        service.port = found["port"]
    return running


# ------------------------------------------------------------------ courier.page

def render(catalog, locale="en") -> bytes:
    found = _call("page.render", plain(catalog) if isinstance(catalog, dict) else {}, plain(locale))
    if isinstance(found, dict) and "raised" in found:
        raise UnicodeEncodeError("utf-8", "", 0, 1, "surrogates not allowed")
    return bytes(found)
