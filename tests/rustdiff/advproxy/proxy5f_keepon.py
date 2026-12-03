"""Seat proxy5f2: Keep on's Send again through the advanced proxy (test_advanced_keep_on).

* `runtime.arming.resender(record, states)` - car-adv's `Arming::resender` (advserve `arming` method `resender`), its
  answer given back as the reference's: (the runtime's definition, where it stands), or None.
* `runtime._send_again(record, states)` - the reference runtime's private P7 answer for an uncertain submission: car-adv's
  own (advserve `runtime` method `send_again`). A test that replaces it on the runtime (`patch.object(runtime,
  "_send_again", side_effect=...)`) has every `ask` say so (`send_again_replaced`): car-adv's `ask` then asks the test's
  function in its own one's place (car-adv test seam `runtime::ask::send_again_replaced`, world seam `p5f2_send_again`),
  as the reference's `ask` calls `self._send_again` - the replacement may call the original back (nested) and change the
  state between.
"""
from __future__ import annotations

from .pipe import PIPE, plain


def resender(arming, record, states):
    """`Arming.resender(record, states)`, car-adv's."""
    from codex_auto_resume_advanced.vocabulary import ArmingState
    found = arming._call("resender", record, states)
    if found is None:
        return None
    capability, state = found
    return arming.registry.get(capability), ArmingState(state)


def send_again(runtime, record, states):
    """`Runtime._send_again(record, states)`, car-adv's own."""
    return runtime._said(PIPE.request(runtime._session, "runtime", method="send_again",
                                      args=[plain(record), plain(states)], kwargs={}, view=None))


def ask_fields(runtime) -> dict:
    """The fields an `ask` carries: `send_again_replaced` while a test has replaced `_send_again` on this runtime."""
    return {"send_again_replaced": True} if "_send_again" in vars(runtime) else {}


def _asked_send_again(runtime, capability, code, record, pairs):
    """World seam `p5f2_send_again`: the test's `_send_again(record, states)`, its answer as the pipe carries it."""
    from codex_auto_resume_advanced.vocabulary import ArmingState
    states = {each: ArmingState(state) for each, state in pairs}
    return plain(runtime._send_again(record, states))


SEAMS = {"p5f2_send_again": _asked_send_again}
