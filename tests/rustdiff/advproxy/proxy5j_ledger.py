"""Seat proxy5j (proxy completion part 5, the P11-host files): car-adv's ledger and state on the test's OWN connection.

P11 runs inside core's claim, on core's connection (`_LedgerConnection`: `execute` only, under its authorizer, inside
its `BEGIN IMMEDIATE` and a savepoint); a test also hands its own (`with store._transaction() as connection:
runtime.ledger.claim(connection, ...)`, `state.attach(sqlite3.connect(":memory:"))`). That connection stays here.
advserve runs car-adv's code on a stand-in whose every statement is asked back (`{"ask": "sql"}`, examples/advserve
ops_proxy5j.rs, car-adv's test seam `state::sql::run_elsewhere`) and run on the test's connection by `Asked.answer`:
the statement and its parameters as car-adv binds them, the columns, rows, rows changed and last rowid back, or the
class sqlite3 raised. So the reads and writes the reference makes on that connection car-adv makes there, in order,
inside the test's own transaction - an ATTACH a test reads back in `PRAGMA database_list`, the statements a test's
trace callback sees, the writes core commits or takes back with its claim.

* `claim(runtime, ...)` is `Runtime.claim` (P11) - car-adv's `Runtime::claim`. Where the test replaced the runtime's
  ledger's `claim` (`runtime.ledger.claim = holding_once`, a `patch.object(runtime.ledger, "claim", ...)`), car-adv
  asks that replacement in its own ledger's place (`{"ask": "ledger_claim"}`), handed what the reference hands it.
* `LedgerProxy` is `runtime.ledger`: its `claim` and `record` car-adv's `ClaimLedger`.
* `state_on(...)` is a state method a test calls with a connection (`attach`, `claim_record`, `record_spend`,
  `claim_time`, `counts`): car-adv's, on that connection.
"""
from __future__ import annotations

import sqlite3

from .pipe import PIPE, plain
from . import proxy5f_codes

# The hooks a test calls on a shipped code itself (proxy5f_codes.HOOKS, advserve p5f `code.hook`): once_more's P5
# (test_advanced_once_more OnlyOnceTests) and the Stop hook's gate (test_advanced_hook_claim ClaimTests).
proxy5f_codes.HOOKS.update({"once_more_when_unsure": ("schedule",), "stop_hook_continuation": ("gate",)})

BLOB = "\x00bytes"            # car-machine pybytes: a BLOB as a one-key object of its bytes in hex
SQLITE_ERRORS = ("Error", "Warning", "InterfaceError", "DatabaseError", "DataError", "OperationalError",
                 "IntegrityError", "InternalError", "ProgrammingError", "NotSupportedError")
# A state method a test calls with a connection, car-adv's (advserve p5j `state.on`).
ON_CONNECTION = ("attach", "claim_record", "record_spend", "claim_time", "counts")


def _value_in(value):
    if isinstance(value, dict) and set(value) == {BLOB}:
        return bytes.fromhex(value[BLOB])
    return value


def _value_out(value):
    if isinstance(value, (bytes, bytearray, memoryview)):
        return {BLOB: bytes(value).hex()}
    return value


class Asked:
    """The test's connection, a session of the pipe of its own for the call it is handed to (`owner`'s)."""

    def __init__(self, owner, connection):
        self._owner, self.connection = owner, connection
        self._session = PIPE.session(self)

    def answer(self, line):
        kind = line.get("ask")
        if kind == "sql":
            return self._run(line.get("sql"), line.get("args") or [])
        if kind == "sql_autocommit":
            return getattr(self.connection, "in_transaction", True) is False
        if kind == "ledger_claim":
            return self._ledger_claim(line)
        return self._owner.answer(line)

    def raised(self, reply):
        name = reply.get("raised")
        if name in SQLITE_ERRORS:
            return getattr(sqlite3, name)(reply.get("message") or "")
        return self._owner.raised(reply)

    def _run(self, statement, arguments):
        try:
            cursor = self.connection.execute(statement, tuple(_value_in(each) for each in arguments))
            rows = cursor.fetchall()
        except sqlite3.Error as error:
            return {"raised": type(error).__name__, "message": str(error)}
        rowcount = getattr(cursor, "rowcount", -1)
        # core's claim hands `_Rows` (store/ledger.py: the rows read out whole, no cursor): its rows are sqlite3.Row,
        # which name their columns; a cursor names them in its description.
        described = getattr(cursor, "description", None)
        if described:
            columns = [each[0] for each in described]
        else:
            columns = list(rows[0].keys()) if rows and isinstance(rows[0], sqlite3.Row) else []
        return {"columns": columns,
                "rows": [[_value_out(value) for value in row] for row in rows],
                "changes": rowcount if isinstance(rowcount, int) and rowcount > 0 else 0,
                "rowid": getattr(cursor, "lastrowid", None) or 0}

    def _ledger_claim(self, line):
        """The test's replacement of `runtime.ledger.claim`, called as the reference's Runtime.claim calls its ledger:
        `claim(connection, record, now, acted, verified=..., unvouched=...)`, acted {capability: {Alternative}}."""
        from codex_auto_resume.domain.plug import DEFER, Alternative
        acted = {capability: {Alternative(word) for word in words}
                 for capability, words in (line.get("acted") or {}).items()}
        answer = self._owner.ledger.claim(self.connection, line.get("record"), line.get("now"), acted,
                                          verified=frozenset(line.get("verified") or ()),
                                          unvouched=bool(line.get("unvouched")))
        if answer is DEFER:
            return {"defer": True}
        if isinstance(answer, Alternative):
            return {"word": answer.value}
        return {"value": plain(answer)}


