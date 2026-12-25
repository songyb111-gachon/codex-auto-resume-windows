"""The advanced edition's Dashboard repeated offscreen, keeping nothing: its own page refreshed, and every page shown in turn
(tests/repeatcheck/repeatwindow.py, RepeatAdvanced.cs; tests/test_repeat_window.py is the standard window's)."""
from __future__ import annotations

import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[3]
for _path in (str(ROOT / "tests" / "repeatcheck"), str(ROOT / "tests"), str(ROOT / "src" / "advanced" / "src"), str(ROOT / "src"), str(ROOT / "scripts" / "build")):
    if _path not in sys.path:
        sys.path.insert(0, _path)

import repeatcheck  # noqa: E402
import repeatwindow  # noqa: E402


@unittest.skipUnless(sys.platform == "win32" and repeatcheck.test_host_shell.CSC.is_file(), "the in-box C# compiler is Windows'")
class AdvancedWindowTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        repeatcheck.lowered()
        scratch = tempfile.TemporaryDirectory(prefix="car-repeat-", ignore_cleanup_errors=True)
        cls.addClassCleanup(scratch.cleanup)
        folder = Path(scratch.name)
        cls.exe = repeatwindow.build(folder, advanced=True)
        cls.task = repeatwindow.given(folder, "advanced", advanced=True)

    def test_the_advanced_page_and_the_pages_keep_nothing(self):
        for action, times in (("unchanged", 6), ("pages", 2)):
            with self.subTest(action=action):
                found, wrong = repeatwindow.settled(self.exe, self.task, action, times)
                self.assertEqual([], wrong, repeatcheck.line(found))

    def test_every_wait_of_the_edition_s_cards_keeps_nothing(self):
        found, wrong = repeatwindow.settled(self.exe, self.task, "waits")
        self.assertEqual([], wrong, repeatcheck.line(found))
        for name in repeatwindow.NATIVE:
            self.assertEqual(sum(found["native"][name]), found["growth"][name][1])

    def test_a_native_leak_of_683_bytes_per_round_of_waits_is_found(self):
        with patch.dict(os.environ, CAR_REPEAT_WAITS_LEAK="683"):
            found, wrong = repeatwindow.settled(self.exe, self.task, "waits")
        self.assertTrue(any(line.startswith("heap grew by ") for line in wrong), (wrong, found["native"]))


if __name__ == "__main__":
    unittest.main()
