"""Seat proxy5i: the reset credit's hooks a test calls on the runtime's code, and the early reset's probe a test sets.

* `SAID`: reset_credit's P7 `schedule(record, due)` as a test calls it on `runtime._code_of(...)` - car-adv's code's
  (advserve `code_call`, ops_proxy5i.rs), its answer said as the reference's (DEFER, Alternative.EARLY).
* `EarlyReset(paths)`: proxy4a's forwarder, and what a test sets on the probe it reads back (`probe_at`, `released`,
  `reached`, `first_available_at`, `lifted_at`) set on car-adv's code (advserve `proxy4a` "set").
"""
from __future__ import annotations

from .pipe import PIPE, plain
from .proxy4a_codes import ATTRIBUTES, EarlyReset as _EarlyReset

SAID = {"reset_credit": ("schedule",)}


class EarlyReset(_EarlyReset):
    def __setattr__(self, name, value):
        if name in ATTRIBUTES.get(type(self).CAPABILITY, ()) and "_session" in self.__dict__:
            PIPE.request(self.__dict__["_session"], "proxy4a", method="set", name=name, value=plain(value))
            return
        object.__setattr__(self, name, value)
