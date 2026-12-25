"""The icon's menu offers Open the popup, on the C# host (S6.4d4, P6-DESIGN 3.4 "window").

Twins of tests/test_tray_open_popup.py:

* ItemTests' three left: the originals' bodies through `super()`, the MENU_* numbers the host's (src/gui/TrayIcon.cs), the icon
  tests/rustdiff/hosticon.py's HostTray (its Windows menu the host's TrayMenu.NativeMenu, handed to the test's patched
  user32), and the letter that chooses an item the host's MenuPlan.Letter (hosticon.HostMenuKeys). The items they start
  from (tray.menu_items) and the drawn plan the parity compares with (popup.menu_layout) stay the reference's - or, under
  CODEX_AR_CORE=rust, the shim's - as test_host_icon_menu's parity twins have them; the language catalogs are the product's.
* OfferedTests: the icon's drawn menu opened by the host (`icon_steps` `menu`), the test's FakeDrawn asked; a popup that
  broke is the host icon's PopupFailed. On the host the icon's control layer is its IHostActions - every callback the
  reference called is an action posted through it - so the reference's icon with no control layer is the host's with no
  IHostActions (OfferedHostTray), and that one offers no popup (TrayIcon.PopupCanOpen: Actions != null && !PopupFailed).

* OpensTests (seat ui3): the originals' bodies through `super()`, the icon OpensHostTray - HostTray carrying the popup the
  host's icon made from one step to the next (`icon_steps` `popup_there`) and whether it breaks as it is shown (the test's
  FakePopup's `breaks`: the RecordingPopup's Show throws). Where the host made its popup (`popup_made`, as
  TrayIcon.PopupForClick makes it) the test's `popup.Popup` (FakePopup) is made with what the reference's click hands it,
  and every call the host made of its popup (show, on_select, hide, destroy) is made of that object; the host's popup is
  given the icon's own IHostActions, its log and its worker (read from TrayIcon.PopupForClick: the reference's control
  layer and Dashboard opener are both that one IHostActions on the host). CAR_PLAN_MUTATE (the mutation checks only):
  popupagain makes each call of the popup twice, popupholds never breaks it, popupmade makes one where the host made none,
  unfailed hands the host an icon with no failure shown.

Nothing is shown: the icon has no window and no shell icon, the drawn menu is the test's own object, and Windows' menu is
recorded, never made.
"""
from __future__ import annotations

import os
from pathlib import Path
import re
import sys
import unittest
import unittest.mock

ROOT = Path(__file__).resolve().parents[1]
for _path in (str(ROOT / "tests"), str(ROOT / "tests" / "rustdiff")):
    if _path not in sys.path:
        sys.path.insert(0, _path)

import hosticon  # noqa: E402
import surfacehost  # noqa: E402
import test_tray_open_popup as original  # noqa: E402  (a module name: its classes are not collected here)

ON_HOST = unittest.skipUnless(os.name == "nt" and surfacehost.CSC.is_file(), "the host's surfaces need the in-box C# compiler")


class OfferedHostTray(hosticon.HostTray):
    """The host's icon with IHostActions exactly where the reference's had a control layer."""

    def _actions(self):
        return self.control is not None


class TrayOnHost:
    """The reference tray package with its Tray and its MENU_* numbers the host's; everything else is the reference's."""

    def __init__(self, reference, tray_class=hosticon.HostTray):
        self._reference = reference
        self.Tray = tray_class
        for name, value in hosticon.menu_ids().items():
            setattr(self, name, value)

    def __getattr__(self, name):
        return getattr(self._reference, name)


class PopupOnHost:
    """The reference popup package with the menu's letter the host's MenuPlan.Letter."""

    def __init__(self, reference):
        self._reference = reference
        self.menu_letter = hosticon.HostMenuKeys.menu_letter

    def __getattr__(self, name):
        return getattr(self._reference, name)


def on_host(case, tray_class=hosticon.HostTray):
    for name, value in (("tray", TrayOnHost(original.tray, tray_class)), ("popup", PopupOnHost(original.popup))):
        patcher = unittest.mock.patch.object(original, name, value)
        patcher.start()
        case.addCleanup(patcher.stop)


