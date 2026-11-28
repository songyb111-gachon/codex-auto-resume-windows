"""The pure module functions forwarded by seat proxy3 (step 5): answers car-adv decides, reached through advserve's
`op` (examples/advserve/ops_proxy3.rs), each with the reference's signature and its answer given back its Python
shape.

    codex.credits    parse, details_listed, outcome, full     (car_adv::codex::credits)
"""
from __future__ import annotations

from .pipe import PIPE, plain


def _op(name, *arguments):
    return PIPE.request(0, "op", op=name, args=[plain(each) for each in arguments])


# ------------------------------------------------------------------ codex.credits

def credits_parse(reply) -> dict:
    return _op("credits.parse", reply)


def credits_details_listed(reply) -> bool:
    return bool(_op("credits.details_listed", reply))


def credits_outcome(reply):
    from codex_auto_resume_advanced.vocabulary import SpendOutcome
    return SpendOutcome(_op("credits.outcome", reply))


def credits_full(windows) -> list:
    return list(_op("credits.full", None if windows is None else list(windows)))
