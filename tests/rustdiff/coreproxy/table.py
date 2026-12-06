"""THE table of the core proxy (TESTS-RUST-DESIGN 3.2 and 8): every core module whose names run on Rust when a test imports
it under CODEX_AR_CORE=rust, the seat that forwarded it, and what of it is not (yet) forwarded.

A row's `forwards` is {name: "<area>.<forwarder>"}: as the module loads, the name is replaced by the forwarder (a class or
function of this package; one with `__coreproxy_install__` is given the reference's object and returns what replaces it).
`waits` names what of the module stays the reference's own, and why: never a forward that falls back.

Seats 3b-3d add their rows here (one row per module) and their areas to AREAS.
"""
from __future__ import annotations

from typing import NamedTuple


class Row(NamedTuple):
    seat: str
    forwards: dict
    waits: dict
    note: str = ""


# area -> the car-harness module that serves it (rust/crates/car-harness/src/coreproxy_<area>.rs)
AREAS = {"store": "coreproxy_store.rs", "codex": "coreproxy_codex.rs"}

MODULES = {
    "codex_auto_resume.store": Row(
        "coreproxy-store",
        forwards={"Store": "store.Store"},
        waits={
            "Store.submission_guard": "a context manager whose body runs in Python while the write lock is held: a "
                                      "transaction across requests (a session transaction car-store has no call for)",
            "Store.reserve_detailed(ledger=<a plug with its own claim_ledger>)": "P11: car-store asks no ledger (a "
                                      "plugged claim's ledger defers); a plug whose claim_ledger is its own is refused "
                                      "by the proxy (store.py `_claim_keywords`), never decided as deferring",
            "Store.errand_guard": "the plug's errand guard: a context manager held across the plug's own work",
            "Store.reserve_record": "the plug's claim with the edition's ledger (P11): the ledger is a Python object",
            "Store.record_guard": "the plug's record guard with the edition's ledger: a context manager",
            "Store._*": "private helpers (`_transaction`, `_read`, `_row`, ...) a test reaches into: the reference's, on "
                        "a plain SQLite connection to the same file (store.py `_connection`)",
            "LegacyStore": "an older release's state, read-only: car-harness `store.legacy` has no session yet",
            "downgrade_state": "a module function (car-harness `store.downgrade` exists; its forwarder waits)",
            "downgrade_to_v2": "a module function: waits",
            "downgrade_to_v3": "a module function: waits",
        },
        note="seat coreproxy-store: every method car-store answers (store.py FORWARDED) is car-store's over a session of "
             "car-harness coreproxy_store.rs; the validators, columns and constants are the reference's data",
    ),
    # seat cpcodex (3b): Codex's own files read by car-codex, a failure classified by car-policy
    "codex_auto_resume.codex.chains": Row(
        "cpcodex",
        forwards={"ChainMemory": "codex.ChainMemory"},
        waits={
            "memory": "the factory of the process's memories, one per file (a dict of objects): each it makes is "
                      "car-codex's (ChainMemory forwarded)",
            "ChainMemory._load": "a private helper a test reaches into: the reference's, on the Python object's own "
                                 "fields, which the proxy leaves empty",
        },
        note="seat cpcodex: `get` and `extend` are car-codex's ChainMemory over car-harness coreproxy_codex.rs",
    ),
    "codex_auto_resume.codex.labels": Row(
        "cpcodex",
        forwards={"_label": "codex.label"},
        waits={"MAX_LABEL_CHARS": "a constant: the reference's data"},
    ),
    "codex_auto_resume.codex.values": Row(
        "cpcodex",
        forwards={"normalize": "codex.normalize", "epoch": "codex.epoch", "_json": "codex.json_value",
                  "_turn_status": "codex.turn_status", "error_shape": "codex.error_shape"},
        waits={
            "taken_thread_source": "no test file of the seat calls it alone (car-harness has `codex.taken_thread_source`; "
                                   "its forwarder waits)",
            "KNOWN_STATUSES": "a constant: the reference's data",
        },
    ),
    "codex_auto_resume.codex.payload": Row(
        "cpcodex",
        forwards={"detect": "codex.detect", "admissible": "codex.admissible", "_choose_reset": "codex.choose_reset",
                  "_queue_has_marker": "codex.queue_has_marker"},
        waits={
            "judge": "takes a needs-you set and two flags; called by the reader (forwarded) and by no test alone",
            "later_turn": "called by the reader (forwarded) alone",
            "marker_row": "called by the reader (forwarded) alone",
            "_content_has_marker": "a private helper of `_queue_has_marker` (forwarded)",
            "_item_is_ours": "a private helper of the reader (forwarded)",
            "_needing": "a private helper of `admissible` (forwarded)",
        },
    ),
    "codex_auto_resume.codex": Row(
        "cpcodex",
        forwards={"LocalSource": "codex.LocalSource"},
        waits={
            "LocalSource._db": "a private helper a test reaches into (a context manager over one read-only connection): "
                               "the reference's, on the same files",
            "LocalSource._connect": "a private helper: the reference's",
            "LocalSource._composed": "a private helper of `_eligibility` (forwarded): the reference's",
            "LocalSource._schema_ok": "a private helper of `resolve` (forwarded): the reference's",
            "LocalSource._no_conversation": "a private helper of `resolve` (forwarded): the reference's",
            "LocalSource._latest_row": "a private helper of the readers (forwarded): the reference's",
        },
        note="seat cpcodex: every reader car-harness codex.rs `run` answers (codex.py READERS) is car-codex's "
             "LocalSource over car-harness coreproxy_codex.rs; the plug sets cross with each call",
    ),
    "codex_auto_resume.failures": Row(
        "cpcodex",
        forwards={name: "classify." + name for name in (
            "classify", "shape", "retry_after", "wait_seconds", "is_recoverable", "decision_tag", "unknown_code",
            "admits", "takes", "readmits", "reset_verified", "reset_carried")},
        waits={
            "_status_category": "a private helper of `classify` (forwarded)",
            "_tag_and_status": "a private helper of `classify` and `shape` (forwarded)",
            "_plain_code": "a private helper of `admits` (forwarded)",
            "CODES": "the reference's data (constants, sets and patterns)",
        },
        note="seat cpcodex: car-policy's classifier (car-harness classify.rs `case`)",
    ),
    "codex_auto_resume.compat.model": Row(
        "cpcodex",
        forwards={name: "compat." + name for name in (
            "decode", "parse_version", "product_key", "safe_version", "validate_document", "parse_document")},
        waits={
            "_reject_duplicates": "a private helper of `decode` (forwarded)",
            "_bound": "a private helper of `validate_document` (forwarded)",
            "_timestamp": "a private helper of `validate_document` (forwarded)",
            "DocumentError": "the reference's exception class: car-codex's refusal is raised as it, with its code",
            "CAPABILITIES": "the reference's data (constants, patterns and vocabularies)",
        },
        note="seat cpcodex: the registry's format is car-machine's (car-harness coreproxy_codex_compat.rs)",
    ),
    "codex_auto_resume.compat.standing": Row(
        "cpcodex",
        forwards={name: "compat." + name for name in (
            "document_standing", "combine", "resolve", "evidence_for", "evaluate", "aggregate", "accepted_word",
            "verified_versions")},
        waits={"_in_range": "a private helper of `evidence_for` (forwarded)",
               "ACCEPTED_CHECKS": "the reference's data"},
    ),
    "codex_auto_resume.compat.report": Row(
        "cpcodex",
        forwards={name: "compat." + name for name in (
            "validate_report", "build_report", "unusable_view", "view_of", "mcp_view")},
        waits={"_clean_engine": "a private helper of `validate_report` (forwarded)",
               "_finite_number": "a private helper of `validate_report` (forwarded; car-harness has "
                                 "`registry.finite_number`)",
               "_all_unknown": "a private helper of `unusable_view` (forwarded)"},
    ),
    "codex_auto_resume.compat.permits": Row(
        "cpcodex",
        forwards={"permits": "compat.permits"},
        waits={"PERMIT_REASONS": "the reference's data"},
    ),
}
