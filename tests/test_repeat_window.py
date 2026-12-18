"""The Dashboard's actions repeated offscreen, keeping nothing (tests/repeatcheck/repeatwindow.py; test_repeat_check is the
host's). The window is the pictures' render mode's: on no screen, answered from the pinned scratch installation."""
from __future__ import annotations

from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent / "repeatcheck"))
import repeatcheck  # noqa: E402
import repeatwindow  # noqa: E402


@unittest.skipUnless(sys.platform == "win32" and repeatcheck.test_host_shell.CSC.is_file(), "the in-box C# compiler is Windows'")
class WindowTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        repeatcheck.lowered()
        scratch = tempfile.TemporaryDirectory(prefix="car-repeat-", ignore_cleanup_errors=True)
        cls.addClassCleanup(scratch.cleanup)
        cls.folder = Path(scratch.name)
        cls.exe = repeatwindow.build(cls.folder)
        cls.task = repeatwindow.given(cls.folder)

    def kept_nothing(self, action):
        found = repeatwindow.run(self.exe, self.task, action)
        self.assertEqual([], repeatwindow.judge(found), repeatcheck.line(found))
        return found

    def test_a_refresh_with_the_same_reply_keeps_nothing(self):
        found = self.kept_nothing("unchanged")
        self.assertEqual({"four seconds counting down", "reply read", "reply parsed", "snapshot applied and laid out", "drawn again"},
                         set(found["bytes a refresh"]))
        self.assertGreater(min(found["bytes a refresh"].values()), 0)

    def test_a_refresh_with_another_reply_keeps_nothing(self):
        self.kept_nothing("changed")

    def test_a_refresh_that_fails_keeps_nothing(self):
        self.kept_nothing("failed")

    def test_a_reply_later_than_the_next_refresh_keeps_nothing(self):
        self.kept_nothing("late")

    def test_every_page_shown_and_left_keeps_nothing(self):
        self.kept_nothing("pages")

    def test_a_window_opened_in_another_language_and_theme_keeps_what_is_known_and_no_more(self):
        self.kept_nothing("opened")

    def test_a_planted_leak_is_found_and_named(self):
        exe = repeatwindow.build(self.folder, plant=True)
        wrong = repeatwindow.judge(repeatwindow.run(exe, self.task, "unchanged", 6))
        self.assertTrue([line for line in wrong if line.startswith(repeatwindow.PLANT[3])], wrong)


if __name__ == "__main__":
    unittest.main()
