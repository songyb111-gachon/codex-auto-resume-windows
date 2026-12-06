"""Seat coreproxy-store: `codex_auto_resume.store.Store` under CODEX_AR_CORE=rust is a session of car-store's own `Store`
(car-harness coreproxy_store.rs), every method of FORWARDED answered by car-store - the open (migration, refusals, the
integrity check), the records, claims, journal, policy, actions, schedule, watcher, notices and counts.

The class a test builds is a subclass of the reference's (isinstance holds, its name and module are the reference's), made
as the package loads (`__coreproxy_install__`). Its constructor opens the Rust session and nothing of the reference's open
runs; a forwarded method binds its arguments to the reference's signature (a wrong call raises the reference's
TypeError) and then asks car-store alone: what car-store raises is raised as the reference's class, and nothing falls
back to the reference (a hollow forward is the worst outcome, the brief's rule).

The guards (`submission_guard`, `errand_guard`, `record_guard`, seat 3a2) are car-store's, held across their body: the
enter is one request, answered from inside car-store's guard with `permitted`; the body's own requests are served there;
the exit is a second request, which commits - or rolls back, where the body raised (`_Guard`). A plug's own claim ledger
(P11) is asked back by its number (`coreproxy.claim_ledger`), handed a connection whose statements run on car-store's
(`_LedgerConnection`).

`LegacyStore` (an older watcher's state) is a session of car-store's `LegacyStore`, every method of LEGACY its; the
module's `downgrade_state`, `downgrade_to_v3` and `downgrade_to_v2` are car-store's `downgrade_state`, stamped with the
reference module's `time.time()` as the test's process reads it.

What is not forwarded (table.py `waits`) stays the reference's own: the private helpers a test reaches into. They run
on `_connection`, a plain SQLite connection to the same file made when first read - the test's own reach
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

from . import PIPE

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
    "reserve_record",
)
# The guards held across a body (`_Guard`): the reference's name, car-store's kind.
GUARDS = {"submission_guard": "submission", "errand_guard": "errand", "record_guard": "record"}
# What the reference returns as a tuple or a set, which JSON carries as a list.
TUPLES = {"reserve_detailed", "request_retry_now", "restore_budget_detailed", "postpone", "unpostpone", "release_hold",
          "reserve_record"}
SETS = {"disabled_threads", "home_keys"}
# The claims, whose ledger and carried points cross beside their arguments (_claim_keywords).
CLAIMS = {"reserve", "reserve_detailed", "reserve_record"}
OPEN, CALL, CLOSE, DROP = "coreproxy.store.open", "coreproxy.store.call", "coreproxy.store.close", "coreproxy.store.drop"
ENTER, EXIT, EXECUTE = "coreproxy.store.guard_enter", "coreproxy.store.guard_exit", "coreproxy.store.ledger_execute"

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

# What car-store asks back by number while a claim or a guard waits: a plug's own ledger, an errand's `held`.
_LEDGERS, _HELD = {}, {}
_NUMBERS = {"next": 0}
_NUMBERS_LOCK = threading.Lock()


def _number() -> int:
    with _NUMBERS_LOCK:
        _NUMBERS["next"] += 1
        return _NUMBERS["next"]


class _Rows:
    """A statement's rows, read out whole, as the reference hands a ledger them (store/ledger.py `_Rows`)."""
    __slots__ = ("_rows",)

    def __init__(self, rows):
        self._rows = list(rows)

    def fetchone(self):
        return self._rows.pop(0) if self._rows else None

    def fetchall(self):
        rows, self._rows = self._rows, []
        return rows

    def __iter__(self):
        return iter(self.fetchall())


class _LedgerConnection:
    """The claim's connection as a ledger is handed it: `execute` alone, run on car-store's connection under car-store's
    authorizer while the claim waits (coreproxy_store.rs `ledger_execute`); over once the ledger has answered."""
    __slots__ = ("_live",)

    def __init__(self, live):
        object.__setattr__(self, "_live", live)

    def __setattr__(self, name, value):
        raise AttributeError("the claim's connection has nothing to set")

    def __delattr__(self, name):
        raise AttributeError("the claim's connection has nothing to delete")

    def execute(self, statement, parameters=()):
        if not self._live:
            raise sqlite3.ProgrammingError("the claim this connection was handed for is over")
        answer = PIPE.request(EXECUTE, statement=statement, parameters=plain(list(parameters)))
        error = _raised(answer, sqlite3)
        if error is not None:
            raise error
        return _Rows(tuple(row) for row in answer)