def _request(owner, connection, method, *arguments):
    asked = Asked(owner, connection)
    return PIPE.request(asked._session, "p5j", method=method, owner=owner._session,
                        args=[plain(each) for each in arguments])


def claim(runtime, connection, record, now, carried):
    """`Runtime.claim(connection, record, now, carried)`: car-adv's, on the claim's own connection."""
    replaced = "claim" in vars(runtime.ledger)
    found = _request(runtime, connection, "runtime.claim", record, now,
                     sorted(plain(each) for each in carried), replaced)
    return runtime._said(found)


class LedgerProxy:
    """`runtime.ledger` - the reference's `ClaimLedger(runtime.state)` - as car-adv's `ClaimLedger`: `claim` and
    `record` on the connection handed; `state` and `registry` the runtime's. What a test sets on it (`claim`) is kept
    here, and car-adv's `Runtime::claim` asks it (`claim` above)."""

    def __init__(self, runtime):
        self._runtime = runtime
        self.state = runtime.state
        self.registry = runtime.registry

    def claim(self, connection, record, now, acted=(), verified=frozenset(), unvouched=False):
        acted = acted if isinstance(acted, dict) else {capability: frozenset() for capability in acted}
        found = _request(self._runtime, connection, "ledger.claim", record, now,
                         {capability: sorted(plain(word) for word in words) for capability, words in acted.items()},
                         sorted(plain(each) for each in verified), bool(unvouched))
        return self._runtime._said(found)

    def record(self, connection, record, now):
        return self._runtime._said(_request(self._runtime, connection, "ledger.record", record, now))

    def __getattr__(self, name):
        # The reference's static helpers (`_sent_now`, `_resend`, `_for_open`, `_owned`), as StateProxy keeps
        # `_prune`: a test that calls one on a connection of its own runs the reference's.
        from codex_auto_resume_advanced.ledger import ClaimLedger
        found = ClaimLedger.__dict__.get(name)
        if isinstance(found, staticmethod):
            return getattr(ClaimLedger, name)
        raise AttributeError(name)


_UNSET = object()


def state_on(state, name, arguments, keywords):
    """`state.<name>(connection, ...)`, car-adv's on that connection where ON_CONNECTION names it; else _UNSET."""
    if name not in ON_CONNECTION or not arguments or not hasattr(arguments[0], "execute"):
        return _UNSET
    owner = state._owner
    opening = getattr(owner, "_opened_for", None)
    if opening is not None:
        named = arguments[2:3] if name in ("record_spend", "counts") else ()
        opening(tuple(named))
    asked = Asked(owner, arguments[0])
    found = PIPE.request(asked._session, "p5j", method="state.on", owner=owner._session,
                         args=[name, [plain(each) for each in arguments[1:]], plain(keywords)])
    return found


# ------------------------------------------------------------------ a state method a test replaced with a function
# `state.move = move` (test_advanced_ledger SubmissionUnknownTests: it raises StateError the first time the trip is
# written, then calls the real one): car-adv's Arming asks it at each move it makes while it stands (car-adv's test seam
# `runtime::faults::install_replaced`, advserve ops_proxy5j `install`), with the reference's arguments; what it answers
# is the move's, what it raises the move's fault. One that raises always stays StateProxy's `fault`.
REPLACEABLE = {"move": "move_to"}


def replaced(state, name, value, gone=False):
    """StateProxy's __setattr__ / __delattr__: tell car-adv's runtime whether `name` is the test's function now."""
    if name not in REPLACEABLE:
        return
    owner = state._owner_runtime()
    if owner is None:
        return
    effect = getattr(value, "side_effect", None)
    raising = isinstance(effect, BaseException) or (isinstance(effect, type) and issubclass(effect, BaseException))
    on = not gone and callable(value) and not raising
    PIPE.request(owner._session, "p5j", method="state.replaced", owner=owner._session,
                 args=[REPLACEABLE[name], on])


def replaced_answer(runtime, line):
    """`{"ask": "p5j_replaced", "method": "move", "kwargs": {...}}`: the test's function, called as the reference's
    Arming calls `state.move(capability, state, *, actor, reason=..., at=...)`."""
    from codex_auto_resume_advanced.vocabulary import Actor, ArmingState, OffReason
    keywords = dict(line.get("kwargs") or {})
    capability, target = keywords.pop("capability", None), keywords.pop("state", None)
    if "actor" in keywords:
        keywords["actor"] = Actor(keywords["actor"])
    if "reason" in keywords:
        keywords["reason"] = OffReason(keywords["reason"])
    state = runtime.state
    function = state.__dict__.get(line.get("method")) or getattr(state, line.get("method"))
    found = function(capability, ArmingState(target), **keywords)
    return plain(list(found)) if isinstance(found, (tuple, list)) else plain(found)
