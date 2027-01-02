"""A shipped capability's code class a test makes
itself - `CapacityRetry(None)`, `EarlyReset(None)` - as car-adv's code (advserve `ops_proxy4a.rs`, one per instance, by
its session), and the pure functions of those modules a test calls by name.

`bind(scoped)` hands car-adv whatever the test hands: each read the code makes of its `Scoped` is asked back of that
object by name (car-adv `state::standin`) - a `Scoped` of the test's own class answers it itself, the test's
`state.scoped(...)` as car-adv's Scoped over that state (runtime.py `MadeScoped`). Each hook the reference class has is
car-adv's; what it answers comes back as the runtime's hook answers do. A test's `patch.object(Class, hook, ...)` lands
on the class here, which is the one each module's `make` names - so pipe.py's `patched_hooks` finds it for the
runtime's code too (advserve hooked.rs).

    engine.capacity     CapacityRetry
    engine.admitted     StructuredRules, UnknownFailureBudget, CodexGaveUp, SignInRetry, matching
    engine.oncemore     OnceMore
    engine.earlyreset   EarlyReset
    engine.sessions     OtherSessions
    engine.parallel     ParallelDispatch
    engine.foropen      QueueForOpen (with no home of the test's)
    engine.resetwatch   Watch (over the test's state session), blank, by_time, closed, advance, family_window, count, due
"""
from __future__ import annotations

from .pipe import PIPE, plain

# The hooks a code made here can be asked (ops_proxy4a.rs `hook`), where its reference class has them.
HOOKS = ("admission", "gate", "schedule", "rule_for", "taken", "not_taken",
         # P16, P18, P2 and the other hooks of a plain value
         "unloaded", "sessions", "partition", "eligibility", "delivery", "notice", "power", "supervise", "text",
         "sender", "outcome", "start_route", "carries", "holds", "words_sent")
# The attributes of a code a test reads (EarlyReset's probe, ops_proxy4a.rs `attribute`).
ATTRIBUTES = {"early_reset": ("probe_at", "reached", "first_available_at", "lifted_at", "released")}


def _said(reply):
    from codex_auto_resume.domain.plug import DEFER, Alternative
    if reply is None:
        return None
    if "defer" in reply:
        return DEFER
    if "word" in reply:
        return Alternative(reply["word"])
    if "tuple" in reply:
        return tuple(reply["tuple"])
    if "set" in reply:
        return set(reply["set"])
    return reply.get("value")


class _Code:
    """car-adv's code of `CAPABILITY`, made for this instance; its hooks car-adv's, its `Scoped` the test's."""

    CAPABILITY = ""

    def __init__(self, paths, *unused, **unused_keywords):
        self.paths = paths
        self._standin = None
        self._session = PIPE.session(self)
        home = getattr(paths, "home", None)
        PIPE.request(self._session, "proxy4a", method="new", capability=self.CAPABILITY,
                     home=None if home is None else str(home))

    def raised(self, reply):
        from .runtime import _Session
        return _Session.raised(self, reply)

    def answer(self, line):
        if line.get("ask") == "standin":
            return plain(getattr(self._standin, line["method"])(*line.get("args") or []))
        raise LookupError(line.get("ask"))

    def _hook(self, name, *arguments):
        reference = getattr(type(self), "__advproxy_reference__", None)
        if reference is not None and not callable(getattr(reference, name, None)):
            raise AttributeError(name)
        return _said(PIPE.request(self._session, "proxy4a", method="hook", hook=name,
                                  args=[plain(each) for each in arguments]))

    def bind(self, scoped):
        self._standin = scoped
        PIPE.request(self._session, "proxy4a", method="bind", capability=self.CAPABILITY)

    def admission(self, failure):
        return self._hook("admission", failure)

    def gate(self, name, record, facts):
        return self._hook("gate", name, record, facts)

    def schedule(self, record, eligible_at):
        return self._hook("schedule", record, eligible_at)

    def rule_for(self, facts, answer):
        return self._hook("rule_for", facts, answer)

    def taken(self, point, answer, *arguments):
        return self._hook("taken", point, answer, *arguments)

    def not_taken(self, record):
        return self._hook("not_taken", record)

    # The hooks of a plain value the codes below answer (ops_proxy4a.rs `hook`)
    def unloaded(self, record):
        return self._hook("unloaded", record)

    def sessions(self):
        from codex_auto_resume.domain.plug import SessionKind
        found = self._hook("sessions")
        return frozenset(SessionKind(each) for each in found) if isinstance(found, (set, tuple, list)) else found

    def eligibility(self):
        from codex_auto_resume.domain.plug import Widening
        found = self._hook("eligibility")
        return frozenset(Widening(each) for each in found) if isinstance(found, (set, tuple, list)) else found

    def partition(self, records):
        return self._hook("partition", records)

    def delivery(self, record):
        return self._hook("delivery", record)

    def notice(self, facts):
        return self._hook("notice", facts)

    def power(self, facts):
        return self._hook("power", facts)

    def supervise(self, facts):
        return self._hook("supervise", facts)

    def text(self, record, text):
        return self._hook("text", record, text)

    def sender(self, record, *unused):
        return self._hook("sender", record)

    def outcome(self, record, outcome):
        return self._hook("outcome", record, outcome)

    def carries(self, word):
        return self._hook("carries", word)

    def holds(self, record):
        return self._hook("holds", record)

    def words_sent(self, record):
        return self._hook("words_sent", record)

    def __getattr__(self, name):
        if name in ATTRIBUTES.get(type(self).CAPABILITY, ()):
            return _said(PIPE.request(self.__dict__["_session"], "proxy4a", method="attr", name=name))
        raise AttributeError(name)


