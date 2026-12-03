"""`courier.resident.Roles` as car-adv's (seat proxy4b3, advserve `p4b3` calls `resident.roles` / `resident.follow`,
examples/advserve/ops_proxy4b3.rs): car-adv's `courier::resident::Roles` over the runtime's session, the test's server
factory asked back here (each server it makes kept here, its `close` and `addresses` asked), the test's `_clock` read
for each `follow`, and a test's patch of `runtime.states` with a raise standing for that `follow`.

A Roles a test hands no server runs car-adv's own (seat proxy5b3; refused before): `api::start_on` on 127.0.0.1 alone,
at the port the test's runtime chose, as the reference's `api.start` binds it - one asked for every network is refused,
nothing beyond this PC's loopback is bound. `roles.server` is the server it runs now: the test's own object, or for
car-adv's an `api.Running` of the reference's class whose `server.server_address` says where it is bound (it is no
handle: car-adv's server is closed by `follow` and `close`, as the reference's is).

Withheld: a test's poller is not run (it would run on car-adv's own thread, where nothing can be asked) -
NotImplementedError.
"""
from __future__ import annotations

import time

from .pipe import PIPE, plain


def _states_raise(runtime) -> bool:
    """Whether the test patched this runtime's `states` to raise (`patch.object(runtime, "states", side_effect=...)`)."""
    found = vars(runtime).get("states")
    effect = getattr(found, "side_effect", None)
    return isinstance(effect, BaseException) or (isinstance(effect, type) and issubclass(effect, BaseException))


class Roles:
    """car-adv's `Roles`, with the reference's constructor and `follow`."""

    def __init__(self, runtime, *, server=None, poller=None):
        if poller is not None:
            raise NotImplementedError("advproxy: a test's poller runs on car-adv's own thread (proxy4b3_resident)")
        self.runtime = runtime
        self._clock = time.monotonic
        self._server_factory = server
        self._made = {}
        self._asker = PIPE.session(self)
        self._roles = PIPE.request(runtime._session, "p4b3", method="resident.roles", asker=self._asker,
                                   server=server is not None)

    @property
    def server(self):
        """What it serves now (seat proxy5b3): the test's server, car-adv's own as an `api.Running` view, or None."""
        found = PIPE.request(self.runtime._session, "p4b3", method="resident.server", roles=self._roles,
                             asker=self._asker)
        if found is None:
            return None
        if "asked" in found:
            return self._made[found["asked"]]
        return own_running(found["port"])

    def follow(self) -> bool:
        return bool(PIPE.request(self.runtime._session, "p4b3", method="resident.follow", roles=self._roles,
                                 asker=self._asker, now=float(self._clock()),
                                 states_raise=_states_raise(self.runtime)))

    # ------------------------------------------------------------ what car-adv asks back
    def answer(self, line):
        name = line["name"]
        try:
            if name == "server":
                made = self._server_factory(self.runtime, line["port"], line["lan"])
                number = len(self._made) + 1
                self._made[number] = made
                return {"value": number}
            found = self._made[line["object"]]
            if name == "close":
                found.close()
                return {"value": None}
            if name == "addresses":
                return {"value": plain(list(getattr(found, "addresses", None) or ()))}
        except Exception as error:     # noqa: BLE001 - the test's raise, said to car-adv by class
            return {"raised": type(error).__name__}
        raise KeyError(name)

    def raised(self, reply):
        return RuntimeError(reply.get("raised"))


class _Bound:
    """`Running.server` of car-adv's own server: where it is bound."""

    def __init__(self, port):
        self.server_address = ("127.0.0.1", port)


def own_running(port):
    """car-adv's own loopback server as the reference's `api.Running` reads (`isinstance`, `.server.server_address`,
    `.port`, `.addresses`), made without its `__init__` (which would start a thread of this process)."""
    import importlib
    api = importlib.import_module("codex_auto_resume_advanced.courier.api")
    made = object.__new__(api.Running)
    made.server, made.thread, made.addresses = _Bound(port), None, []
    return made
