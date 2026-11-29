"""The icon hosting the notification cards, and a card's entrance and surface, on the C# host (seat ui6, P6-DESIGN 3.4 "window").

Twins of tests/test_tray_cards.py's IconHostTests (three) and EntranceTests (two): the originals' bodies through `super()`,
with what they make the host's (tests/rustdiff/hostcardwire.py):

* `tray.Tray` is HostCardTray - the host's TrayIcon started for real on a thread of its own (HostProbe.cs `icon_live`, as
  tests/test_host_tray_live.py's), hosting the card stack when it is handed the inbox (TrayIcon.Inbox, HostCards); what it
  posts (cards_attached, cards_detached) is what the test's inbox hears, its log lines the test's log, and a card stack the
  test made refuse is the host's refusal (TrayIcon.MakeCards throwing that class). The icon shows in the notification area
  exactly as the original's does, and is removed in the test's own teardown (and here any icon still up when it ends);
* `notice_window.CardStack` in the entrance test is the host's CardStack (`card_entrance`: probe mode, every card window
  made and never shown) with the test's clock, place and look; `notice_window._Surface` in the blending test is the host's
  CardSurface (`card_surface`), its GDI+ compositing quality read back and handed to the test's own GDI+.

IconHostTests' card-look test is not here: TrayIcon.CardLook asks Windows itself (SurfaceTheme's and TrayPlace's static
probes, no seam), where the original patches tray_popup's probes (surface_ledger.json says what it needs).
"""
from __future__ import annotations

import os
from pathlib import Path
import sys
import unittest
import unittest.mock

ROOT = Path(__file__).resolve().parents[1]
for _path in (str(ROOT / "tests"), str(ROOT / "tests" / "rustdiff")):
    if _path not in sys.path:
        sys.path.insert(0, _path)

import surfacehost  # noqa: E402

if os.name == "nt":
    import hostcardwire  # noqa: E402
    import hostlive  # noqa: E402
    import test_tray_cards as original  # noqa: E402  (a module name: its classes are not collected here)
    ICONS, ENTRANCE = original.IconHostTests, original.EntranceTests
else:
    ICONS = ENTRANCE = unittest.TestCase

ON_HOST = unittest.skipUnless(os.name == "nt" and surfacehost.CSC.is_file(), "the host's surfaces need the in-box C# compiler")


@ON_HOST
class IconHostOnHostTests(ICONS):  # noqa: F821
    def setUp(self):
        patcher = unittest.mock.patch.object(original, "tray", hostcardwire.TrayOnHost(original.tray))
        patcher.start()
        self.addCleanup(patcher.stop)
        self.addCleanup(self._no_icon_left)
        super().setUp()

    @staticmethod
    def _no_icon_left():
        for icon in list(hostlive.HostLiveTray.started):
            icon.stop()

    def test_an_icon_with_an_inbox_hosts_the_cards_and_lets_go_when_it_goes(self):
        super().test_an_icon_with_an_inbox_hosts_the_cards_and_lets_go_when_it_goes()

    def test_an_icon_without_an_inbox_hosts_nothing(self):
        super().test_an_icon_without_an_inbox_hosts_nothing()

    def test_a_stack_that_cannot_be_made_costs_the_card_only(self):
        super().test_a_stack_that_cannot_be_made_costs_the_card_only()

    # Not a twin (the module's words say why): the original's own method is not collected here.
    test_a_card_is_drawn_in_the_theme_and_motion_stored_now = None


@ON_HOST
class EntranceOnHostTests(ENTRANCE):  # noqa: F821
    def setUp(self):
        for name, stand_in in (("CardStack", hostcardwire.HostEntranceStack), ("_Surface", hostcardwire.HostSurface)):
            patcher = unittest.mock.patch.object(hostcardwire.notice_window, name, stand_in)
            patcher.start()
            self.addCleanup(patcher.stop)
        super().setUp()

    def test_a_card_s_entrance_starts_once_it_is_drawn(self):
        super().test_a_card_s_entrance_starts_once_it_is_drawn()

    def test_frames_are_blended_at_speed_as_the_popup_s_are(self):
        super().test_frames_are_blended_at_speed_as_the_popup_s_are()

    # On the host already (a routed test: notice_card.CardMotion is car-surface's under the shim), not a twin here.
    test_restarting_begins_the_life_at_the_moment_given = None


del ICONS, ENTRANCE


if __name__ == "__main__":
    unittest.main()