class LedgerBroke(RuntimeError):
    """The plug's ledger raised (its Guarded counted it): car-store's hook failed, as `claim_ledger_checked` says."""


def _claim_ledger(number, record, now, carried):
    """`coreproxy.claim_ledger`: the plug's own hook, asked as the reference's claim asks it - through the Guarded the claim
    was handed (`claim_ledger_checked`), whose `failures` counts a raise for every holder of it; its word, or DEFER. A
    ledger that raised is raised back (LedgerBroke), car-store's hook failing as the reference's `broke`."""
    from codex_auto_resume.domain.plug import Alternative, Point
    live = [True]
    try:
        answer, broke = _LEDGERS[number].claim_ledger_checked(_LedgerConnection(live), record, now,
                                                              frozenset(Point(word) for word in carried))
    finally:
        live.clear()
    if broke:
        raise LedgerBroke("the plug's claim_ledger raised")
    return answer.value if isinstance(answer, Alternative) else "DEFER"


def _errand_held(number):
    return bool(_HELD[number]())


PIPE.asks["coreproxy.claim_ledger"] = _claim_ledger
PIPE.asks["coreproxy.errand_held"] = _errand_held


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


def _ledger_fields(ledger):
    """A plug as JSON carries it (coreproxy_store.rs `ledger_of`): `plugged` (`not guard(ledger).null`), and `ledger`, the
    number of a plug whose own `claim_ledger` car-store asks back; a plug with the base hook's (DEFER) is asked nothing.
    Returns the fields and the number to let go once car-store is done with it (None)."""
    # `guard(ledger).null` as data, no function of the reference's run (reach counts what the proxy runs as the test's)
    from codex_auto_resume.domain.plug import NULL, Guarded, Plug
    plug = ledger.plug if isinstance(ledger, Guarded) else ledger
    plug = plug if isinstance(plug, Plug) else NULL
    fields = {"plugged": plug is not NULL}
    if plug is NULL or type(plug).claim_ledger is Plug.claim_ledger:
        return fields, None
    number = _number()
    # the claim's own Guarded (the engine's: its `failures` is the one the reference's claim adds to), as `guard` keeps it
    _LEDGERS[number] = ledger if isinstance(ledger, Guarded) else Guarded(plug)
    fields["ledger"] = number
    return fields, number


def _claim_keywords(kwargs):
    """A claim's `ledger` and `carried`, which JSON cannot carry as they are: `_ledger_fields` and the points' words,
    beside the arguments (coreproxy_store.rs `claim`)."""
    kwargs = dict(kwargs)
    fields, number = _ledger_fields(kwargs.pop("ledger", None))
    fields["carried"] = sorted(plain(point) for point in kwargs.pop("carried", frozenset()))
    return kwargs, fields, number


class _Guard:
    """One of car-store's guards, held across a `with` body as the reference's transaction is: the enter asks car-store
    to begin it (`permitted`, read under its write lock); the exit ends it - committed, or rolled back where the body
    raised. Entered once, as the reference's context manager is."""

    def __init__(self, store, kind, fields, ledger=None, held=None):
        self.store, self.kind, self.fields = store, kind, fields
        self.ledger, self.held, self.number = ledger, held, None

    def __enter__(self):
        if self.number is not None:
            raise RuntimeError("generator didn't yield")
        self.number = number = _number()
        fields = dict(self.fields)
        if self.held is not None:
            _HELD[number] = self.held
            fields["held"] = True
        if self.kind == "record":
            ledger_fields, self.ledger = _ledger_fields(self.ledger)
            fields.update(ledger_fields)
        with PIPE.lock:
            _flush_gone()
            try:
                answer = PIPE.request(ENTER, session=self.store._coreproxy_session, kind=self.kind, guard=number,
                                      method=self.kind + "_guard", **fields)
            except BaseException:
                self._forget()
                raise
            error = _raised(answer, self.store._coreproxy_module)
            if error is not None:
                self._forget()
                raise error
            PIPE.hold()
        return answer

    def __exit__(self, exc_type, exc, traceback):
        try:
            answer = PIPE.request(EXIT, guard=self.number, raised=exc_type is not None)
        finally:
            PIPE.let_go()
            self._forget()
        error = _raised(answer, self.store._coreproxy_module)
        if error is not None and exc_type is None:
            raise error
        return False

    def _forget(self):
        _HELD.pop(self.number, None)
        if isinstance(self.ledger, int):
            _LEDGERS.pop(self.ledger, None)


