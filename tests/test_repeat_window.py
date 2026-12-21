"""The Dashboard's actions repeated offscreen, keeping nothing (tests/repeatcheck/repeatwindow.py; test_repeat_check is the
host's). The window is the pictures' render mode's: on no screen, answered from the pinned scratch installation."""
from __future__ import annotations

import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent / "repeatcheck"))
import repeatcheck  # noqa: E402
import repeatwindow  # noqa: E402


@unittest.skipUnless(sys.platform == "win32" and repeatcheck.test_host_shell.CSC.is_file(), "the in-box C# compiler is Windows'")
class Built(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        repeatcheck.lowered()
        scratch = tempfile.TemporaryDirectory(prefix="car-repeat-", ignore_cleanup_errors=True)
        cls.addClassCleanup(scratch.cleanup)
        cls.folder = Path(scratch.name)
        cls.exe = None if cls is PlantTests else repeatwindow.build(cls.folder)
        cls.task = repeatwindow.given(cls.folder)


class WindowTests(Built):
    def kept_nothing(self, action):
        found = repeatwindow.run(self.exe, self.task, action)
        self.assertEqual([], repeatwindow.judge(found), repeatcheck.line(found))
        return found

    def test_a_refresh_with_the_same_reply_keeps_nothing(self):
        found = self.kept_nothing("unchanged")
        self.assertEqual({"four seconds counting down", "reply read", "reply parsed", "snapshot applied and laid out", "drawn again"},
                         set(found["bytes a refresh"]))
        self.assertGreater(min(found["bytes a refresh"].values()), 0)
        # v0.6.28: what an answer that says nothing new cost most. Read again whole, it was 283 KB (PersistentBridge.Envelope);
        # "Last check" laying out the card, the grid and the page was 442 KB (SettingsForm.SteadyFact).
        self.assertLess(found["bytes a refresh"]["reply parsed"], 60000)
        self.assertLess(found["applied, part by part"]["the Overview's Last check, with the layout its new words ask for"], 220000)

    def test_last_check_written_the_short_way_is_placed_and_drawn_as_the_long_way_does(self):
        """Every age, words of more than one line, and back; in English and - read from the right - Arabic."""
        task = json.loads(self.task.read_text(encoding="utf-8"))
        task["forms"] = [task["forms"][0], repeatwindow.form(repeatwindow.answers("ar", False), "dark", "classic")]
        path = self.folder / "facts.json"
        path.write_text(json.dumps(task, ensure_ascii=False), encoding="utf-8")
        found = json.loads(repeatcheck.ended([str(self.exe), str(path), "facts", "1"], 600).stdout)
        self.assertEqual({"facts %d %s" % (form, page) for form in (0, 1) for page in ("overview", "diagnostics")}, set(found["calls"]))
        self.assertEqual([], found["differs"])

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

    def test_every_control_that_moves_by_a_timer_of_its_own_keeps_nothing(self):
        self.kept_nothing("widgets")

    def test_the_questions_and_the_dialogs_keep_nothing(self):
        self.kept_nothing("questions")

    def test_what_shows_itself_keeps_nothing_on_a_desktop_nobody_sees(self):
        """The tips, the menus, the lists, the confetti, the taskbar mark and the dialogs, shown (RepeatDesktop.cs)."""
        self.kept_nothing("shown")

    def test_all_of_it_in_a_random_order_keeps_nothing(self):
        found = self.kept_nothing("mixed")
        print("\nCAR_REPEAT_SEED=%d replays this order" % found["seed"], file=sys.stderr)

    def test_a_window_closed_while_it_makes_its_pages_ready_is_held_by_nothing_of_the_application_s(self):
        """v0.6.28: its idle handler and its message filter held a closed Dashboard until the next idle turn."""
        found = json.loads(repeatcheck.ended([str(self.exe), str(self.task), "closed", "1"], 600).stdout)
        self.assertEqual(found["before"] + 2, found["during"], "the idle handler and the filter")
        self.assertEqual(found["before"], found["left"])


class PlantTests(Built):
    """Faults put into a scratch copy of the window's sources; each must be found by its own action."""

    def test_each_planted_leak_is_found_and_named(self):
        exe = repeatwindow.build(self.folder, plant=True)
        for action, (_name, _there, _then, path) in repeatwindow.PLANTS.items():
            with self.subTest(action):
                times = repeatwindow.ACTIONS[action][0]
                wrong = repeatwindow.judge(repeatwindow.run(exe, self.task, action, 6 if action == "unchanged" else times))
                self.assertTrue([line for line in wrong if line.startswith(path)], wrong)

    def test_each_past_cause_put_back_is_found_by_the_same_check(self):
        exe = repeatwindow.build(self.folder, past=True)
        for action in ("questions", "unchanged"):
            with self.subTest(action):
                wrong = repeatwindow.judge(repeatwindow.run(exe, self.task, action, 6 if action == "unchanged" else None))
                print("\npast cause, %s: %s" % (action, wrong), file=sys.stderr)
                self.assertTrue([line for line in wrong if line.startswith(repeatwindow.PAST[action][3])], wrong)
        with self.subTest("closed"):
            found = json.loads(repeatcheck.ended([str(exe), str(self.task), "closed", "1"], 600).stdout)
            print("\npast cause, closed: %s" % found, file=sys.stderr)
            self.assertGreater(found["left"], found["before"])


if __name__ == "__main__":
    unittest.main()
