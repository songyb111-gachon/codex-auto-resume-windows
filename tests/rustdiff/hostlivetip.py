"""The icon's card with its real window, as tests/test_tray_tip_messages.py LiveCardTests make it, answered by the C# host's
TipCard (seat ui4, P6-DESIGN 3.4 "window").

`HostLiveTip` takes the reference `tipcard.TipCard`'s arguments (content, held, log, days) and answers what LiveCardTests
do to it - `show`, `hide`, `destroy`, `visible`, `hwnd`, `text`, `_plan["size"]`, `_fade` - by `popup_live` questions
(`tip_new`, `tip_do`) of tests/rustdiff/HostProbe.cs: a TipCard with its real window on the host's held thread, as the
reference makes its own on the test's. The window rule is the original's: the test's far-off screen (its patched
`tipcard.tip_screen`, read here as the reference reads it in show and handed to the host as the card's screen), shown with
SW_SHOWNOACTIVATE, destroyed in the test's own teardown (`destroy`), inside gui_lock.sh, never a dialog.

What the test hands is the host's to read: `content()` (the parts as tooltip_parts holds them, the snapshot, the strings,
with the catalog's locale and letters as the core hands them, popup.locale_of and fonts._letters) and `held()` are asked as
each question goes. The original's `_pump(seconds)` pumps the test's own thread; its twin pumps the host's (`pump`), where the
card's own timers (tick, watch, fade) run.

Mutation checks (CAR_PLAN_MUTATE, never set otherwise): `tipnoscreen` hands the host the screen one pixel higher, `tipslow`
pumps the host for a tenth of the time asked, `tipfadeon` hides with a fade where the test asked for at once.
"""
from __future__ import annotations

import os

import surfacehost
from codex_auto_resume.ui import popup
from codex_auto_resume.ui.popup import fonts
from codex_auto_resume.ui.tray import tipcard

LIVE = []


def _mutated(rule):
    return rule in (os.environ.get("CAR_PLAN_MUTATE") or "").split(",")


class HostLiveTip:
    def __init__(self, content=None, held=None, log=None, days=False, **unused):
        self._content, self._held, self._log = content, held or (lambda: False), log or (lambda *unused: None)
        self._state = surfacehost.SERVE.ask("popup_live", op="tip_new", **self._given())
        self._logged = 0
        LIVE.append(self)

    # ------------------------------------------------------------------ what the reference reads
    @property
    def hwnd(self):
        return int(self._state["hwnd"]) or None

    @property
    def visible(self):
        return bool(self._state["visible"])

    @property
    def text(self):
        return self._state["text"]

    @property
    def _plan(self):
        size = self._state["size"]
        return None if size is None else {"size": tuple(int(n) for n in size)}

    @property
    def _fade(self):
        return self._state["fade"]

    # ------------------------------------------------------------------ what the icon asks
    def show(self, icon=None, point=None):
        screen = dict(tipcard.tip_screen(icon=icon, point=point))
        if _mutated("tipnoscreen"):
            screen["work"] = tuple(screen["work"][:3]) + (screen["work"][3] - 1,)
        box = screen.get("box")
        screen = {"box": None if box is None else [int(n) for n in box], "work": [int(n) for n in screen["work"]],
                  "monitor": [int(n) for n in screen["monitor"]], "dpi": float(screen["dpi"])}
        self._do(["screen", screen], ["show", None if point is None else [int(n) for n in point]])

    def hide(self, at_once=True):
        self._do(["hide", bool(at_once) and not _mutated("tipfadeon")])

    def destroy(self):
        if self in LIVE:
            LIVE.remove(self)
            self._do(["destroy"])

    def pump(self, seconds):
        self._do(["pump", float(seconds) / (10 if _mutated("tipslow") else 1)])

    # ------------------------------------------------------------------ the questions
    def _given(self):
        given = {"held": bool(self._held())}
        if self._content is not None:
            parts, snapshot, strings = self._content()
            locale = popup.locale_of(strings)
            parts = dict(parts, line=[[text, bool(counts)] for text, counts in parts["line"]])
            given["content"] = [parts, dict(snapshot), dict(strings), locale, fonts._letters(locale)]
        return given

    def _do(self, *steps):
        self._state = surfacehost.SERVE.ask("popup_live", op="tip_do", id=self._state["id"], steps=list(steps),
                                            **self._given())
        for line in self._state["logs"][self._logged:]:
            self._log(line)
        self._logged = len(self._state["logs"])


def pump(seconds):
    """The original's `_pump`, on the host's held thread: every live card's messages for that long (one question)."""
    if LIVE:
        LIVE[0].pump(seconds)
