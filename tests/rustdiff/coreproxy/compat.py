"""Seat cpcodex (TESTS-RUST-DESIGN 8 row 3b): the Codex Compatibility Registry's model is car-codex's and car-machine's under
CODEX_AR_CORE=rust.

The pure functions of `codex_auto_resume.compat.model`, `.standing`, `.report` and `.permits` table.py names are answered
by `coreproxy.codex.fn` (car-harness coreproxy_codex_compat.rs, the functions the `registry.*` diffs hold to the tag): the
format (decode, parse, validate, the version keys), what a document says of a version (standing, evidence, evaluate,
aggregate, the gate's word), the report and its views, and what a tier permits. `compat/__init__` re-exports each from
its module, so `compat.X` is the forward too.

A document crosses as the dict the reference's `validate_document` returns and comes back as it does: `min_product` and an
advisory's bounds as tuples, its capabilities a frozenset. A refusal is the reference's DocumentError with its code.
`document_standing(now=None)` reads the clock here, as the reference's default does, before it asks.
"""
from __future__ import annotations

import time

from .codex import Function, plain


def _key(found):
    return None if found is None else tuple(found)


def _document(found):
    """car-machine's `Document::to_value` as the reference's dict: tuples and a frozenset where it has them."""
    if not isinstance(found, dict):
        return found
    found = dict(found, min_product=_key(found.get("min_product")))
    found["advisories"] = [dict(each, low=_key(each.get("low")), high=_key(each.get("high")),
                                capabilities=frozenset(each.get("capabilities") or ()))
                           for each in found.get("advisories") or ()]
    return found


def _standing(arguments):
    now = arguments["now"]
    return [plain(arguments["document"]), plain(arguments["product"]), plain(arguments["bundled"]),
            time.time() if now is None else plain(now), plain(arguments["role"])]


# compat.model
decode = Function("compat.decode")
parse_version = Function("compat.parse_version", shaped=_key)
product_key = Function("compat.product_key", shaped=_key)
safe_version = Function("compat.safe_version")
validate_document = Function("compat.validate_document", shaped=_document)
parse_document = Function("compat.parse_document", shaped=_document)
# compat.standing
document_standing = Function("compat.document_standing", arguments=_standing)
combine = Function("compat.combine")
resolve = Function("compat.resolve", shaped=tuple)
evidence_for = Function("compat.evidence_for", shaped=tuple)
evaluate = Function("compat.evaluate")
aggregate = Function("compat.aggregate")
accepted_word = Function("compat.accepted_word")
verified_versions = Function("compat.verified_versions", shaped=tuple)
# compat.report
validate_report = Function("compat.validate_report")
build_report = Function("compat.build_report")
unusable_view = Function("compat.unusable_view")
view_of = Function("compat.view_of")
mcp_view = Function("compat.mcp_view")
# compat.permits
permits = Function("compat.permits", shaped=tuple)

FUNCTIONS = (decode, parse_version, product_key, safe_version, validate_document, parse_document, document_standing,
             combine, resolve, evidence_for, evaluate, aggregate, accepted_word, verified_versions, validate_report,
             build_report, unusable_view, view_of, mcp_view, permits)
FAULTS = tuple(each.fault for each in FUNCTIONS)
