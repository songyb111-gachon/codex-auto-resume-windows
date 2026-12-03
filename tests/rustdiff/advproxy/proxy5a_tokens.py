"""Seat proxy5a: `codex.tokens` forwarded - usage_analytics' rollout reader, car-adv's `codex::tokens` (advserve call
`p5a`, ops_proxy5a.rs `tokens.*`): `rollouts(homes, now)`, `read(rollout, known, budget, local=)`, `unchanged`,
`file_key` over the test's own Codex home.

What crosses back: a `Rollout` and a `Read` are the reference's NamedTuples (their fields car-adv's), a raise its class
by name. `read`'s `local` - the test's clock (`time.gmtime`, a zone nine hours east) - is asked back at each event's
day, never this PC's own zone unless the test hands `time.localtime`; the module's FILE_BYTES as the test has it
patched (`mock.patch.object(tokens, "FILE_BYTES", ...)`) is car-adv's cap for that call (car-adv test seam
`tokens::set_file_bytes`). A home this would read is the test's: this PC's own Codex home is refused before anything
is read.
"""
from __future__ import annotations

import os
from pathlib import Path
import sys
import time

from .pipe import PIPE, plain
from .proxy4a_turns import _home_of

# The reference's own defaults, bound where its functions are defined (`keep_days=KEEP_DAYS`, `local=time.localtime`):
# a test's patch of the module's constant does not move them there either.
KEEP_DAYS = 90


def _reference():
    return sys.modules["codex_auto_resume_advanced.codex.tokens"]


class _Asked:
    """The one call's session: car-adv asks `local(seconds)` of it while `read` runs."""

    def __init__(self, local):
        self.local = local
        self._session = PIPE.session(self)

    def raised(self, reply):
        from .runtime import _Session
        return _Session.raised(self, reply)

    def answer(self, line):
        if line.get("ask") != "local":
            raise LookupError(line.get("ask"))
        found = self.local(line["seconds"])
        return [found.tm_year, found.tm_mon, found.tm_mday, found.tm_hour, found.tm_min, found.tm_sec, found.tm_wday]


def _rollout_out(found):
    home, path, key, size, changed = found
    return _reference().Rollout(Path(home), Path(path), key, size, changed)


def _rollout_in(rollout):
    return [os.fspath(rollout.home), os.fspath(rollout.path), rollout.key, rollout.size, rollout.changed_ns]


def _call(method, *arguments, local=None, **fields):
    asked = _Asked(local)
    return PIPE.request(asked._session, "p5a", method="tokens." + method, args=list(arguments), **fields)


def file_key(path) -> str:
    return _call("file_key", os.fspath(path))


def rollouts(homes, now, *, keep_days=KEEP_DAYS) -> list:
    found = _call("rollouts", [_home_of(home) for home in homes], plain(now), plain(keep_days))
    return [_rollout_out(each) for each in found]


def unchanged(rollout, known) -> bool:
    return bool(_call("unchanged", _rollout_in(rollout), plain(known)))


def read(rollout, known, budget, *, local=time.localtime):
    found = _call("read", _rollout_in(rollout), plain(known), plain(budget), local=local,
                  file_bytes=plain(_reference().FILE_BYTES))
    key, thread, size, offset, changed, days, project, outcome, consumed = found
    return _reference().Read(key, thread, size, offset, changed, {day: list(numbers) for day, numbers in days},
                             project, outcome, consumed)
