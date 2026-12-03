"""The icon hosting the notification cards, and a card's entrance and surface, as tests/test_tray_cards.py's IconHostTests and
EntranceTests drive them, answered by the C# host (seat ui6, P6-DESIGN 3.4 "window").

* `HostCardTray` takes what IconHostTests hand the reference `tray.Tray` (icon_path, strings, inbox, log) and answers
  `start`, `stop`, `_cards` and `_thread.is_alive()` by `icon_live` questions of tests/rustdiff/HostProbe.cs: the host's
  TrayIcon started for real on a thread of its own (as tests/rustdiff/hostlive.py's HostLiveTray), with the watcher's inbox
  where the test handed one (TrayIcon.Inbox: HostCards makes the real CardStack by its own Create, a message-only window).
  What the host posts is what the watcher's inbox hears: `cards_attached` attaches the test's inbox (the wake the host's
  own: a notice posted is taken on its thread), `cards_detached` detaches it; its log lines go to the test's `log`. A card
  stack the test made refuse (it patches notice_window.CardStack) is made and asked to create here, and the host's stack
  refuses with that class (`cards_raise`).
* `HostEntranceStack` stands in for notice_window.CardStack in the entrance test: the host's CardStack (`card_entrance`) with
  the test's place and look, its clock answered in order from the test's own clock, one notice shown (the core's `notice`
  event, as tests/test_host_card_focus.py's notice_event makes it); the card answers its motion's since and phase, whether
  it was seen, and the first frame it pushed (`_pushed`, the host's key x,y,alpha,scale,level).
* `HostSurface` stands in for notice_window._Surface: the host's CardSurface made over a layer of the test's size
  (`card_surface`), and the compositing quality GDI+ reads back from its graphics handed to the test's own GDI+
  (`card_win32._dll("gdiplus").GdipSetCompositingQuality`) - the call the test records.

Every window here is the host's, as the originals' are the reference's: the icon in the notification area exactly as the
original adds its own, removed in the test's teardown; the cards' windows never shown. Inside gui_lock.sh, never a dialog.
"""
from __future__ import annotations

import surfacehost
from hostlive import HostLiveTray, plain
from codex_auto_resume import notice_window
from codex_auto_resume.ui.card import win32 as card_win32

REFERENCE_STACK = notice_window.CardStack
REFERENCE_SURFACE = notice_window._Surface


def _mutated(name: str) -> bool:
    """CAR_CARDWIRE_MUTATE (mutation checks only): `noattach` - the host's cards_attached is not heard; `nodetach` - its
    cards_detached is not heard; `nolog` - its log lines are not handed on; `since` - the motion's since read one ms
    early; `quality` - the quality handed on one higher."""
    import os
    return name in os.environ.get("CAR_CARDWIRE_MUTATE", "").split(",")


class _Cards:
    """The icon's card host as the test reads it: the inbox it hosts."""

    def __init__(self, inbox):
        self.inbox = inbox


class HostCardTray(HostLiveTray):
    """The reference `tray.Tray` as IconHostTests drives it, over `icon_live` with the inbox."""

    def __init__(self, icon_path=None, strings=None, inbox=None, log=None, **unused):
        super().__init__(icon_path=icon_path, strings=strings)
        self._icon = None if icon_path is None else str(icon_path)
        self._inbox, self._log = inbox, log or (lambda line: None)
        self._heard, self._logged, self._state = 0, 0, None

    def _refusal(self):
        """The class the test's own card stack refuses with, where it put one in place of the reference's."""
        stack = notice_window.CardStack
        if stack is REFERENCE_STACK:
            return None
        try:
            stack(log=self._log).create()
        except Exception as exc:
            return type(exc).__name__
        raise AssertionError("the host is handed only a card stack that refuses")

    def start(self):
        fields = {"inbox": self._inbox is not None}
        refused = self._refusal() if self._inbox is not None else None
        if refused:
            fields["cards_raise"] = refused
        state = surfacehost.SERVE.ask("icon_live", op="start", icon=self._icon, strings=self._strings, **fields)
        self._id = int(state["id"])
        from hostlive import _Thread
        self._thread = _Thread(self)
        HostLiveTray.started.append(self)
        self._hear(state)
        return bool(state["started"])

    def stop(self):
        if self._id is None:
            return
        state = surfacehost.SERVE.ask("icon_live", op="stop", id=self._id)
        self._hear(state)
        if not state["alive"] and self in HostLiveTray.started:
            HostLiveTray.started.remove(self)

    def _read(self):
        state = surfacehost.SERVE.ask("icon_live", op="read", id=self._id)
        self._hear(state)
        return state

    def _hear(self, state):
        """What the host posted and logged since the last answer, heard as the watcher and the test hear it."""
        self._state = state
        for name, _fields in state.get("posted", [])[self._heard:]:
            if self._inbox is None:
                continue
            if name == "cards_attached" and not _mutated("noattach"):
                self._inbox.attach(lambda: True)
            elif name == "cards_detached" and not _mutated("nodetach"):
                self._inbox.detach()
        self._heard = len(state.get("posted", []))
        for line in state.get("logs", [])[self._logged:]:
            if not _mutated("nolog"):
                self._log(line)
        self._logged = len(state.get("logs", []))

    @property
    def _cards(self):
        return _Cards(self._inbox) if self._read()["cards"] else None


class TrayOnHost:
    """The reference tray package with its Tray the host's icon; everything else is the reference's."""

    def __init__(self, reference):
        self._reference = reference
        self.Tray = HostCardTray

    def __getattr__(self, name):
        return getattr(self._reference, name)


# ------------------------------------------------------------------ the entrance
class _Motion:
    def __init__(self, answer):
        self.since = float(answer["since"]) - (1.0 if _mutated("since") else 0.0)
        self.phase = answer["phase"]


class HostEntranceCard:
    def __init__(self, answer):
        self.motion = _Motion(answer)
        self.seen = bool(answer["seen"])
        pushed = answer.get("pushed")
        if pushed is None:
            self._pushed = None
        else:
            x, y, alpha, scale, level = pushed.split(",")
            self._pushed = (int(x), int(y), float(alpha), float(scale), int(level))


class HostEntranceStack:
    """notice_window.CardStack as EntranceTests' entrance test makes it: the host's CardStack over `card_entrance`."""

    DRAWS = 64

    def __init__(self, clock=None, locate=None, appearance=None, on_complete=None, worker=None, **unused):
        self.clock, self.locate, self.appearance = clock, locate, appearance

    def create(self):
        return self

    def show(self, notice):
        from test_host_card_focus import notice_event
        answers = []
        for _ in range(self.DRAWS):
            try:
                answers.append(float(self.clock()))
            except StopIteration:
                break
        answer = surfacehost.SERVE.ask("card_entrance", clock=answers, where=plain(self.locate()),
                                       appearance=plain(self.appearance()), notice=notice_event(notice))
        return HostEntranceCard(answer) if answer["card"] else None

    def destroy(self):
        pass


class HostSurface:
    """notice_window._Surface(layer) as the blending test enters it: the host's CardSurface over a layer of its size."""

    def __init__(self, layer):
        self._layer = layer

    def __enter__(self):
        answer = surfacehost.SERVE.ask("card_surface", width=int(self._layer.width), height=int(self._layer.height))
        quality = int(answer["quality"]) + (1 if _mutated("quality") else 0)
        card_win32._dll("gdiplus").GdipSetCompositingQuality(self._layer.bits, quality)
        return self

    def __exit__(self, *unused):
        return False
