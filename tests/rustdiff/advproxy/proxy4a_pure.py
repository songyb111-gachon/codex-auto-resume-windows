"""Seat proxy4a's pure module functions: answers car-adv decides, reached through advserve's `op` (examples/advserve
ops_proxy4a.rs `op`), each with the reference's signature and its answer given back its Python shape.

    engine.anchor    encode_time, decode_time, clock_text, after_reset_on, reset_due, judge, signed_in, tokens_of,
                     midnight (the local clock: this PC's, as the reference's `time.localtime`)
    codex.protocol   methods_for, methods_for_capability
    engine.resetmessage  handed
    engine.chat      paused_by_stop
"""
from __future__ import annotations

from .pipe import PIPE, plain


def _op(name, *arguments):
    return PIPE.request(0, "op", op="proxy4a." + name, args=[plain(each) for each in arguments])


# ------------------------------------------------------------------ engine.anchor

def anchor_encode_time(hour, minute):
    return _op("anchor.encode_time", hour, minute)


def anchor_decode_time(value):
    return _op("anchor.decode_time", value)


def anchor_clock_text(value) -> str:
    return _op("anchor.clock_text", value)


def anchor_after_reset_on(options) -> bool:
    return bool(_op("anchor.after_reset_on", options))


def anchor_reset_due(options, now, seen, done):
    return _op("anchor.reset_due", options, now, seen, done)


def anchor_judge(first, second) -> str:
    return _op("anchor.judge", first, second)


def anchor_signed_in(reply):
    return _op("anchor.signed_in", reply)


def anchor_tokens_of(printed) -> dict:
    return dict(_op("anchor.tokens_of", printed))


def anchor_midnight(now, local=None) -> int:
    if local is not None:
        raise TypeError("advproxy: midnight with a local clock of the test's own is not forwarded")
    return _op("anchor.midnight", now)


# ------------------------------------------------------------------ codex.protocol

def protocol_methods_for(measurement) -> frozenset:
    return frozenset(_op("protocol.methods_for", measurement))


def protocol_methods_for_capability(capability) -> frozenset:
    return frozenset(_op("protocol.methods_for_capability", capability))


# ------------------------------------------------------------------ engine.resetmessage, engine.chat

def resetmessage_handed(rule):
    return _op("resetmessage.handed", rule)


def chat_paused_by_stop(row, stops) -> bool:
    return bool(_op("chat.paused_by_stop", row, list(stops)))