def _guard(name, reference):
    """`submission_guard(interruption_id)`, `errand_guard(*, held=None)`, `record_guard(record, ledger, now)`."""
    signature = inspect.signature(reference)
    kind = GUARDS[name]

    def guarded(self, *args, **kwargs):
        bound = signature.bind(self, *args, **kwargs)
        bound.apply_defaults()
        given = dict(bound.arguments)
        given.pop("self", None)
        if kind == "errand":
            return _Guard(self, kind, {}, held=given.get("held"))
        if kind == "record":
            return _Guard(self, kind, {"args": plain([given["record"], None, given["now"]])}, ledger=given["ledger"])
        return _Guard(self, kind, {"args": plain([given["interruption_id"]])})

    guarded.__name__ = guarded.__qualname__ = name
    guarded.__doc__ = reference.__doc__
    guarded.__wrapped__ = reference
    guarded.__coreproxy__ = name
    return guarded


def _forwarder(name, reference):
    signature = inspect.signature(reference)

    def forwarded(self, *args, **kwargs):
        signature.bind(self, *args, **kwargs)             # the reference's TypeError for a call it would refuse
        extra, number = {}, None
        if name in CLAIMS:
            kwargs, extra, number = _claim_keywords(kwargs)
        _flush_gone()
        try:
            answer = PIPE.request(CALL, session=self._coreproxy_session, method=name, args=plain(list(args)),
                                  kwargs=plain(kwargs), **extra)
        finally:
            _LEDGERS.pop(number, None)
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
    missing = [name for name in FORWARDED + tuple(GUARDS) if not callable(getattr(reference, name, None))]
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
    for name in GUARDS:
        namespace[name] = _guard(name, getattr(reference, name))
    return type(reference.__name__, (reference,), namespace)


# Every method car-store's LegacyStore answers (store.rs `operate_legacy`).
LEGACY = ("settings", "set_enabled", "thread_enabled", "set_thread_enabled", "cancel_thread", "status_counts",
          "thread_of", "disabled_threads")
LEGACY_OPEN, LEGACY_CALL, LEGACY_CLOSE = ("coreproxy.store.legacy_open", "coreproxy.store.legacy_call",
                                          "coreproxy.store.legacy_close")


def _legacy_forwarder(name, reference):
    signature = inspect.signature(reference)

    def forwarded(self, *args, **kwargs):
        bound = signature.bind(self, *args, **kwargs)
        bound.arguments.pop("_ignored", None)              # `**_ignored`: what the newer Store's callers add
        positional = [value for key, value in bound.arguments.items() if key != "self"]
        _flush_gone()
        answer = PIPE.request(LEGACY_CALL, session=self._coreproxy_session, method=name, args=plain(positional))
        error = _raised(answer, self._coreproxy_module)
        if error is not None:
            raise error
        return set(answer) if name == "disabled_threads" and isinstance(answer, list) else answer

    forwarded.__name__ = forwarded.__qualname__ = name
    forwarded.__doc__ = reference.__doc__
    forwarded.__wrapped__ = reference
    forwarded.__coreproxy__ = name
    return forwarded


