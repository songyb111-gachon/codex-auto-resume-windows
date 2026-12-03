"""Seat proxy4a's pure module functions: answers car-adv decides, reached through advserve's `op` (examples/advserve
ops_proxy4a.rs `op`), each with the reference's signature and its answer given back its Python shape.

    engine.anchor    encode_time, decode_time, clock_text, after_reset_on, reset_due, judge, signed_in, tokens_of,
                     midnight (the local clock: this PC's, as the reference's `time.localtime`)
    codex.protocol   methods_for, methods_for_capability
    engine.resetmessage  handed
    engine.chat      paused_by_stop
    engine.keepgoing allowed (seat proxy4a2)
    engine.analytics pace (seat proxy4a2)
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
    # seat proxy5d: the row is the test's table as it stands (`patch.dict(protocol.MEASUREMENT_METHODS, ...)`), read as
    # the reference reads it (`MEASUREMENT_METHODS[Measurement(measurement)]`); the rule car-adv's (advserve p5d)
    import sys
    from codex_auto_resume_advanced.vocabulary import Measurement
    row = sys.modules["codex_auto_resume_advanced.codex.protocol"].MEASUREMENT_METHODS[Measurement(measurement)]
    from .pipe import PIPE
    return frozenset(PIPE.request(0, "p5d", method="protocol.methods_for_declared",
                                  args=[[each for each in row if isinstance(each, str)]])["ok"])


def protocol_methods_for_capability(capability) -> frozenset:
    # seat proxy5d: the row is the test's table as it stands (`patch.dict(protocol.CAPABILITY_METHODS, ...)`), the rule
    # car-adv's (`protocol::methods_for_row`, advserve p5d); what cannot be hashed raises as `.get` does
    import sys
    table = sys.modules["codex_auto_resume_advanced.codex.protocol"].CAPABILITY_METHODS
    row = table.get(capability, ())
    from .pipe import PIPE
    return frozenset(PIPE.request(0, "p5d", method="protocol.methods_for_row",
                                  args=[[each for each in row if isinstance(each, str)]])["ok"])


# ------------------------------------------------------------------ engine.resetmessage, engine.chat

def resetmessage_handed(rule):
    return _op("resetmessage.handed", rule)


def chat_paused_by_stop(row, stops) -> bool:
    return bool(_op("chat.paused_by_stop", row, list(stops)))


# ------------------------------------------------------------------ engine.keepgoing, engine.analytics (seat proxy4a2)

def keepgoing_allowed(count, measured):
    """`keepgoing.allowed(count, measured)`: car-adv's (op); `min(count, UNMEASURED_COUNT)` as Python compares."""
    return _op("keepgoing.allowed", count, bool(measured))


def analytics_pace(samples, row, now) -> dict:
    """`analytics.pace(samples, row, now)`: car-adv's (op); the samples cross as a list."""
    return dict(_op("analytics.pace", list(samples), row, now))


# ------------------------------------------------------------------ engine.wrapwords (seat proxy4a2)

class WordingError(ValueError):
    """`wrapwords.WordingError`, as the reference's: why a Custom wording is refused, one closed word (`code`)."""

    def __init__(self, code):
        super().__init__(code)
        self.code = code


def _catalogs():
    """The directory and the current locale of `statement.CATALOGS` as it stands at the call (catalogs.py's, car-adv's);
    a test's own catalogs in its place are not forwarded."""
    import sys
    from .catalogs import Catalogs
    found = sys.modules["codex_auto_resume_advanced.statement"].CATALOGS
    if not isinstance(found, Catalogs):
        raise TypeError("advproxy: wrapwords over catalogs of the test's own are not forwarded")
    return list(found._where())


def wrapwords_check_custom(text) -> str:
    found = _op("wrapwords.check_custom", text)
    if "error" in found:
        raise WordingError(found["error"])
    return found["text"]


def wrapwords_window_words(minutes, locale):
    return _op("wrapwords.window_words", *_catalogs(), minutes, locale)


def wrapwords_reset_words(reset_at, minutes, locale):
    return _op("wrapwords.reset_words", *_catalogs(), reset_at, minutes, locale)


def wrapwords_render(*, style, minutes, used, stop_at, locale, reset_at=None, include_reset=False, custom=None):
    return _op("wrapwords.render", *_catalogs(), {"style": style, "minutes": minutes, "used": used, "stop_at": stop_at,
                                                  "locale": locale, "reset_at": reset_at,
                                                  "include_reset": bool(include_reset), "custom": custom})


# ------------------------------------------------------------------ engine.usage (seat proxy4a2)

def usage_acting(options) -> frozenset:
    """`usage.acting(options)`: the windows a person lets a capability act on, car-adv's (op)."""
    return frozenset(_op("usage.acting", options))
