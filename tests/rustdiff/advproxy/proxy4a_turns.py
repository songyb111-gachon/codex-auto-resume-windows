"""Seat proxy4a2: `codex.turns` forwarded - a test's `Turns(home)` reads the test's own Codex home with car-adv's
`codex::turns::Turns` (advserve op `proxy4a.turns.*`, one call per read; nothing is kept between them, as the
reference keeps nothing but the home), and `booted_of(paths)` is car-adv's read of the watcher's heartbeat in the
test's state folder; `codex.lineage.Lineage(home)` the same way (`children`).

What crosses back: a `Turn` is the reference's NamedTuple (its fields car-adv's), a refusal the reference's own
`TurnsUnavailable` with car-adv's static reason, any other raise its class by name. A home this would read is the
test's: the real Codex home of this PC is refused before anything is read (the reference reads whatever it is
handed; no test hands it the real one).
"""
from __future__ import annotations

import os
from pathlib import Path
import sys

from .pipe import PIPE, plain


def _reference():
    return sys.modules["codex_auto_resume_advanced.codex.turns"]


def _home_of(home) -> str:
    text = os.fspath(home)
    real = Path(os.path.expanduser("~")) / ".codex"
    try:
        if Path(text).resolve() == real.resolve():
            raise PermissionError("advproxy: the real Codex home of this PC is never read")
    except OSError:
        pass
    return text


def _op(name, *arguments):
    found = PIPE.request(0, "op", op="proxy4a.turns." + name, args=[plain(each) for each in arguments])
    if isinstance(found, dict) and "unavailable" in found:
        raise _reference().TurnsUnavailable(found["unavailable"])
    return found


def _turn(found):
    if found is None:
        return None
    return _reference().Turn(found["turn_id"], found["status"], bool(found["errored"]), found["completed_at"],
                             bool(found["final_agent"]), found["ordinal"], {key: count for key, count in found["kinds"]},
                             found["started_at"])


class Turns:
    """`Turns(home)`: the turn history of the Codex home `home`, car-adv's."""

    def __init__(self, home):
        self.home = home

    def _call(self, name, *arguments):
        return _op(name, _home_of(self.home), *arguments)

    def latest(self, thread_id):
        return _turn(self._call("latest", thread_id))

    def turn_code(self, thread_id, turn_id):
        return self._call("turn_code", thread_id, turn_id)

    def status(self, thread_id, turn_id):
        return self._call("status", thread_id, turn_id)

    def recent(self, since) -> list:
        return list(self._call("recent", int(since)))

    def running(self, booted=None) -> list:
        return list(self._call("running", booted))

    def between(self, thread_id, after, before) -> int:
        if type(after) is not int or type(before) is not int:
            raise _reference().TurnsUnavailable("not a conversation")
        return self._call("between", thread_id, after, before)

    def plan_statuses(self, thread_id):
        found = self._call("plan_statuses", thread_id)
        return None if found is None else tuple(found)


def booted_of(paths):
    """`booted_of(paths)`: car-adv's read of `store.watcher_status()`'s booted_at in `paths.state_dir`; None where it
    cannot be read (a `paths` with no state folder among them, as the reference's `except Exception`)."""
    try:
        folder = os.fspath(paths.state_dir)
    except Exception:
        return None
    return PIPE.request(0, "op", op="proxy4a.turns.booted_of", args=[folder])


class Lineage:
    """`codex.lineage.Lineage(home)`: the spawn edges and the children's latest turns of the test's Codex home,
    car-adv's (op proxy4a.turns.children); each child the reference's `Child`."""

    def __init__(self, home):
        self.home = home

    def children(self, parent) -> list:
        child = sys.modules["codex_auto_resume_advanced.codex.lineage"].Child
        found = _op("children", _home_of(self.home), parent)
        return [child(each["thread_id"], each["turn_id"], each["status"], each["category"]) for each in found]


# ------------------------------------------------------------------ codex.inuse: what the watcher told, told to both

def _inuse_reference(name):
    return getattr(sys.modules["codex_auto_resume_advanced.codex.inuse"], name).__advproxy_reference__


def inuse_tell(paths, codex_exe, codex_home) -> None:
    """`inuse.tell(paths, codex_exe, codex_home)` (the plug's `codex`): the reference's registry, which the asked worlds'
    seams read (worlds.py `home`, `backend`), and car-adv's own, which the codes made bare read (`inuse::told`)."""
    _inuse_reference("tell")(paths, codex_exe, codex_home)
    PIPE.request(0, "op", op="proxy4a.inuse.tell", args=[os.fspath(paths.home), os.fspath(codex_exe),
                                                        os.fspath(codex_home)])


def inuse_forget(paths) -> None:
    """`inuse.forget(paths)` (a test's cleanup): forgotten in both registries."""
    _inuse_reference("forget")(paths)
    PIPE.request(0, "op", op="proxy4a.inuse.forget", args=[os.fspath(paths.home)])
