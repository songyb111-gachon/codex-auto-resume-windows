"""The forwarders of seat proxy5d for `codex.ipc`: the Codex Desktop app's pipe channel, car-adv's (`codex::ipc`) through
advserve's `p5d` call (examples/advserve/ops_proxy5d.rs), each with the reference's signature.

    Channel          a test's `ipc.Channel(name)`: car-adv's connection, kept in advserve by this object's session
    server_trusted   car-platform's check of the pipe's server
    stop_turn, start_turn, steer_turn   car-adv's requests, over a Channel above, one opened by the module's `PIPE`,
                     or a channel of the test's own (asked: its `write`, `read`, `close`); the test's gate asked

advserve opens only a scratch pipe of a test's own (`\\\\.\\pipe\\car-test-...`): the Desktop's pipe and any other name
are refused as where no app runs. The module's limits go with each call as the test has them patched; a replaced
`server_trusted` is asked. A failure of `Channel` is the reference's `_Failed` with its Stop word; what the test's own
channel or check raised comes back as the very object where the reference would let it out.
"""
from __future__ import annotations

import sys

from .pipe import PIPE, plain

_MODULE = "codex_auto_resume_advanced.codex.ipc"


def _ipc():
    return sys.modules[_MODULE]


def _tuned() -> dict:
    ipc = _ipc()
    return {"read": ipc.READ_SECONDS, "interrupt": ipc.INTERRUPT_SECONDS, "frames": ipc.FRAMES_LIMIT,
            "frame": ipc.FRAME_LIMIT}


def _trust_asked() -> bool:
    """Whether the test replaced the module's `server_trusted` (the reference reads it at each opening)."""
    return getattr(_ipc(), "server_trusted", None) is not server_trusted


def _failed(word):
    ipc = _ipc()
    return ipc._Failed(ipc.Stop(word))


class _Asks:
    """The test's side of a call: its check, its own channel and its gate, asked; what they raised that the reference
    would let out, kept."""

    def __init__(self, channel=None, gate=None):
        self.channel, self.gate, self.entered, self.permitted, self.kept = channel, gate, None, None, None
        self.trust_raised = False

    def raised(self, reply):
        return RuntimeError("%s: %s" % (reply.get("raised"), reply.get("message") or ""))

    def answer(self, line):
        name = line["name"]
        if name == "trusted":
            try:
                return {"ok": bool(_ipc().server_trusted(line["pid"]))}
            except BaseException as error:     # noqa: BLE001 - the replacement's raise leaves Channel() as it is
                self.kept, self.trust_raised = self.kept or error, True
                return {"raised": type(error).__name__}
        if name == "gate_enter":
            try:
                self.entered = self.gate()
                self.permitted = self.entered.__enter__()
            except BaseException as error:     # noqa: BLE001
                self.entered = None
                return {"raised": type(error).__name__}
            return {"ok": plain(self.permitted)}
        if name == "gate_exit":
            entered, self.entered = self.entered, None
            try:
                if self.permitted is not True:
                    held = _failed("held")
                    entered.__exit__(type(held), held, None)
                else:
                    entered.__exit__(None, None, None)
            except BaseException as error:     # noqa: BLE001
                if self.permitted is not True and isinstance(error, _ipc()._Failed):
                    return {"ok": None}         # the HELD it was handed, let out again: the reference's own raise
                return {"raised": type(error).__name__}
            return {"ok": None}
        return self._channel(name, line)

    def _channel(self, name, line):
        ipc = _ipc()
        try:
            if name == "write":
                self.channel.write(line["message"])
                return {"ok": None}
            if name == "read":
                found = self.channel.read(line["seconds"])
                if not isinstance(found, dict):
                    return {"raised": "AttributeError"}      # `found.get(...)` of what is no dict
                return {"ok": plain(found)}
            self.channel.close()
            return {"ok": None}
        except ipc._Failed as failed:
            return {"failed": str(failed.word)}
        except BaseException as error:     # noqa: BLE001 - the stop's `except Exception`; a close's raise is let out
            if name == "close":
                self.kept = self.kept or error
            return {"raised": type(error).__name__}


def _request(session, method, *arguments, **fields):
    return PIPE.request(session, "p5d", method=method, args=[plain(each) for each in arguments], tuned=_tuned(),
                        **fields)


class Channel:
    """`ipc.Channel(name)`: car-adv's connection to the test's scratch pipe (advserve keeps it by this object's
    session); `write`, `read`, `close` are car-adv's. Refused (the reference's `_Failed(NO_PIPE)`) where the pipe is
    not there or its server not trusted, as the reference."""

    def __init__(self, name=None):
        self._asks = _Asks()
        self._session = PIPE.session(self)
        ipc = _ipc()
        named = ipc.PIPE if name is None else name
        found = _request(self._session, "ipc.open", named if isinstance(named, str) else None,
                         asker=self._session, trust_asked=_trust_asked())
        if self._asks.kept is not None:
            raise self._asks.kept
        if "failed" in found:
            raise _failed(found["failed"])

    def answer(self, line):
        return self._asks.answer(line)

    def raised(self, reply):
        return self._asks.raised(reply)

    def _said(self, found):
        if "ok" in found:
            return found["ok"]
        if "failed" in found:
            raise _failed(found["failed"])
        if found.get("raised") == "RecursionError":
            raise RecursionError("maximum recursion depth exceeded")
        raise OSError(found.get("raised"))

    def write(self, message) -> None:
        self._said(_request(self._session, "ipc.write", message))

    def read(self, seconds=None):
        if seconds is None:
            seconds = Channel.__advproxy_reference__.read.__defaults__[0]
        return self._said(_request(self._session, "ipc.read", seconds))

    def close(self) -> None:
        _request(self._session, "ipc.close")


def server_trusted(pid) -> bool:
    """car-platform's check of the process `pid` (the reference's: a pid that is no positive int is False; ctypes
    hands the DWORD on as its low 32 bits)."""
    if not isinstance(pid, int) or pid <= 0:
        return False
    number = PIPE.session(_Asks())
    return bool(_request(number, "ipc.trusted", pid & 0xFFFFFFFF)["ok"])


def _word(found):
    ipc = _ipc()
    for kind in (ipc.Stop, ipc.Start, ipc.Steer):
        try:
            return kind(found)
        except ValueError:
            continue
    return found


def _turn(kind, thread_id, extra, message, channel, gate):
    asks = _Asks(channel, gate)
    number = PIPE.session(asks)
    if channel is None:
        named = _ipc().PIPE
        spec = {"pipe": named if isinstance(named, str) else None}
    elif isinstance(channel, Channel):
        spec = {"rust": channel._session}
    else:
        spec = {"asked": True}
    found = _request(number, "ipc.turn", thread_id, extra, message, kind=kind, channel=spec, gate=gate is not None,
                     asker=number, trust_asked=_trust_asked())["ok"]
    if asks.trust_raised:
        return _ipc().Stop.BROKEN          # Channel() raised: the reference's `except Exception`
    if asks.kept is not None:
        raise asks.kept                    # the test's own channel's close raised in the reference's `finally`
    return _word(found)


def stop_turn(thread_id, turn_id=None, *, channel=None, gate=None) -> tuple:
    return _turn("stop", thread_id, turn_id, None, channel, gate)


def start_turn(thread_id, text, *, channel=None, gate=None):
    return _turn("start", thread_id, text, None, channel, gate)


def steer_turn(thread_id, text, *, message=None, channel=None, gate=None):
    return _turn("steer", thread_id, text, message, channel, gate)
