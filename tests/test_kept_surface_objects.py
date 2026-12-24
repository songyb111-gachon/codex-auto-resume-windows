"""Two objects of the host's surfaces that outlived what they were for (v0.6.28), on the C# host (HostProbe.cs).

* A notification card that was made and then could not be put on the screen: its notice ends and the card goes, and the stack
  keeps nothing of it (src/gui/CardStack.cs Show; every other way a card goes already took it off the list).
* A window a screen reader asked about: once it is destroyed and nothing else holds it, its client object does not either
  (src/gui/SurfaceAccess.cs; v0.6.26 kept that object on the window itself, ui/popup/access.py's popup._access).

The card's window is made in SurfaceScreen's probe mode, never shown; the popup's is a message-only one.
"""
from __future__ import annotations

import os
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
for _path in (str(ROOT / "tests"), str(ROOT / "tests" / "rustdiff")):
    if _path not in sys.path:
        sys.path.insert(0, _path)

import surfacehost  # noqa: E402

if os.name == "nt":
    import test_host_notice_cards as cards  # noqa: E402  (module names: their classes are not collected here)
    import test_host_popup_access as reader  # noqa: E402

ON_HOST = unittest.skipUnless(os.name == "nt" and surfacehost.CSC.is_file(), "the host's surfaces need the in-box C# compiler")


@ON_HOST
class KeptObjectTests(unittest.TestCase):
    def test_a_card_that_could_not_be_shown_leaves_nothing_in_the_stack(self):
        click = cards.click_original
        made = {"where": cards._plain(click.CardTests.WHERE), "appearance": cards._plain(click.CardTests.LIGHT)}
        notice = cards.notice_event(click.build("interruption", click.EVENTS[0][1]))
        shown = surfacehost.SERVE.ask("card_stack", steps=[["show", 0.0, notice], ["kept", 0.0]], **made)
        self.assertEqual([step["returned"] for step in shown], [0, 1], "a card on the screen is in the list")
        steps = surfacehost.SERVE.ask("card_stack", steps=[["unplaced", 0.0, notice], ["kept", 0.0]], **made)
        self.assertIs(steps[0]["returned"], True, "the card was not shown")
        self.assertEqual([(name, fields["shown"]) for name, fields in steps[0]["posted"]], [("notice_complete", False)])
        self.assertEqual(steps[1]["returned"], 0)

    def test_a_window_a_screen_reader_asked_about_is_let_go_once_it_is_destroyed(self):
        core = reader.core_popup(reader.original.rows())
        made, _ = surfacehost.SERVE.ask("readers_kept")
        for _ in range(3):
            found = surfacehost.SERVE.ask("popup_reader", strings=reader.EN, core=core, origin=[-32000, -32000], steps=[])
            self.assertEqual(found["count"][0], 0, "the reader was answered")
        self.assertEqual(surfacehost.SERVE.ask("readers_kept"), [made + 3, 0])


if __name__ == "__main__":
    unittest.main()
