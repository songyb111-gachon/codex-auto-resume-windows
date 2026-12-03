"""The forwarders of seat proxy5d for `codex.conversation` and `codex.threads`: `Conversation(home).view(thread_id)` and
`Threads(home).own(limit, skip)`, car-adv's (`codex::conversation`, `codex::threads`) through advserve's `p5d` call
(examples/advserve/ops_proxy5d/reads.rs) over the test's own Codex home - one call per read, nothing kept between them.
A refusal is the reference's `TurnsUnavailable`; the real Codex home of this PC is refused before anything is read.
"""
from __future__ import annotations

from pathlib import Path
import sys

from .pipe import PIPE, plain
from .proxy4a_turns import _home_of


def _turns():
    return sys.modules["codex_auto_resume_advanced.codex.turns"]


def _call(method, *arguments):
    found = PIPE.request(0, "p5d", method=method, args=[plain(each) for each in arguments])
    if "unavailable" in found:
        raise _turns().TurnsUnavailable(found["unavailable"])
    if "raised" in found:
        raise RuntimeError(found["raised"])
    return found["ok"]


class Conversation:
    """`Conversation(home)`: the history of the Codex home `home`, as the Chat page reads it - car-adv's."""

    def __init__(self, home):
        self.home = home

    def view(self, thread_id) -> list:
        return list(_call("conversation.view", _home_of(self.home), thread_id))


class Threads:
    """`Threads(home)`: the conversations of the Codex home `home`, as Find a conversation reads them - car-adv's."""

    def __init__(self, home):
        self.home = Path(home)

    def own(self, limit, skip=frozenset()) -> list:
        return [tuple(each) for each in _call("threads.own", _home_of(self.home), limit, sorted(skip))]
