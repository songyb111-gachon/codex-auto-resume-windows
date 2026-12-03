"""`codex.headless.Follower._restore` as car-adv's (seat proxy5d2, advserve `p5d2` call `headless.restore`,
examples/advserve/ops_proxy5d2.rs): MF's route 2 - the conversation's own model put back with thread/settings/update and
read back on a plain thread/resume - car-adv's `codex::headless::restore`, every call of the test's session asked back
here (a raise of it is the session's own, which the rule reads as not restored).

`Follower` itself is proxy5a's forwarder (proxy5a_headless.py): this is its static method, which that class takes as
    _restore = staticmethod(proxy5d2_headless.restore)
at Integration 15 (test_advanced_stage4_routes' RestoreTests call `headless.Follower._restore(session, thread, model)`).
A model that is not text is the reference's own rule (car-adv's reads a model as text).
"""
from __future__ import annotations

import sys

from .pipe import PIPE, plain

MODULE = "codex_auto_resume_advanced.codex.headless"


class _SessionAsker:
    """The test's session, asked by car-adv: `call(method, params)` and what it answered or raised."""

    def __init__(self, session):
        self.session = session

    def answer(self, line):
        try:
            value = self.session.call(line["method"], line.get("params"))
        except BaseException as error:     # noqa: BLE001 - the session's raise, said to car-adv by class
            return {"raised": type(error).__name__}
        return {"value": plain(value)}


def _reference_restore(session, thread_id, model):
    follower = getattr(sys.modules[MODULE], "Follower")
    own = getattr(follower, "__advproxy_reference__", None) or follower
    return own._restore(session, thread_id, model)


def restore(session, thread_id, model) -> bool:
    if not isinstance(model, str):
        return _reference_restore(session, thread_id, model)
    asker = _SessionAsker(session)
    number = PIPE.session(asker)
    found = PIPE.request(number, "p5d2", method="headless.restore", asker=number, thread=plain(thread_id), model=model)
    del asker
    return bool(found)
