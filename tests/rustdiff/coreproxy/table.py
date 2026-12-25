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


# area -> the car-harness module that serves it (src/rust/crates/car-harness/src/coreproxy_<area>.rs)
AREAS = {"store": "coreproxy_store.rs", "codex": "coreproxy_codex.rs", "settings": "coreproxy_settings.rs",
         "platform": "coreproxy_platform.rs"}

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
    "codex_auto_resume.poweraction": Row(
        "coreproxy-platform",
        forwards={"read_document": "platform.power_read_document", "blank": "platform.power_blank",
                  "view": "platform.power_view", "for_tasks": "platform.power_for_tasks",
                  "choice_problem": "platform.power_choice_problem", "is_member": "platform.power_is_member",
                  "is_open": "platform.power_is_open", "classify": "platform.power_classify",
                  "met": "platform.power_met", "newest": "platform.power_newest", "decide": "platform.power_decide",
                  "judge_activity": "platform.power_judge_activity",
                  "judge_presence": "platform.power_judge_presence",
                  "countdown_holds": "platform.power_countdown_holds"},
        waits={
            "members": "the reference's own list comprehension over `is_member`, which is forwarded (no case of its own)",
            "Facts": "the reference's dataclass: `decide`'s forward sends its fields (platform.py `_fields`)",
            "Decision": "the reference's dataclass: `decide`'s answer is built as one (platform.py `_decision`)",
        },
        note="seat coreproxy-platform: every pure step of the power action's decision is car-policy's (car-harness "
             "policy.rs `power.*` through coreproxy_platform.rs); the constants and the vocabulary are the reference's data",
    ),
    "codex_auto_resume.power": Row(
        "coreproxy-platform",
        forwards={"keep_awake": "platform.sleep_keep_awake", "awake_cap": "platform.sleep_awake_cap",
                  "sleep_threshold": "platform.sleep_sleep_threshold",
                  "waits_for_network": "platform.sleep_waits_for_network", "listens": "platform.sleep_listens",
                  "asleep": "platform.sleep_asleep", "fell_due": "platform.sleep_fell_due",
                  "waiting": "platform.sleep_waiting", "wants_awake": "platform.sleep_wants_awake"},
        waits={
            "_values": "a private helper of the reference's, called by none of the forwards",
        },
        note="seat coreproxy-platform: the keep-awake and after-sleep reads are car-policy's (car-harness classify.rs "
             "`power.*` in leaves.batch, through coreproxy_platform.rs)",
    ),
    "codex_auto_resume.notify": Row(
        "coreproxy-platform",
        forwards={"headline": "surface.notify_headline", "scheduled_content": "surface.notify_scheduled_content",
                  "objection_content": "surface.notify_objection_content",
                  "objection_message": "surface.notify_objection_message",
                  "cancelled_content": "surface.notify_cancelled_content",
                  "starting_content": "surface.notify_starting_content",
                  "resumed_content": "surface.notify_resumed_content",
                  "attempt_failed_content": "surface.notify_attempt_failed_content",
                  "stopped_content": "surface.notify_stopped_content",
                  "not_resumed_content": "surface.notify_not_resumed_content",
                  "not_resumed_message": "surface.notify_not_resumed_message",
                  "held_message": "surface.notify_held_message", "needs_you_label": "surface.notify_needs_you_label",
                  "needs_you_message": "surface.notify_needs_you_message",
                  "needs_you_content": "surface.notify_needs_you_content", "slept_for": "surface.notify_slept_for",
                  "after_sleep_content": "surface.notify_after_sleep_content",
                  "memory_content": "surface.notify_memory_content",
                  "near_limit_content": "surface.notify_near_limit_content",
                  "update_offered_content": "surface.notify_update_offered_content",
                  "restart_gave_up_content": "surface.notify_restart_gave_up_content",
                  "power_grace_content": "surface.notify_power_grace_content",
                  "power_content": "surface.notify_power_content"},
        waits={
            "show": "starts the toast's PowerShell (pwsh): a process a test stubs in Python; car-surface's show runs "
                    "behind CAR_NO_REAL_TOAST and could not meet the test's stub",
            "show_content": "show's arguments from a content: calls show",
            "aumid": "reads the registry's AUMID: a Windows read the tests patch",
            "scheduled": "show_content of a forwarded content (and the same for every toast's own sender)",
            "_local_time": "the reference's private helper; the forwarded contents use car-surface's own clock",
        },
        note="seat coreproxy-platform: what every toast says is car-surface's (car-harness surface.rs `notify.*` "
             "through coreproxy_platform.rs), in the locale the reference speaks then (surface.py `_spoken`)",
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

# Seat watchproxy (plans/v0627-rust/WATCHPROXY.md): the watcher side. Group 1, the catalogs: l10n is car-words' own
# (tests/rustdiff/coreproxy/words.py) through the platform area's `call`.
MODULES["codex_auto_resume.l10n"] = Row(
    "watchproxy",
    forwards={name: "words.l10n_" + name.lstrip("_") for name in (
        "_windows_preferred", "preferred_languages", "from_system", "resolve", "current", "catalog", "text", "fill",
        "messages", "placeholders", "available", "normalize", "right_to_left", "first_strong", "embedded",
        "offered_endonyms")},
    waits={
        "set_preference": "the process's Interface language: the module global (`_preference`) a test sets; its "
                          "`current` is forwarded, handed the global as it is at the call",
        "preference": "reads that module global",
        "message": "`text(\"msg.\" + key, current(environ))`: both forwarded",
        "read_catalog": "reads a file a test names (its own catalogs' directory)",
        "_read": "a private helper of `catalog` (forwarded)",
        "_no_duplicates": "a private helper of `read_catalog`",
        "CatalogError": "the reference's exception class",
        "Locale": "the vocabulary's enum, the reference's data",
    },
    note="seat watchproxy: the catalogs, the language a process speaks and the direction of a value are car-words' "
         "(car-harness leaves/words.rs `words.*` and `l10n.*` in leaves.batch) and the Windows probe car-platform's "
         "(coreproxy_words.rs), through coreproxy_platform.rs; a test's own catalogs are refused",
)

# Group 2, the control mixins: the methods control.py MIXINS names are car-control's (coreproxy_control.rs).
AREAS["control"] = "coreproxy_control.rs"
_WATCH_NOTE = ("seat watchproxy: the methods control.py MIXINS names are car-control's `Control`, built per call over the "
               "Paths the object holds and a world of the test's own answers (settings.py `_world`, plus the object's "
               "own watcher_running() and WakeEvent answer where the reference reads them); a plug of the edition's own "
               "where the reference asks it, a source other than a LocalSource the codex area opened and a value JSON "
               "cannot carry are refused, never converted")
MODULES["codex_auto_resume.control.actions"] = Row(
    "watchproxy",
    forwards={"ActionsMixin": "control.Mixin"},
    waits={
        "ActionsMixin.rescan_pending": "takes the test's own judge (a callable): asked back over the pipe in a later "
                                       "step, never decided in Python",
        "ActionsMixin.set_project_rule": "reads the project through the test's own source (codex.LocalSource): "
                                         "car-control reads its own; a later step hands it the source's home",
        "ActionsMixin._*": "private helpers (`_not_checked`, `_postpone_until`, `_bound_record`, `_project_of`, "
                           "`_ask_usage_for_all`) a test reaches into: the reference's own",
        "_reads_usage": "a module function the window's tests read the rule of: the reference's own",
    },
    note=_WATCH_NOTE,
)
MODULES["codex_auto_resume.control.records"] = Row(
    "watchproxy",
    forwards={"RecordsMixin": "control.Mixin"},
    waits={
        "RecordsMixin._described": "a private helper a test reaches into: the reference's own",
        "_reader": "the labels' reader the other mixins share: the reference's own",
        "_other_homes": "the other Codex homes' reader: the reference's own",
    },
    note=_WATCH_NOTE,
)
MODULES["codex_auto_resume.control.seen"] = Row(
    "watchproxy",
    forwards={"SeenMixin": "control.Mixin"},
    waits={
        "SeenMixin._seen_file": "a private helper (with its cache on the object) a test reaches into: the reference's "
                               "own; car-control reads the file itself at each call",
        "SeenMixin._newest_failure": "a private helper: the reference's own",
        "unseen_failure": "the icon's pure rule over the store's marks: the reference's own (car-control has its twin)",
        "unseen_unconfirmed": "the icon's pure rule over the store's marks: the reference's own",
    },
    note=_WATCH_NOTE,
)
MODULES["codex_auto_resume.control.poweraction"] = Row(
    "watchproxy",
    forwards={"PowerActionMixin": "control.Mixin"},
    waits={
        "PowerActionMixin.power_options": "asks the power port (`power_port`, win/powerdown.py) a test replaces on its "
                                          "instance: car-control's port is car-platform's, which the test cannot reach",
        "PowerActionMixin.arm_power_action": "asks the same power port before it writes",
        "PowerActionMixin.power_port": "the Windows port itself: the reference's",
        "read_file": "the module function the watcher's afterwork reads with: the reference's own (the mixin's "
                     "`read_power_action` is forwarded)",
    },
    note=_WATCH_NOTE,
)
MODULES["codex_auto_resume.control.preview"] = Row(
    "watchproxy",
    forwards={"PreviewMixin": "control.Mixin"},
    waits={},
    note=_WATCH_NOTE,
)
MODULES["codex_auto_resume.control.tools"] = Row(
    "watchproxy",
    forwards={"ToolsMixin": "control.Mixin"},
    waits={
        "ToolsMixin.state_access": "asks Windows who may open the state folder (win/acl.py, which a test patches)",
        "ToolsMixin.host_app": "walks this PC's processes (win/kernel.py, which a test patches)",
        "ToolsMixin.show_demo": "starts the demo's toasts and window: a process a test stubs in Python",
        "LOG_LIMIT": "a constant: the reference's data",
    },
    note=_WATCH_NOTE,
)
