"""The forwarders of seat proxy5b4 (proxy completion part 5, the REST, fourth sitting): remote control over Telegram,
car-adv's through advserve's `p5b4` call (examples/advserve/ops_proxy5b4.rs), each with the reference's signature.

    courier.telegram  parse, readable, updates, Poller, run      (car_adv::courier::telegram)
    courier.resident  Roles, serve - a test's own poller run     (car_adv::courier::resident)

**The poller.** `Poller(runtime, secrets=, opener=, layer=, clock=, locale=)` a test makes itself is car-adv's, one per
forwarder; every read it makes is asked back here on the test's own thread: the test's Secrets (proxy5b's asked
backend), its opener as `_opener` holds it at the ask (proxy4b4's; a poller handed none reaches no network: its read
fails as one with no answer), core's layer and the module's `pending_rows` / `status_document` as patched
(proxy5b3_remote's `_LayerAsker` over `layer`, which falls back to the reference's `remote.control(paths)` as the
reference's does), its clock, the process's language, and the test's stop (`once(stop)`), looked at after the read.
`run(runtime, stop, **seams)` is car-adv's loop over the poller the module's `Poller` makes now (a test's patch of it
too) and the test's own stop.

**A test's poller in the resident's roles** (`Roles(runtime, poller=...)`, `serve(runtime, poller=...)`): car-adv's
roles decide when the poll runs and when it stops; the test's poller is started here on a thread of this process,
`poller(runtime, stop)` with a `threading.Event` that is set when car-adv's stop is, and car-adv's poll thread ends
when it has ended. Those asks come from car-adv's own thread: the pump (proxy5b4_beside) answers them while the test
waits. `roles.thread` is a view of car-adv's: `is_alive()`, `join(timeout)`.
"""
from __future__ import annotations

import importlib
import threading
import time
import weakref

from . import proxy5b4_beside
from .pipe import PIPE, plain

_PACKAGE = "codex_auto_resume_advanced."


def _module(name):
    return importlib.import_module(_PACKAGE + name)


def _reference(module, name):
    found = getattr(_module(module), name)
    return getattr(found, "__advproxy_reference__", None) or found


def _rust(runtime) -> bool:
    from .runtime import Runtime
    return isinstance(runtime, Runtime)


def _whole(seconds):
    """The reference's waits are whole numbers (IDLE, AFTER_FAILURE, 0): car-adv's f64 said as Python's int."""
    return int(seconds) if isinstance(seconds, float) and seconds.is_integer() else seconds


def _call(method, *arguments, session=0, **fields):
    return PIPE.request(session, "p5b4", method=method, args=[plain(each) for each in arguments], **fields)


# ------------------------------------------------------------------ the pure rules

def parse(text):
    command, alias = _call("telegram.parse", text if isinstance(text, (str, int, float, bool)) or text is None
                           else repr(text) * 0 + "\x00" * 65)
    return command, alias


def _reply(reply):
    return {"bytes": list(reply)} if isinstance(reply, (bytes, bytearray)) else {}


def readable(reply):
    return _call("telegram.readable", _reply(reply))


def updates(reply) -> list:
    return _call("telegram.updates", _reply(reply))


# ------------------------------------------------------------------ the poller

class Poller:
    """car-adv's `Poller`, with the reference's constructor and seams; `once(stop)` its read."""

    def __init__(self, runtime, *, secrets=None, opener=None, layer=None, clock=None, locale=None):
        self.runtime = runtime
        self._remote = _module("control.remote")
        self._secrets = secrets
        self._opener = opener
        self._layer = layer
        self.clock = clock or time.time
        self.locale = locale
        self._stop = None
        self._number = PIPE.session(self)
        from .proxy5b_channels import _catalogs
        directory, language = _catalogs()
        PIPE.request(runtime._session, "p5b4", method="poller.new", asker=self._number,
                     locale=locale if isinstance(locale, str) else None, catalogs=directory, language=language)

    @property
    def secrets(self):
        if self._secrets is None:
            from .proxy5b_courier import _secrets_of
            self._secrets = _secrets_of(self.runtime, None)
        return self._secrets

    @property
    def layer(self):
        if self._layer is None:
            self._layer = self._remote.control(self.runtime.paths)
        return self._layer

    def once(self, stop=None) -> int:
        self._stop = stop
        try:
            return _whole(PIPE.request(self.runtime._session, "p5b4", method="poller.once", asker=self._number,
                                       stop=stop is not None))
        finally:
            self._stop = None

    # ------------------------------------------------------------ what car-adv asks back
    def answer(self, line):
        name = line["name"]
        if name == "open":
            if self._opener is None:
                return {"fault": "timeout"}        # no opener handed: no network here, a read with no answer
            from .proxy4b4_courier import _Asker
            return _Asker(self._opener)._open(line["request"], line["most"])
        if name == "clock":
            return float(self.clock())
        if name == "stop":
            return bool(self._stop is not None and self._stop.is_set())
        if name == "current":
            from codex_auto_resume import l10n
            return l10n.current()
        if name.startswith("layer."):
            from .proxy5b3_remote import _LayerAsker
            return _LayerAsker(self.layer).answer(line)
        from .proxy5b_courier import _Asker
        return _Asker(self.secrets, self.runtime).answer(line)

    def raised(self, reply):
        from .proxy5b3_remote import _LayerAsker
        return _LayerAsker(None).raised(reply)


