"""Seat proxy5a: `engine.usage.UsageMeter` a test makes itself (`usage.UsageMeter(paths)`, `UsageMeter(paths,
app_running=...)`) is car-adv's (advserve call `p5a`, ops_proxy5a.rs `meter.*`), one per instance, by its session -
and `codex.inuse`'s `saw` / `elsewhere`, which that meter's look writes and core's plug reads.

* Its world is the runtime's usage_meter world (worlds.py SEAMS, advserve worlds.rs `usage_world`), asked of this
  object: `inuse.backend(paths)` as the test patched it (a fake Backend, or a raise), its Session (`protocol.Session`
  as patched, or the meter's own `session=`), the test's `app_running`. A test's patch of the class's `_read`
  (`patch.object(usage.UsageMeter, "_read", side_effect=...)`) is asked where car-adv opens its session.
* `bind(scoped)`: every read of the test's own Scoped asked back by name (car-adv state::standin) - `now`, `count`,
  `options`, `armed`, and the meter's handle: `meter.on`, `meter.rows`, `meter.save`, `meter.mark`.
* `UsageMeter._running(meter)` called on an object of the test's own (a SimpleNamespace with `paths` and
  `_app_running`): a meter of car-adv's made for it, asked once.
* `inuse.saw(paths, backend)` writes both registries (the reference's and car-adv's, as `tell`); `elsewhere(paths)`
  reads car-adv's, which car-adv's own looks write.
"""
from __future__ import annotations

import os
import sys

from .pipe import PIPE, plain


def _usage():
    return sys.modules["codex_auto_resume_advanced.engine.usage"]


def _home(paths):
    home = getattr(paths, "home", None)
    return None if home is None else os.fspath(home)


class _Errand:
    __slots__ = ("meter", "number")

    def __init__(self, meter, number):
        self.meter, self.number = meter, number

    def run(self, view):
        return PIPE.request(self.meter._pipe, "p5a", method="meter.run", errand=self.number)


class UsageMeter:
    """car-adv's usage_meter code, made for this instance; its Scoped the test's, its world asked here."""

    CAPABILITY = "usage_meter"

    def __init__(self, paths, *, session=None, app_running=None):
        self.paths = paths
        # what the test set or handed, read by the world's seams as the reference's code reads its own
        self._session = session
        self._app_running = app_running
        self._scoped = None
        self._code = {self.CAPABILITY: self}
        self._pipe = PIPE.session(self)
        PIPE.request(self._pipe, "p5a", method="meter.new", home=_home(paths),
                     app_running=app_running is not None)

    def raised(self, reply):
        from .runtime import _Session
        return _Session.raised(self, reply)

    # ---------------------------------------------------------- what car-adv asks back
    def answer(self, line):
        kind = line.get("ask")
        if kind == "standin":
            return self._standin(line["method"], line.get("args") or [])
        if kind == "world":
            if line.get("seam") == "open" and self._read_patched():
                return self._patched_read()
            from . import worlds
            return worlds.answer(self, line)
        if kind == "source":
            if line.get("name") == "language":
                from codex_auto_resume import l10n
                return l10n.current()
            raise LookupError(line.get("name"))
        raise LookupError(kind)

    def _standin(self, method, args):
        scoped = self._scoped
        if method == "meter.mark":
            bucket, minutes, warned = args
            return plain(scoped.meter.mark(bucket, minutes, warned_reset_at=warned))
        found = scoped
        for name in method.split("."):
            found = getattr(found, name)
        return plain(found(*args))

    def _read_patched(self) -> bool:
        return type(self).__dict__.get("_read", _OWN_READ) is not _OWN_READ and isinstance(self, UsageMeter)

    def _patched_read(self):
        """The class's `_read` as the test patched it, where car-adv would open its session: a raise is the session's
        own (what the reference's `look` catches); an answer is not forwarded."""
        from .worlds import _session_error
        try:
            type(self)._read(self)
        except Exception as error:   # noqa: BLE001 - said as the session's own raise, or re-raised
            return _session_error(error)
        raise TypeError("advproxy: a patched UsageMeter._read that answers is not forwarded")

    # ---------------------------------------------------------- the reference's methods
    def _read(self):
        raise TypeError("advproxy: car-adv's meter reads through its own session")

    def bind(self, scoped):
        self._scoped = scoped
        PIPE.request(self._pipe, "p5a", method="meter.bind")

    def look(self):
        return PIPE.request(self._pipe, "p5a", method="meter.look")

    def tick(self, view):
        from codex_auto_resume.domain.plug import DEFER
        found = PIPE.request(self._pipe, "p5a", method="meter.tick")
        if "defer" in found:
            return DEFER
        return _Errand(self, found["errand"])

    def _running(self) -> bool:
        if not isinstance(self, UsageMeter):
            # `UsageMeter._running(meter)` on an object of the test's own: car-adv's meter made for it, asked once
            made = UsageMeter(getattr(self, "paths", None), app_running=getattr(self, "_app_running", None))
            return made._running()
        return bool(PIPE.request(self._pipe, "p5a", method="meter.running"))


_OWN_READ = UsageMeter.__dict__["_read"]


def inuse_saw(paths, backend) -> None:
    """`inuse.saw(paths, backend)`: the reference's registry (its own rule), and car-adv's (`inuse::saw`, the same
    rule over the backend's `codex_exe` and `served_elsewhere`)."""
    inuse_saw.__advproxy_reference__(paths, backend)
    exe = getattr(backend, "codex_exe", None)
    PIPE.request(0, "p5a", method="inuse.saw",
                 args=[_home(paths), None if exe is None else os.fspath(exe),
                       [os.fspath(each) for each in (getattr(backend, "served_elsewhere", None) or ())]])


def inuse_elsewhere(paths) -> frozenset:
    """`inuse.elsewhere(paths)`: car-adv's registry - what car-adv's own looks (the meter's) kept."""
    from pathlib import Path
    if paths is None:
        return frozenset()
    found = PIPE.request(0, "p5a", method="inuse.elsewhere", args=[_home(paths)])
    return frozenset(Path(each) for each in found)