def _install_legacy(reference):
    """The class that replaces the reference's `LegacyStore`: its subclass, every LEGACY method car-store's."""
    import sys
    from codex_auto_resume import machine
    module = sys.modules["codex_auto_resume.store"]
    missing = [name for name in LEGACY if not callable(getattr(reference, name, None))]
    if missing:
        raise AttributeError("the reference's LegacyStore has no %s: LEGACY is out of step" % missing)

    def __init__(self, state_dir):
        self.path = Path(state_dir) / "state.sqlite"
        self._coreproxy_module = module
        self._coreproxy_raw = None
        _flush_gone()
        _NEXT["session"] += 1
        self._coreproxy_session = session = _NEXT["session"]
        answer = PIPE.request(LEGACY_OPEN, session=session, home=str(state_dir))
        error = _raised(answer, module)
        if error is not None:
            _let_go(session)
            raise error
        self.version = answer["version"]
        self._states = machine.V2_STATES if self.version < 3 else machine.STATES
        self._terminal = self._states & machine.TERMINAL
        weakref.finalize(self, _let_go, session)

    def close(self):
        raw = self.__dict__.get("_coreproxy_raw")
        if raw is not None:
            raw.close()
        self.__dict__["_coreproxy_raw"] = None
        self.__dict__["_coreproxy_closed"] = True
        PIPE.request(LEGACY_CLOSE, session=self._coreproxy_session)

    def _get_connection(self):
        """A plain connection to the same file for the reference's own helpers, made when first read (None closed)."""
        raw = self.__dict__.get("_coreproxy_raw")
        if raw is None and not self.__dict__.get("_coreproxy_closed"):
            raw = sqlite3.connect(self.path, timeout=10, isolation_level=None, check_same_thread=False)
            raw.execute("PRAGMA trusted_schema=OFF")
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

    namespace = {"__init__": __init__, "close": close, "__enter__": __enter__, "__exit__": __exit__,
                 "_connection": property(_get_connection, _set_connection),
                 "__module__": reference.__module__, "__qualname__": reference.__qualname__,
                 "__doc__": reference.__doc__, "__coreproxy__": "legacy"}
    for name in LEGACY:
        namespace[name] = _legacy_forwarder(name, getattr(reference, name))
    return type(reference.__name__, (reference,), namespace)


def _downgrade(state_dir, target):
    """`downgrade_state(state_dir, target)`, car-store's (coreproxy_store.rs `downgrade`)."""
    import sys
    module = sys.modules["codex_auto_resume.store"]
    if isinstance(target, bool) or not isinstance(target, int):
        target = -1                                       # not one of TARGETS: car-store's own refusal
    now = sys.modules["codex_auto_resume.store.downgrade"].time.time()
    _flush_gone()
    answer = PIPE.request("coreproxy.store.downgrade", home=str(state_dir), target=target, now=now)
    error = _raised(answer, module)
    if error is not None:
        raise error
    return answer


def _function(name, reference, body):
    signature = inspect.signature(reference)

    def forwarded(*args, **kwargs):
        signature.bind(*args, **kwargs)
        return body(*args, **kwargs)

    forwarded.__name__ = forwarded.__qualname__ = name
    forwarded.__module__ = reference.__module__
    forwarded.__doc__ = reference.__doc__
    forwarded.__wrapped__ = reference
    forwarded.__coreproxy__ = name
    return forwarded


class LegacyStore:
    """The forwarder table.py names for `LegacyStore` (`_install_legacy`)."""
    __coreproxy_install__ = staticmethod(_install_legacy)


class downgrade_state:  # noqa: N801 - the reference's name, as table.py names it
    __coreproxy_install__ = staticmethod(lambda reference: _function("downgrade_state", reference, _downgrade))


class downgrade_to_v3:  # noqa: N801
    __coreproxy_install__ = staticmethod(
        lambda reference: _function("downgrade_to_v3", reference, lambda state_dir: _downgrade(state_dir, 3)))


class downgrade_to_v2:  # noqa: N801
    __coreproxy_install__ = staticmethod(
        lambda reference: _function("downgrade_to_v2", reference, lambda state_dir: _downgrade(state_dir, 2)))


class Store:
    """The forwarder table.py names: `_install` makes the class from the reference's own (patch() hands it over)."""
    __coreproxy_install__ = staticmethod(_install)