class _Run:
    """The test's side of `run`: the poller the module's `Poller` makes, its read, the test's stop and its wait."""

    def __init__(self, poller, stop):
        self.poller, self.stop = poller, stop

    def answer(self, line):
        name = line["name"]
        if name == "run.once":
            return float(self.poller.once(self.stop))
        if name == "stop":
            return bool(self.stop.is_set())
        if name == "run.wait":
            self.stop.wait(line["seconds"])
            return None
        raise KeyError(name)

    def raised(self, reply):
        return RuntimeError(reply.get("raised"))


def run(runtime, stop, **seams) -> None:
    poller = _module("courier.telegram").Poller(runtime, **seams)
    asker = _Run(poller, stop)
    number = PIPE.session(asker)
    PIPE.request(number, "p5b4", method="telegram.run", asker=number)


# ------------------------------------------------------------------ a test's poller in the resident's roles

class _Polls:
    """The test's pollers started for car-adv's roles: each on a thread of this process, with its Event."""

    def __init__(self, runtime, poller):
        self.runtime, self.poller, self.running = runtime, poller, {}

    def answer(self, line):
        name = line["name"]
        if name == "poller.start":
            stop = threading.Event()
            made = threading.Thread(target=self.poller, args=(self.runtime, stop), daemon=True, name="telegram")
            number = len(self.running) + 1
            self.running[number] = (made, stop)
            made.start()
            return number
        if name == "poller.stop":
            self.running[line["number"]][1].set()
            return None
        if name == "poller.alive":
            return self.running[line["number"]][0].is_alive()
        return None


class _Thread:
    """`roles.thread`: car-adv's poll thread, as the reference's `threading.Thread` is read."""

    def __init__(self, roles):
        self._roles = roles

    def is_alive(self) -> bool:
        return bool(self._roles._thread_alive())

    def join(self, timeout=None) -> None:
        until = None if timeout is None else time.monotonic() + timeout
        while self._roles._thread_alive():
            if until is not None and time.monotonic() >= until:
                return
            time.sleep(0.01)


def _roles_base():
    from .proxy4b3_resident import Roles as Base
    return Base


class Roles(_roles_base()):
    """car-adv's `Roles` (proxy4b3_resident's), and a test's poller run as the module says."""

    def __init__(self, runtime, *, server=None, poller=None):
        if poller is None:
            super().__init__(runtime, server=server)
            self._polls, self._held = None, None
            return
        self.runtime = runtime
        self._clock = time.monotonic
        self._server_factory = server
        self._made = {}
        self._polls = _Polls(runtime, poller)
        self._held = proxy5b4_beside.Held()
        weakref.finalize(self, self._held.close)
        self._asker = PIPE.session(self)
        self._roles = PIPE.request(runtime._session, "p4b3", method="resident.roles", asker=self._asker,
                                   server=server is not None, poller=True)

    def answer(self, line):
        if self._polls is not None and line["name"].startswith("poller."):
            return self._polls.answer(line)
        return super().answer(line)

    def _thread_alive(self):
        return PIPE.request(self.runtime._session, "p4b3", method="resident.thread", roles=self._roles)

    @property
    def thread(self):
        return None if self._thread_alive() is None else _Thread(self)

    def close(self) -> None:
        PIPE.request(self.runtime._session, "p4b3", method="resident.close", roles=self._roles)
        if self._held is not None:
            self._held.close()


def serve(runtime, *, server=None, poller=None, sleep=None, rounds=None) -> int:
    """car-adv's `serve` (proxy5b3_resident's), a test's poller run as `Roles` runs it."""
    from .proxy5b3_resident import ServeAsker, resident_serve
    if poller is None:
        return resident_serve(runtime, server=server, sleep=sleep, rounds=rounds)
    polls = _Polls(runtime, poller)

    class _Asker(ServeAsker):
        def answer(self, line):
            if line["name"].startswith("poller."):
                return polls.answer(line)
            return super().answer(line)

    asker = _Asker(runtime, server, sleep)
    number = PIPE.session(asker)
    # no pump here: serve is one request, which holds the pipe until it ends - the poll's asks are answered as car-adv
    # waits for its thread (`Roles`' join, advserve's waiter) and as the next request begins
    try:
        return int(PIPE.request(runtime._session, "p4b3", method="resident.serve", asker=number,
                                server=server is not None, poller=True,
                                rounds=rounds if type(rounds) is int else None))
    except Exception:
        if asker.kept is not None:
            raise asker.kept from None      # the test's sleep raised: out of serve, its roles closed
        raise

