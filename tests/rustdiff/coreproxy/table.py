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
        forwards={"Store": "store.Store", "LegacyStore": "store.LegacyStore", "downgrade_state": "store.downgrade_state",
                  "downgrade_to_v3": "store.downgrade_to_v3", "downgrade_to_v2": "store.downgrade_to_v2"},
        waits={
            "Store._*": "private helpers (`_transaction`, `_read`, `_row`, ...) a test reaches into: the reference's, on "
                        "a plain SQLite connection to the same file (store.py `_connection`)",
        },
        note="seat coreproxy-store: every method car-store answers (store.py FORWARDED) is car-store's over a session of "
             "car-harness coreproxy_store.rs; the validators, columns and constants are the reference's data",
    ),
}