@ON_HOST
class ItemOnHostTests(original.ItemTests):
    def setUp(self):
        on_host(self)

    def test_its_own_command_and_every_language_has_its_words(self):
        super().test_its_own_command_and_every_language_has_its_words()

    def test_the_drawn_menu_and_windows_menu_have_it_alike(self):
        super().test_the_drawn_menu_and_windows_menu_have_it_alike()

    def test_its_letter_reaches_it_in_every_language(self):
        super().test_its_letter_reaches_it_in_every_language()

    # the other two are routed by the shim (menu_items): not run again here
    test_it_is_right_after_open_dashboard = None
    test_without_a_popup_the_menu_is_what_it_was = None


@ON_HOST
class OfferedOnHostTests(original.OfferedTests):
    def setUp(self):
        on_host(self, OfferedHostTray)

    def test_it_is_offered_where_a_left_click_opens_a_popup(self):
        super().test_it_is_offered_where_a_left_click_opens_a_popup()

    def test_not_without_a_control_layer_or_after_the_popup_broke(self):
        super().test_not_without_a_control_layer_or_after_the_popup_broke()


class OpensHostTray(OfferedHostTray):
    """The host's icon with IHostActions where the reference had a control layer (OfferedHostTray), and the popup the
    host's icon made kept from one step to the next (seat ui3)."""

    def __init__(self, on_dashboard=None, pending_source=None, **given):
        super().__init__(**given)
        self.on_dashboard, self.pending_source = on_dashboard, pending_source
        self._popup, self._popup_failed = None, False

    def _state(self):
        rule = os.environ.get("CAR_PLAN_MUTATE")
        state = dict(super()._state(), popup_there=self._popup is not None,
                     popup_breaks=bool(getattr(self._popup, "breaks", False)) and rule != "popupholds")
        if rule == "unfailed":
            state["failed"] = False         # the mutation checks: the icon shows no failure to the host
        return state

    def _popup_for_click(self):
        self._step([["popup_for_click"]])
        return self._popup

    def _settle(self, found, state, menu):
        found = super()._settle(found, state, menu)
        made = int(found["popup_made"]) or (1 if os.environ.get("CAR_PLAN_MUTATE") == "popupmade" else 0)
        for unused in range(made):
            self._popup = original.popup.Popup(control=self.control, source=self.pending_source, strings=dict(self.strings),
                                               on_dashboard=self.on_dashboard, log=self.log)
        times = 2 if os.environ.get("CAR_PLAN_MUTATE") == "popupagain" else 1
        popup = self._popup
        for name in found["popup"] if popup is not None else ():
            for unused in range(times):
                try:
                    if name.startswith("on_select"):
                        popup.on_select(keyboard=name.endswith("keyboard"))
                    elif name in ("show", "hide", "destroy"):
                        getattr(popup, name)()
                except OSError:
                    pass                    # the host's popup broke as it was shown: the host's own handling is above
        if found["popup_failed"]:
            self._popup_failed = True
        if not found["popup_there"]:
            self._popup = None
        return found


@ON_HOST
class OpensOnHostTests(original.OpensTests):
    def setUp(self):
        patcher = unittest.mock.patch.object(original, "tray", TrayOnHost(original.tray, OpensHostTray))
        patcher.start()
        self.addCleanup(patcher.stop)
        super().setUp()

    def test_choosing_it_opens_the_popup_the_left_click_opens(self):
        source = (ROOT / "src" / "gui" / "TrayIcon.cs").read_text(encoding="utf-8")
        made = re.search(r"private ITrayPopup PopupForClick\(\).*?return Popup;", source, re.S)
        self.assertIsNotNone(made, "the host's icon makes the click's popup")
        self.assertIn("Log = Log, Actions = Actions, Worker = Worker", made.group(0))
        super().test_choosing_it_opens_the_popup_the_left_click_opens()

    def test_made_by_the_click_it_is_shown_again_never_toggled_closed(self):
        super().test_made_by_the_click_it_is_shown_again_never_toggled_closed()

    def test_from_the_drawn_menu_and_from_windows_menu(self):
        super().test_from_the_drawn_menu_and_from_windows_menu()

    def test_what_the_icon_shows_is_seen_as_a_click_sees_it(self):
        super().test_what_the_icon_shows_is_seen_as_a_click_sees_it()

    def test_a_popup_that_breaks_is_given_up_as_the_clicks_is(self):
        super().test_a_popup_that_breaks_is_given_up_as_the_clicks_is()

    def test_without_a_control_layer_nothing_is_made(self):
        super().test_without_a_control_layer_nothing_is_made()


if __name__ == "__main__":
    unittest.main()
