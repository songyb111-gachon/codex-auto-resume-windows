"""The forwarder of seat proxy5d for `codex.sessions`: `Origins(home)`, car-adv's (`codex::sessions::Origins`) through
advserve's `p5d` call (examples/advserve/ops_proxy5d/sessions.rs), over the test's own Codex home - one call per read,
nothing kept between them (the reference keeps nothing but the home).

A test's replacement of `Origins._row` on the class (`patch.object(Origins, "_row", ...)`) is asked back at each read
car-adv makes (car-adv `sessions::replace_row`), as the reference's methods call `self._row`. Paths come back as the
reference's `Path`s, a refusal as its `TurnsUnavailable`. The real Codex home of this PC is refused before anything is read
(proxy4a_turns' rule).
"""
from __future__ import annotations

import os
from pathlib import Path
import sys

from .pipe import PIPE, plain
from .proxy4a_turns import _home_of


def _turns():
    return sys.modules["codex_auto_resume_advanced.codex.turns"]


def _path(found):
    return None if found is None else Path(found)


class _Asks:
    """The test's side of one read: its replaced `_row`, asked with the id."""

    def __init__(self, origins):
        self.origins = origins

    def raised(self, reply):
        return RuntimeError("%s: %s" % (reply.get("raised"), reply.get("message") or ""))

    def answer(self, line):
        try:
            found = self.origins._row(line["thread"])
        except _turns().TurnsUnavailable as refused:
            return {"unavailable": str(refused)}
        except BaseException as error:     # noqa: BLE001 - said by class, as the reference lets it out
            return {"raised": type(error).__name__}
        if found is not None and not isinstance(found, dict):
            return {"raised": "AttributeError"}
        return {"ok": plain(found)}


class Origins:
    """`Origins(home)`: the conversations of the Codex home `home`, as MO, MC2, MTOK and MGAVE read them - car-adv's."""

    def __init__(self, home):
        self.home = Path(home)

    def _replaced(self) -> bool:
        return getattr(type(self), "_row", None) is not _OWN_ROW or "_row" in vars(self)

    def _row(self, thread_id):          # the reference's name; car-adv reads its own row unless a test replaced this
        raise NotImplementedError

    def _call(self, name, *arguments):
        asks = _Asks(self)
        number = PIPE.session(asks)
        found = PIPE.request(number, "p5d", method="sessions." + name, asker=number, replaced=self._replaced(),
                             args=[_home_of(self.home)] + [plain(each) for each in arguments])
        if "unavailable" in found:
            raise _turns().TurnsUnavailable(found["unavailable"])
        if "raised" in found:
            raise RuntimeError(found["raised"])
        return found["ok"]

    def rollout(self, thread_id):
        return _path(self._call("rollout", thread_id))

    def find(self, thread_id, names=None):
        listed = None if names is None else [[key, os.fspath(value)] for key, value in names.items()]
        found, how = self._call("find", thread_id, listed)
        return _path(found), how

    def names(self):
        return {key: Path(value) for key, value in self._call("names")}

    def origin(self, thread_id):
        row, first = self._call("origin", thread_id)
        return row, first

    def events_since(self, thread_id, offset):
        kinds, after = self._call("events_since", thread_id, offset)
        return list(kinds), after

    def newest_event(self, thread_id):
        found = self._call("newest_event", thread_id)
        return None if found is None else tuple(found)


_OWN_ROW = Origins._row
