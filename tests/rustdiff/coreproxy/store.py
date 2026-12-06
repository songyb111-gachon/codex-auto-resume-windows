"""Seat coreproxy-store: `codex_auto_resume.store.Store` under CODEX_AR_CORE=rust is a session of car-store's own `Store`
(car-harness coreproxy_store.rs), every method of FORWARDED answered by car-store - the open (migration, refusals, the
integrity check), the records, claims, journal, policy, actions, schedule, watcher, notices and counts.

The class a test builds is a subclass of the reference's (isinstance holds, its name and module are the reference's), made
as the package loads (`__coreproxy_install__`). Its constructor opens the Rust session and nothing of the reference's open
runs; a forwarded method binds its arguments to the reference's signature (a wrong call raises the reference's
TypeError) and then asks car-store alone: what car-store raises is raised as the reference's class, and nothing falls
back to the reference (a hollow forward is the worst outcome, the brief's rule).

What is not forwarded (table.py `waits`) stays the reference's own: the context managers held across a body
(`submission_guard`, the plug's guards), the plug's claim with a Python ledger, and the private helpers a test reaches
into. They run on `_connection`, a plain SQLite connection to the same file made when first read - the test's own reach
into the file, as the test's fixtures make theirs; a test that replaces `_connection` (a crashing connection) changes only
what those helpers meet, never car-store's (ledger.py reports such a test as the proxy's limit, not as held).

The clock: car-store asks back `store.clock()` at each read (`coreproxy.clock`), so a test's clock - given or set on the
store later - is the one car-store reads, at the moment it reads it.
"""
from __future__ import annotations

import builtins
import inspect
from pathlib import Path
import sqlite3
import threading
import time
import weakref

from . import PIPE, Refused

# Every method car-store answers (car-harness store.rs `operate`) that the reference's Store has.
FORWARDED = (
    "schema_version", "readable_from",
    "settings", "set_enabled", "set_observe_only", "thread_enabled", "disabled_threads", "set_thread_enabled",
    "thread_tier", "thread_tiers", "set_thread_tier", "enrol_conversation", "hold_changed", "hold_waiting",
    "register", "claimed_on_thread", "chain_parent", "get", "all_records", "records_in", "home_keys", "cancel_home",
    "pending", "failure_marks", "history", "update",
    "recent_claims", "recent_claim_count", "others_in_flight", "reserve", "reserve_detailed", "record_gates",
    "record_would_send", "release_claim", "correlate", "release_withdrawn",
    "events", "usage_checks_shown",
    "cancel_interruption", "cancel_waiting", "cancel_thread", "restore_budget", "restore_budget_detailed",
    "request_retry_now", "rescan_apply", "hide_history",
    "postpone", "unpostpone", "open_objection_window", "release_hold", "ask_usage_check", "usage_checks_asked",
    "usage_not_checked", "usage_check_taken", "ask_early_check", "early_check_asked", "early_check_taken",
    "usage_checked",
    "heartbeat", "watcher_ended", "watcher_status", "raise_notice", "status_counts", "statistics",
)
# What the reference returns as a tuple or a set, which JSON carries as a list.
TUPLES = {"reserve_detailed", "request_retry_now", "restore_budget_detailed", "postpone", "unpostpone", "release_hold"}
SETS = {"disabled_threads", "home_keys"}
# The claims, whose ledger and carried points cross beside their arguments (_claim_keywords).
CLAIMS = {"reserve", "reserve_detailed"}
OPEN, CALL, CLOSE, DROP = "coreproxy.store.open", "coreproxy.store.call", "coreproxy.store.close", "coreproxy.store.drop"

_SESSIONS = weakref.WeakValueDictionary()
_NEXT = {"session": 0}
_GONE = []
_GONE_LOCK = threading.Lock()


def _clock(session):
    store = _SESSIONS.get(session)
    if store is None:
        raise LookupError("no store for session %r" % session)
    return store.clock()


