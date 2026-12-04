"""The first opening of the icon's popup on the C# host, before and after the core's snapshot (seat popfix, 2026-12-04).

The installed v0.6.27-alpha logged "tray popup message failed (KeyError)" at each click on its icon until the watcher's
next tick, and opened nothing meanwhile. The core hands the popup's view with every `snapshot` event (car-watcher
`update_tray`); the icon makes its popup only at the first click (TrayIcon.PopupForClick), and the view of a snapshot that
came while there was no popup went nowhere (TrayIcon.Update). The click's popup waited FIRST_READ_WAIT_MS for a read
(PopupWindow.Show), then presented a view it had never been given: View() was empty, and the layout's `vm["title"]` raised
KeyNotFoundException in WM_TIMER - every click again, until the next snapshot reached the popup.

The reference (ui/popup) read on its own worker thread at its first opening and opened within FIRST_READ_WAIT_MS, its
model's view always whole. Here:

* the view of the last snapshot is the icon's, and a popup made later is handed it at once: the first click opens the
  popup at once with the watcher's last read, and nothing is raised;
* with no snapshot yet at all, the first read's wait ends without drawing a view the window was never given and without
  raising; the popup opens as the first snapshot comes.

HostProbe.cs `popup_first`: a TrayIcon with no window and no shell icon, its popup a real PopupWindow over a message-only
window of the probe's - never shown (ShowWindow and the timers are records), nothing on the screen.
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
from codex_auto_resume import l10n  # noqa: E402
from codex_auto_resume.ui.popup.model import view_model  # noqa: E402

ON_HOST = unittest.skipUnless(os.name == "nt" and surfacehost.CSC.is_file(), "the host's surfaces need the in-box C# compiler")
NOW = 1_790_000_000.0
STATUS = {"watcher_running": True, "enabled": True, "watcher": {"ticking": True}, "pending": 0, "codes": {}}


def _plain(value):
    if isinstance(value, dict):
        return {str(key): _plain(item) for key, item in value.items()}
    if isinstance(value, (list, tuple)):
        return [_plain(item) for item in value]
    return value


def popup_field(strings):
    """The core's `popup` field of a snapshot after its read (car-watcher surface.rs `field`): a running watcher, nothing
    waiting."""
    return {"view": _plain(view_model([], STATUS, strings, NOW)), "menus": [], "read": True, "attention": False}


@ON_HOST
class FirstOpeningTests(unittest.TestCase):
    def setUp(self):
        self.strings = dict(l10n.catalog("en"))

    def ask(self, steps):
        return surfacehost.SERVE.ask("popup_first", strings=self.strings, now=NOW, steps=steps)

    def test_a_snapshot_before_the_popup_is_made_opens_it_at_the_first_click(self):
        field = popup_field(self.strings)
        found = self.ask([["update", {}, field], ["select"], ["timer_first"]])
        self.assertEqual(found["raised"], [], "nothing raised in the first read's wait")
        self.assertNotIn("tray popup message failed (KeyError)", found["logs"])
        clicked = found["steps"][1]
        self.assertEqual(clicked["made"], 1.0)
        self.assertTrue(clicked["visible"], "the click opens the popup with the watcher's last read, at once")
        self.assertFalse(clicked["pending"])
        self.assertEqual(clicked["state"], field["view"]["state"])
        self.assertEqual(clicked["light"], field["view"]["light"])

    def test_with_no_snapshot_yet_the_first_reads_wait_raises_nothing_and_the_snapshot_opens_it(self):
        field = popup_field(self.strings)
        found = self.ask([["select"], ["timer_first"], ["update", {}, field]])
        self.assertEqual(found["raised"], [], "the wait ends without drawing a view never given")
        waited, opened = found["steps"][1], found["steps"][2]
        self.assertFalse(waited["visible"])
        self.assertTrue(waited["pending"], "still waiting for the core's first read")
        self.assertTrue(opened["visible"], "the first snapshot opens it")
        self.assertEqual(opened["state"], field["view"]["state"])


if __name__ == "__main__":
    unittest.main()