class CapacityRetry(_Code):
    CAPABILITY = "capacity_retry"


class StructuredRules(_Code):
    CAPABILITY = "structured_rules"


class UnknownFailureBudget(_Code):
    CAPABILITY = "unknown_failure_budget"


class CodexGaveUp(_Code):
    CAPABILITY = "codex_gave_up"


class SignInRetry(_Code):
    CAPABILITY = "sign_in_retry"


class OnceMore(_Code):
    CAPABILITY = "once_more_when_unsure"


class EarlyReset(_Code):
    CAPABILITY = "early_reset"


# The BARE codes of refused.rs whose hooks answer from the record and the scope alone

class OtherSessions(_Code):
    CAPABILITY = "other_sessions"


class ParallelDispatch(_Code):
    CAPABILITY = "parallel_dispatch"


class QueueForOpen(_Code):
    """`QueueForOpen(paths)`: car-adv's with no goals readable, as the reference's with no Codex home it can read; a
    test's own `home=` (a goals file of its own) is not forwarded."""
    CAPABILITY = "queue_for_open"

    def __init__(self, paths, *, home=None):
        if home is not None:
            raise TypeError("advproxy: QueueForOpen(home=...) of the test's own goals is not forwarded")
        super().__init__(paths)


def matching(rules, code, status):
    """`admitted.matching(rules, code, status)`: car-adv's (advserve op proxy4a.admitted.matching)."""
    return PIPE.request(0, "op", op="proxy4a.admitted.matching", args=[plain(rules), plain(code), plain(status)])


# ------------------------------------------------------------------ engine.resetwatch

def _families(found):
    """{family: value} back from the pipe's pairs: a family is the reference's tuple (bucket, minutes)."""
    pairs = found.get("__pairs__", []) if isinstance(found, dict) else []
    return {tuple(family): value for family, value in pairs}


class Watch:
    """`Watch(state, clock, reader=, early=, light=, keep_credits=)`: car-adv's runner over the state session the test
    made (advserve ops_proxy4a.rs `watch`); its reader and the view a step is handed asked back here. Its clock is the
    state's own - car-adv's reset view reads the state's clock - so a test's Watch whose clock is not its state's is
    not one this forwards (it raises at `step`)."""

    def __init__(self, state, clock, *, reader=None, early=True, light=False, keep_credits=False):
        self.state, self.clock, self.reader = state, clock, reader
        self.early, self.light, self.keep_credits = early, light, keep_credits
        self._session = PIPE.session(self)
        self._views = {}

    def raised(self, reply):
        from .runtime import _Session
        return _Session.raised(self, reply)

    def answer(self, line):
        kind = line.get("ask")
        if kind == "reader":
            return plain(self.reader(dict(line.get("params") or {})))
        if kind == "view":
            found = getattr(self._views[line["view"]], line["method"])
            found = found(*(line.get("args") or [])) if callable(found) else found
            return {"value": plain(found)}
        if kind == "world" and line.get("seam") == "p4b2_home":
            from .proxy4b2_worlds import SEAMS
            return SEAMS["p4b2_home"](None, None, None, *(line.get("args") or []))
        raise LookupError(kind)

    def _call(self, op, **fields):
        return PIPE.request(self._session, "proxy4a", method="watch", op=op, state=self.state._session,
                            reader=self.reader is not None, early=bool(self.early), light=bool(self.light),
                            keep_credits=bool(self.keep_credits), **fields)

    def step(self, view=None, *, now=None, fresh=False) -> dict:
        if now is not None:
            raise TypeError("advproxy: a step at a time of the test's own is not forwarded")
        number = None
        if view is not None:
            number = len(self._views) + 1
            self._views[number] = view
        found = self._call("step", view=number, fresh=bool(fresh))
        return {"rows": _families(found["rows"]), "events": _families(found["events"]), "reading": found["reading"]}

    def by_time(self) -> dict:
        return _families(self._call("by_time"))

    def own_reset(self, family, now) -> None:
        self._call("own_reset", family=list(family), now=now)


def resetwatch_blank(bucket, minutes) -> dict:
    return PIPE.request(0, "op", op="proxy4a.resetwatch.blank", args=[plain(bucket), plain(minutes)])


def resetwatch_by_time(row, now) -> tuple:
    found = PIPE.request(0, "op", op="proxy4a.resetwatch.by_time", args=[plain(row), plain(now)])
    return found[0], found[1]


def resetwatch_closed(row, now) -> dict:
    return PIPE.request(0, "op", op="proxy4a.resetwatch.closed", args=[plain(row), plain(now)])


def resetwatch_advance(row, window, now, *, early=True) -> tuple:
    found = PIPE.request(0, "op", op="proxy4a.resetwatch.advance",
                         args=[plain(row), plain(window), plain(now), bool(early)])
    return found[0], tuple(found[1])


def resetwatch_family_window(windows, family):
    return PIPE.request(0, "op", op="proxy4a.resetwatch.family_window", args=[plain(windows), plain(list(family))])


def resetwatch_count(rule, row) -> int:
    return PIPE.request(0, "op", op="proxy4a.resetwatch.count", args=[plain(rule), plain(row)])


def resetwatch_due(rule, row) -> bool:
    return bool(PIPE.request(0, "op", op="proxy4a.resetwatch.due", args=[plain(rule), plain(row)]))