PIPE.asks["coreproxy.clock"] = _clock


def plain(value):
    """A Python argument as car-store reads it (store.rs `Call`): a tuple, a set or any other iterable as a list."""
    if value is None or isinstance(value, (bool, int, float, str)):
        if hasattr(value, "value") and type(value) not in (bool, int, float, str):   # an enum of text or numbers
            return plain(value.value)
        return value
    if isinstance(value, sqlite3.Row):
        value = dict(value)
    if isinstance(value, dict):
        return {str(key): plain(item) for key, item in value.items()}
    if isinstance(value, (set, frozenset)):
        return sorted((plain(item) for item in value), key=repr)
    if isinstance(value, (bytes, bytearray)):
        return repr(value)
    if hasattr(value, "value") and isinstance(getattr(value, "value"), (str, int)):
        return value.value
    if hasattr(value, "__fspath__"):
        return str(value)
    try:
        return [plain(item) for item in value]
    except TypeError:
        return repr(value)


def _raised(answer, module):
    """The reference's exception for car-store's `{"raised", "message"}`, or None for a value."""
    if not (isinstance(answer, dict) and set(answer) == {"raised", "message"}):
        return None
    name, message = answer["raised"], answer["message"]
    found = getattr(module, name, None) or getattr(builtins, name, None) or getattr(sqlite3, name, None)
    if not (isinstance(found, type) and issubclass(found, BaseException)):
        found = RuntimeError
        message = "%s: %s" % (name, message)
    if found is KeyError and message.startswith("'") and message.endswith("'"):
        return found(message[1:-1])
    return found(message)


def _flush_gone():
    with _GONE_LOCK:
        gone, _GONE[:] = list(_GONE), []
    if gone:
        PIPE.request(DROP, sessions=gone)


def _let_go(session):
    with _GONE_LOCK:
        _GONE.append(session)


def _claim_keywords(kwargs):
    """A claim's `ledger` and `carried`, which JSON cannot carry as they are: `plugged` (`not guard(ledger).null`) and the
    points' words, beside the arguments (coreproxy_store.rs `claim`). car-store asks no ledger - a plugged claim's ledger
    defers (car-store claims.rs) - so only a plug whose `claim_ledger` is the base hook's (DEFER) is forwarded; any other
    is refused here, never decided as if it deferred (table.py `waits`: Store.reserve_detailed's own P11 ledger)."""
    # `guard(ledger).null` as data, no function of the reference's run (reach counts what the proxy runs as the test's)
    from codex_auto_resume.domain.plug import NULL, Guarded, Plug
    kwargs = dict(kwargs)
    ledger = kwargs.pop("ledger", None)
    plug = ledger.plug if isinstance(ledger, Guarded) else ledger
    plug = plug if isinstance(plug, Plug) else NULL
    carried = kwargs.pop("carried", frozenset())
    if plug is not NULL and type(plug).claim_ledger is not Plug.claim_ledger:
        raise Refused("the core proxy does not carry a plug's own claim ledger (P11, %s.claim_ledger): car-store asks "
                      "none" % type(plug).__name__)
    return kwargs, {"plugged": plug is not NULL, "carried": sorted(plain(point) for point in carried)}


def _forwarder(name, reference):
    signature = inspect.signature(reference)

    def forwarded(self, *args, **kwargs):
        signature.bind(self, *args, **kwargs)             # the reference's TypeError for a call it would refuse
        extra = {}
        if name in CLAIMS:
            kwargs, extra = _claim_keywords(kwargs)
        _flush_gone()
        answer = PIPE.request(CALL, session=self._coreproxy_session, method=name, args=plain(list(args)),
                              kwargs=plain(kwargs), **extra)
        error = _raised(answer, self._coreproxy_module)
        if error is not None:
            raise error
        if name in TUPLES and isinstance(answer, list):
            return tuple(answer)
        if name in SETS and isinstance(answer, list):
            return set(answer)
        return answer

    forwarded.__name__ = forwarded.__qualname__ = name
    forwarded.__doc__ = reference.__doc__
    forwarded.__wrapped__ = reference
    forwarded.__coreproxy__ = name
    return forwarded


