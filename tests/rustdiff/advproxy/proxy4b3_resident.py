"""`courier.resident.Roles` as car-adv's (seat proxy4b3, advserve `p4b3` calls `resident.roles` / `resident.follow`,
examples/advserve/ops_proxy4b3.rs): car-adv's `courier::resident::Roles` over the runtime's session, the test's server
factory asked back here (each server it makes kept here, its `close` and `addresses` asked), the test's `_clock` read
for each `follow`, and a test's patch of `runtime.states` with a raise standing for that `follow`.

Withheld: a Roles a test hands no server is refused every server (the advanced proxy binds no port of this PC for it);
a test's poller is not run (it would run on car-adv's own thread, where nothing can be asked) - NotImplementedError.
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
