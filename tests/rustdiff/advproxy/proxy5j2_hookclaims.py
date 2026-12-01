"""Seat proxy5j2 (proxy completion part 5): the Stop hook's shared claim, `engine.hookclaims`, car-adv's.

`claim`, `blocked_at` and `spent_on` are car-adv's `engine::hookclaims` (advserve `p5j2`, examples/advserve
ops_proxy5j2.rs); the constants and `StopHook` stay the reference's (a shipped code is car-adv's through the runtime).

* `claim(paths, failure, turn_key, now, registry=, busy=)` runs car-adv's claim on the test's paths and registry. What
  its world reads is asked here, as the reference reads it at that moment: `control.managed_policy()` (a test's
  `mock.patch.object(control, "managed_policy", ...)` included); and where the test replaced `quiet.quiet_until` or the
  advanced ledger's `held_by_records` with a function of its own, car-adv asks that function in its own place
  (car-adv's test seam `hookclaims::with_replaced`). A replaced `held_by_records` is handed `Live` - the claim's own
  connection, whose every statement runs in advserve on car-adv's connection inside the claim's transaction - so a
  recording function that calls the reference's on it reads what the reference's claim would.
* `spent_on(connection, schema, thread_id, now)`: car-adv's on the connection handed - the test's own sqlite3
  connection (asked statement by statement: seat proxy5j's `Asked`), or a `Live` one.
"""
from __future__ import annotations

import dataclasses
import sqlite3

from .pipe import PIPE, plain
from . import proxy5j_ledger
from .runtime import definitions

PATH_FIELDS = ("home", "state_dir", "logs_dir", "settings_file", "advanced_dir")


def _paths(paths) -> dict:
    return {name: str(getattr(paths, name)) for name in PATH_FIELDS if getattr(paths, name, None) is not None}


def _is_own(function, module, name) -> bool:
    return getattr(function, "__module__", None) == module and getattr(function, "__qualname__", None) == name


def _replaced() -> dict:
    """Which of the claim's named calls the test replaced with a function of its own, now."""
    from codex_auto_resume import quiet
    from codex_auto_resume_advanced import ledger
    return {"quiet_until": not _is_own(quiet.quiet_until, quiet.__name__, "quiet_until"),
            "held_by_records": not _is_own(ledger.held_by_records, ledger.__name__, "held_by_records")}


def _sqlite_raise(reply):
    name = reply.get("raised")
    if name in proxy5j_ledger.SQLITE_ERRORS:
        return getattr(sqlite3, name)(reply.get("message") or "")
    return RuntimeError("%s: %s" % (name, reply.get("message") or ""))


class _Hook:
    """One claim's session: it answers what car-adv's claim asks back."""

    def __init__(self):
        self._session = PIPE.session(self)

    def answer(self, line):
        kind = line.get("ask")
        if kind == "p5j2_managed":
            from codex_auto_resume.control import policy as control
            held = control.managed_policy()
            if dataclasses.is_dataclass(held):
                return plain({each.name: getattr(held, each.name) for each in dataclasses.fields(held)})
            return plain(vars(held))
        if kind == "p5j2_quiet":
            from codex_auto_resume import quiet
            return plain(quiet.quiet_until(line.get("now"), line.get("source")))
        if kind == "p5j2_held":
            from codex_auto_resume_advanced import ledger
            found = ledger.held_by_records(Live(self, line.get("live")), line.get("thread_id"), line.get("now"),
                                           tuple(line.get("own") or ()))
            return bool(found)
        raise NotImplementedError(kind)

    def raised(self, reply):
        return _sqlite_raise(reply)


class _Rows:
    def __init__(self, rows):
        self._rows = [tuple(row) for row in rows]

    def fetchone(self):
        return self._rows.pop(0) if self._rows else None

    def fetchall(self):
        rows, self._rows = self._rows, []
        return rows

    def __iter__(self):
        return iter(self.fetchall())


class Live:
    """The claim's own connection in advserve, handed to a test's function: `execute` runs there."""

    def __init__(self, hook, number):
        self._hook, self.number = hook, number

    def execute(self, statement, parameters=()):
        found = PIPE.request(self._hook._session, "p5j2", method="live.sql", live=self.number,
                             args=[statement, [plain(each) for each in parameters]])
        return _Rows(found or [])


_UNSET = object()


def claim(paths, failure, turn_key, now, *, registry=None, busy=_UNSET):
    """`hookclaims.claim`: car-adv's. `busy` unset is the reference's own default (its `__kwdefaults__`)."""
    from codex_auto_resume_advanced.vocabulary import HookOutcome
    if busy is _UNSET:
        busy = claim.__advproxy_reference__.__kwdefaults__["busy"]
    if registry is None:
        from codex_auto_resume_advanced.registry import REGISTRY
        registry = REGISTRY
    hook = _Hook()
    found = PIPE.request(hook._session, "p5j2", method="hookclaims.claim", paths=_paths(paths),
                         definitions=definitions(registry), failure=plain(failure), turn_key=turn_key,
                         now=plain(now), busy=plain(busy), replaced=_replaced())
    return None if found is None else HookOutcome(found)


def blocked_at(paths, interruption_id):
    """`hookclaims.blocked_at`: car-adv's, read-only, on the test's paths."""
    hook = _Hook()
    return PIPE.request(hook._session, "p5j2", method="hookclaims.blocked_at", paths=_paths(paths),
                        args=[plain(interruption_id)])


class _Owner:
    """The owner of a test's own connection handed to `spent_on`: nothing else is asked of it."""

    def answer(self, line):
        raise NotImplementedError(line.get("ask"))

    def raised(self, reply):
        return _sqlite_raise(reply)


def spent_on(connection, schema, thread_id, now):
    """`hookclaims.spent_on`: car-adv's, on the connection handed."""
    arguments = [schema, plain(thread_id), plain(now)]
    if isinstance(connection, Live):
        found = PIPE.request(connection._hook._session, "p5j2", method="hookclaims.spent_on", live=connection.number,
                             args=arguments)
    else:
        asked = proxy5j_ledger.Asked(_Owner(), connection)
        found = PIPE.request(asked._session, "p5j2", method="hookclaims.spent_on", args=arguments)
    return tuple(found)