def _install(reference):
    """The class that replaces the reference's `Store`: its subclass, every FORWARDED method car-store's."""
    import sys
    module = sys.modules[reference.__module__]
    missing = [name for name in FORWARDED if not callable(getattr(reference, name, None))]
    if missing:
        raise AttributeError("the reference's Store has no %s: table.py and FORWARDED are out of step" % missing)
    opening = inspect.signature(reference.__init__)

    def __init__(self, state_dir, *args, **kwargs):
        bound = opening.bind(self, state_dir, *args, **kwargs)
        bound.apply_defaults()
        options = bound.arguments
        self.state_dir = Path(state_dir)
        self.path = self.state_dir / "state.sqlite"
        self.clock = options.get("clock", time.time)
        self.migrated_from = None
        self._record_sql = "SELECT * FROM interruptions"
        self._coreproxy_module = module
        self._coreproxy_raw = None
        _flush_gone()
        _NEXT["session"] += 1
        self._coreproxy_session = session = _NEXT["session"]
        _SESSIONS[session] = self
        answer = PIPE.request(OPEN, session=session, home=str(self.state_dir), migrate=bool(options.get("migrate")),
                              check=bool(options.get("check", True)), clock=True)
        error = _raised(answer, module)
        if error is not None:
            _let_go(session)
            raise error
        self.migrated_from = answer.get("migrated_from")
        weakref.finalize(self, _let_go, session)

    def close(self):
        raw = self.__dict__.get("_coreproxy_raw")
        if raw is not None:
            raw.close()
            self._coreproxy_raw = None
        self.__dict__["_coreproxy_closed"] = True
        PIPE.request(CLOSE, session=self._coreproxy_session)

    def _get_connection(self):
        """A plain connection to the same file for the reference's own helpers (table.py `waits`), made when first read."""
        raw = self.__dict__.get("_coreproxy_raw")
        if raw is None and not self.__dict__.get("_coreproxy_closed"):
            # any thread: the reference's own connection is its opener thread's, and the reference's helpers run where the
            # store was opened; this one is made where it is first read (an engine proxy's ask, a P12 worker)
            raw = sqlite3.connect(self.path, timeout=10, isolation_level=None, check_same_thread=False)
            raw.row_factory = sqlite3.Row
            for pragma in ("PRAGMA trusted_schema=OFF", "PRAGMA foreign_keys=ON", "PRAGMA synchronous=FULL"):
                raw.execute(pragma)
            if raw.execute("PRAGMA user_version").fetchone()[0] > module.SCHEMA_VERSION:
                from codex_auto_resume.store.columns import RECORD_SELECT
                self._record_sql = RECORD_SELECT
            self.__dict__["_coreproxy_raw"] = raw
        return raw

    def _set_connection(self, value):
        self.__dict__["_coreproxy_raw"] = value
        if value is None:
            self.__dict__["_coreproxy_closed"] = True

    def __enter__(self):
        return self

    def __exit__(self, *_args):
        self.close()

    namespace = {"__init__": __init__, "close": close, "__enter__": __enter__, "__exit__": __exit__, "_connection": property(_get_connection, _set_connection),
                 "__module__": reference.__module__, "__qualname__": reference.__qualname__,
                 "__doc__": reference.__doc__, "__coreproxy__": "store"}
    for name in FORWARDED:
        namespace[name] = _forwarder(name, getattr(reference, name))
    return type(reference.__name__, (reference,), namespace)


class Store:
    """The forwarder table.py names: `_install` makes the class from the reference's own (patch() hands it over)."""
    __coreproxy_install__ = staticmethod(_install)
