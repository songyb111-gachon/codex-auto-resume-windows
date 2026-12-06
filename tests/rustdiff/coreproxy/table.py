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
AREAS = {"store": "coreproxy_store.rs"}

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
}
