"""Seat proxy5i: Codex's own retry settings (engine.retries) and the settings our own servers start with
(codex.headless' hold), car-adv's (advserve call `p5i`, ops_proxy5i.rs).

* `overrides(attempts)`, `fits(config_read, account_read)`, `in_force(now=None)`: car-adv's `engine::retries`; `in_force`
  reads car-adv's held settings (`codex::headless::retry_settings`) at the reference's clock (`time.monotonic()` where
  the test gives none).
* `RetrySettings(paths, session=, clock=)`: car-adv's code, its world asked of this object as the runtime's code's is
  (worlds.py `session`: the test's opener; `clock`: the test's clock, else `time.monotonic`); `bind(scoped)` hands car-adv
  the test's Scoped, each read of it asked back (car-adv `state::standin`); `tick` car-adv's (DEFER).
* `hold_retry_settings(settings, until)`: car-adv's hold, and the reference module's own beside it (a reference reader
  that is not forwarded reads the same); `retry_settings(now=None)` car-adv's; `live_session(paths)` a factory whose
  `config` is car-adv's (HEADLESS_CONFIG and the settings in force), its session the reference module's `Session` over
  `inuse.backend(paths)` as the test has them - that backend guarded (worlds.py `_default_backend`: never an engine or a
  Codex home outside the run).
"""
from __future__ import annotations

import time

from .pipe import PIPE, plain
from .proxy5a2_goal import _OwnWorld

_LIVE = []


class _Pure:
    """The owner of this seat's module-function requests: car-adv's raise re-raised as the reference's class."""

    def raised(self, reply):
        from .runtime import _Session
        return _Session.raised(self, reply)

    def answer(self, line):
        raise LookupError(line.get("ask"))


_PURE = _Pure()
_PURE_SESSION = PIPE.session(_PURE)


def _request(number, method, **fields):
    return PIPE.request(number or _PURE_SESSION, "p5i", method=method, **fields)


def _home_of(paths):
    home = getattr(paths, "home", None)
    return None if home is None else str(home)


def _pairs(found):
    return tuple(tuple(each) for each in found or ())


def _now(now):
    return time.monotonic() if now is None else now


# ------------------------------------------------------------------ engine.retries

def overrides(attempts) -> tuple:
    return _pairs(_request(0, "retries.overrides", attempts=plain(attempts)))


def fits(config_read, account_read) -> bool:
    return bool(_request(0, "retries.fits", config=plain(config_read), account=plain(account_read)))


def in_force(now=None) -> tuple:
    return _pairs(_request(0, "headless.retry_settings", now=_now(now)))


class RetrySettings(_OwnWorld):
    """car-adv's code of codex_retry_settings, made for this instance."""

    def __init__(self, paths, *, session=None, clock=None):
        self.paths = paths
        self._open = session
        self.clock = clock if clock is not None else time.monotonic
        self._standin = None
        self._number = PIPE.session(self)
        _LIVE.append(self)
        _request(self._number, "retries.new", home=_home_of(paths))

    def answer(self, line):
        if line.get("ask") == "standin":
            return plain(getattr(self._standin, line["method"])(*(line.get("args") or [])))
        return _OwnWorld.answer(self, line)

    def bind(self, scoped):
        self._standin = scoped
        _request(self._number, "retries.bind")

    def tick(self, view):
        from .proxy4a_codes import _said
        return _said(_request(self._number, "retries.tick"))


# ------------------------------------------------------------------ codex.headless' held settings

def _headless_reference():
    import sys
    return sys.modules.get("codex_auto_resume_advanced.codex.headless")


def hold_retry_settings(settings, until) -> None:
    _request(0, "headless.hold", settings=[list(each) for each in settings], until=float(until))
    reference = getattr(hold_retry_settings, "__advproxy_reference__", None)
    if reference is not None:
        reference(settings, until)


def retry_settings(now=None) -> tuple:
    return _pairs(_request(0, "headless.retry_settings", now=_now(now)))


def live_session(paths):
    def factory(capability):
        from types import SimpleNamespace
        from codex_auto_resume_advanced.codex import inuse
        from . import worlds
        config = _pairs(_request(0, "headless.live_config", now=time.monotonic()))
        backend = worlds._default_backend(SimpleNamespace(inuse=inuse), paths)
        return _headless_reference().Session(backend, capability=capability, config=config)
    return factory
