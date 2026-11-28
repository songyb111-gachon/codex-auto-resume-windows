"""Seat proxy4a (owner Q3 (c), completion part 4, the engine families): a shipped capability's code class a test makes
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
"""
from __future__ import annotations

from .pipe import PIPE, plain

# The hooks a code made here can be asked (ops_proxy4a.rs `hook`), where its reference class has them.
HOOKS = ("admission", "gate", "schedule", "rule_for", "taken", "not_taken")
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


def matching(rules, code, status):
    """`admitted.matching(rules, code, status)`: car-adv's (advserve op proxy4a.admitted.matching)."""
    return PIPE.request(0, "op", op="proxy4a.admitted.matching", args=[plain(rules), plain(code), plain(status)])
