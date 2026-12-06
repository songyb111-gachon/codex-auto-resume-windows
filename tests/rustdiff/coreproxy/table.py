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
AREAS = {"store": "coreproxy_store.rs", "settings": "coreproxy_settings.rs"}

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

# seat coreproxy-settings (3c): the settings module's functions, and what reads them
_SETTINGS = ("defaults", "coerce", "validate_update", "whole_text", "is_custom_text", "field_type", "timing_ladder",
             "high_limits", "theme_preference", "design_preference", "tier_of", "category_enabled", "notification_enabled",
             "describe", "read", "load", "kept", "save", "update")
MODULES["codex_auto_resume.settings"] = Row(
    "coreproxy-settings",
    forwards={name: "settings." + name for name in _SETTINGS},
    waits={
        "SettingsError": "the exception class itself: the reference's own, raised for what car-policy refuses",
        "Unreadable": "the exception class itself: the reference's own, raised for what car-policy refuses",
        "FIELDS": "the table of fields and their validators: the reference's data, read by the surfaces and the tests",
        "_*": "private helpers (`_migrate`, `_storable`, `_right_type`, ...) a test reaches into: the reference's own",
    },
    note="seat coreproxy-settings: every function of the module that decides, reads or writes is car-policy's, over the "
         "path the test wrote; an argument JSON cannot carry exactly is refused, never converted",
)
MODULES["codex_auto_resume.settings_schema"] = Row(
    "coreproxy-settings",
    forwards={"describe": "settings.schema_describe"},
    waits={},
    note="seat coreproxy-settings: the schema every surface draws, car-policy's `schema::describe`",
)
MODULES["codex_auto_resume.config"] = Row(
    "coreproxy-settings",
    forwards={name: "settings." + name for name in (
        "Paths", "load_settings", "save_settings", "update_settings", "is_link", "installed_home", "read_version",
        "codex_home", "codex_bin_dir", "candidate_codex_exes", "version")},
    waits={
        "discover_codex_exe": "takes the test's own callables (`compatible`, `running`): asked back over the pipe in a "
                              "later step, never decided in Python",
        "ConfigError": "the exception class itself: the reference's own, raised for what car-config refuses",
        "PROJECT_ROOT": "the reference's data: the root the module was loaded from, handed to car-config with each call",
        "_*": "private helpers a test reaches into: the reference's own",
    },
    note="seat coreproxy-settings: `Paths` is a subclass of the reference's whose attributes and methods are car-config's "
         "(rebuilt from the object's own attributes at each call, so no copy of the home is held), and the settings "
         "loaders read and write the file through car-policy",
)
MODULES["codex_auto_resume.managed"] = Row(
    "coreproxy-settings",
    forwards={name: "settings.managed_" + name for name in (
        "parse", "fields", "ceilings", "clamp", "admit", "quiet_sources", "quiet_window")},
    waits={
        "Managed": "the frozen dataclass itself (its `active` and `codes` are its own fields read): the reference's data, "
                   "carried to and from car-policy as its seven fields",
        "NONE": "the reference's data",
        "_*": "private helpers a test reaches into: the reference's own",
    },
    note="seat coreproxy-settings: the administrator's policy keys read, clamped and admitted by car-policy",
)
MODULES["codex_auto_resume.ownvalues"] = Row(
    "coreproxy-settings",
    forwards={"amount": "settings.own_amount", "canonical": "settings.own_canonical", "coerce": "settings.own_coerce",
              "published": "settings.own_published", "pattern": "settings.own_pattern"},
    waits={
        "spell": "takes a measure (a number or a set of days) the reference's callers hold: its own, a pure formatter "
                 "no Rust crate call is asked for here",
        "coercer": "returns a closure over the spec (`coerce` is forwarded; the closure the reference's table holds)",
        "Own": "the NamedTuple itself: the reference's data, carried by the field it is the spec of",
        "_*": "private helpers a test reaches into: the reference's own",
    },
    note="seat coreproxy-settings: what a field takes of a person's own, decided by car-policy (a spec is carried by the "
         "field of settings.OWN it belongs to)",
)
MODULES["codex_auto_resume.control.policy"] = Row(
    "coreproxy-settings",
    forwards={"SettingsMixin": "settings.SettingsMixin"},
    waits={
        "SettingsMixin.settings_path": "a property of `paths`, the reference's own (Paths is forwarded)",
        "SettingsMixin.managed": "asked back by the world at each call: the test's own policy keys (`managed_policy`)",
        "SettingsMixin.validated_text": "a static method built on the forwarded `settings.validate_update`; car-control's "
                                        "returns no text",
        "SettingsMixin._*": "private helpers (`_open`, `_strict_homes`, `_keep_unlisted_kinds`, `_observe_only`) a test "
                            "reaches into: the reference's own, and car-control opens its own store per call",
        "managed_policy": "the registry read of an installed copy: the world's `managed`, answered by the test's own",
        "set_aside": "a file move named by the clock and the home: the reference's own until car-control's `aside` has a "
                     "forwarder",
        "_prune_set_aside": "the reference's own",
    },
    note="seat coreproxy-settings: the settings methods of the control layer are car-control's, over the Paths the object "
         "holds and a world of this process's own answers; a plug of an edition's own is refused (the standard edition's "
         "NULL plug only)",
)
