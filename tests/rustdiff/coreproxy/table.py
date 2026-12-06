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
AREAS = {"store": "coreproxy_store.rs", "platform": "coreproxy_platform.rs"}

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
