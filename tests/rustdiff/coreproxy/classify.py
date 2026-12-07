"""Seat cpcodex (TESTS-RUST-DESIGN 8 row 3b): a failed turn's classification is car-policy's under CODEX_AR_CORE=rust.

Every function of `codex_auto_resume.failures` table.py names is car-policy's own (`coreproxy.codex.fn`, car-harness
classify.rs `case`, the function the `diffs_classify_*` families diff against the tag): its arguments bound to the
reference's signature, its answer brought back as the reference returns it - a shape's form as FailureForm, the answers
`takes` gives as the plug's Alternative words. Nothing is decided here.

`takes(facts, recovers)` asks a callable which kinds are switched on; a callable cannot cross, so the kinds it is asked
about (the reference's data `_FOLLOWS`, read, never run) are asked here, of the test's own callable, and handed over as
the list car-policy's `takes` reads (classify.rs `failures.takes`).
"""
from __future__ import annotations

from .codex import Function, plain


def _form(found):
    if isinstance(found, dict) and isinstance(found.get("form"), str):
        from codex_auto_resume.domain.plug import FailureForm
        return dict(found, form=FailureForm(found["form"]))
    return found


def _alternatives(found):
    from codex_auto_resume.domain.plug import Alternative
    return frozenset(Alternative(each) for each in found)


def _kinds_on(arguments):
    """`[facts, the kinds `recovers` says are on]`: each kind a relaxation follows (failures._FOLLOWS, data), asked once."""
    from codex_auto_resume import failures
    recovers = arguments["recovers"]
    kinds = sorted(set(failures._FOLLOWS.values()))
    return [plain(arguments["facts"]), [kind for kind in kinds if recovers(kind)]]


classify = Function("failures.classify")
shape = Function("failures.shape", shaped=_form)
retry_after = Function("failures.retry_after")
wait_seconds = Function("failures.wait_seconds")
is_recoverable = Function("failures.is_recoverable")
decision_tag = Function("failures.decision_tag")
unknown_code = Function("failures.unknown_code")
admits = Function("failures.admits")
takes = Function("failures.takes", arguments=_kinds_on, shaped=_alternatives)
readmits = Function("failures.readmits")
reset_verified = Function("failures.reset_verified")
reset_carried = Function("failures.reset_carried")

FUNCTIONS = (classify, shape, retry_after, wait_seconds, is_recoverable, decision_tag, unknown_code, admits, takes,
             readmits, reset_verified, reset_carried)
FAULTS = tuple(each.fault for each in FUNCTIONS)
