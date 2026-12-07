"""Seat coreproxy-platform (TESTS-RUST-DESIGN 8 row 3d), the surface half: what each toast says
(`codex_auto_resume.notify`'s `*_content` and message functions) is car-surface's notify, through car-harness
`coreproxy.platform.call` with the family `surface` (surface.rs `notify.*`, diffs_surface_notify's cases).

A notice's words are in the locale the reference would speak at that moment: the forward sends `l10n.current()` - the
reference's own choice, the settings' and Windows' languages as the test arranged them - as the case's first argument
(surface.rs `speak`), and car-surface says the rest. `show`, `show_content` and the toast's PowerShell stay the
reference's (table.py `waits`): they start a process, which a test stubs in Python.

A content's `more` crosses as lists; the reference's are (label, uri) tuples, and are given back as such.
"""
from __future__ import annotations

from .platform import Forward
from .store import plain


def _spoken(values, module):
    """[locale, *arguments]: the locale the reference speaks now, then the arguments as JSON."""
    return [module.l10n.current()] + [plain(value) for value in values]


def _content(value, module):
    if isinstance(value, dict) and isinstance(value.get("more"), list):
        value = dict(value, more=[tuple(item) if isinstance(item, list) else item for item in value["more"]])
    return value


def _spoken_forward(case, content=False):
    return Forward("surface", case, encode=_spoken, decode=_content if content else None)


# notify function -> surface.rs case, and whether the answer is a toast's content
NOTIFY = {
    "headline": ("notify.headline", False),
    "scheduled_content": ("notify.scheduled", True),
    "objection_content": ("notify.objection", True),
    "objection_message": ("notify.objection_message", False),
    "cancelled_content": ("notify.cancelled", True),
    "starting_content": ("notify.starting", True),
    "resumed_content": ("notify.resumed", True),
    "attempt_failed_content": ("notify.failed", True),
    "stopped_content": ("notify.stopped", True),
    "not_resumed_content": ("notify.not_resumed", True),
    "not_resumed_message": ("notify.not_resumed_message", False),
    "held_message": ("notify.held", False),
    "needs_you_label": ("notify.needs_label", False),
    "needs_you_message": ("notify.needs_message", False),
    "needs_you_content": ("notify.needs", True),
    "slept_for": ("notify.slept", False),
    "after_sleep_content": ("notify.after_sleep", True),
    "memory_content": ("notify.memory", True),
    "near_limit_content": ("notify.near", True),
    "update_offered_content": ("notify.update", True),
    "restart_gave_up_content": ("notify.restart", True),
    "power_grace_content": ("notify.grace", True),
    "power_content": ("notify.power", True),
}

for _name, (_case, _is_content) in NOTIFY.items():
    globals()["notify_" + _name] = _spoken_forward(_case, _is_content)

FORWARDED = tuple("notify." + name for name in NOTIFY)
