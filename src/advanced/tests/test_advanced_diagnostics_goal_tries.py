# ADVANCED-EDITION-CODE: in the advanced edition's tree, never the standard one's.
"""Goal continuation's tries on the Dashboard's Diagnostics page (v0.6.27 beta.2, #70; seat goaldiag).

GOAL-FALLBACK-DESIGN section 4 gives Diagnostics a row per version of Codex the Goal channel was tried on, under the
title "Goal continuation tries (M2b not measured)". The record was in the status's and the export's data (car-adv
surfaces.rs `goal_tries`) but no window drew it. Now the status carries `advanced.goal_tries` and the window puts one
card under Diagnostics' compatibility card (src/advanced/gui/AdvancedGoalTries.cs): its title once, one line per version
tried with each result kind in the catalog's words, and nothing at all - no card, no heading - with no try. A record
that cannot be read says so in one line. The lines carry a version, numbers, a result word and a time: no id and no
word of a conversation, whatever else the status's map holds (design F15).

The window is driven as the other page modules drive it (pagecase.py): never shown, its replies made by the test.
GUI test module: compiles real executables, so it runs on its own (gui_lock.sh, one module at a time).

    CODEX_AR_EDITION=advanced PYTHONPATH="src;src/advanced/src;tests" python -m unittest src/advanced/tests/test_advanced_diagnostics_goal_tries.py
"""
from __future__ import annotations

import copy
from pathlib import Path
import re
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

import advancedcase as ac  # noqa: E402
from advancedcase import ROOT  # noqa: E402
from pagecase import CSC, POWERSHELL, PageCase, snapshot  # noqa: E402
from codex_auto_resume import l10n  # noqa: E402
from codex_auto_resume_advanced import statement  # noqa: E402

KEY = "page.diagnostics.goal_tries."
ENGINES = ("codex-cli 0.167.0-alpha.3.2", "codex-cli 0.168.0-alpha.2", "codex-cli 0.169.0-alpha.1")
# Planted beside the record's own fields, as a status that carried more than it should would: none may reach a line.
SECRETS = {"thread_id": "deadbeef-aaaa-7bbb-8ccc-0123456789ab", "goal": "goal-0123456789abcdef",
           "queue_id": "queue-fedcba9876543210", "key": "c0ffee00c0ffee00c0ffee00c0ffee00",
           "conversation": "Please refactor the billing module", "path": "C:\\Users\\ExampleUser\\.codex"}
TRIES = {"window_seconds": 150, "engines": [
    dict({"engine": ENGINES[0], "worked": 0, "did_not": 0, "unknown": 1, "last": "unknown", "last_at": ac.NOW - 7200.0},
         **SECRETS),
    {"engine": ENGINES[1], "worked": 2, "did_not": 5, "unknown": 0, "last": "did_not", "last_at": ac.NOW - 90.5},
    {"engine": ENGINES[2], "worked": 3, "did_not": 0, "unknown": 0, "last": "worked", "last_at": ac.NOW - 30.0}],
    "pending": [{"key": SECRETS["key"], "goal": SECRETS["goal"]}]}
COUNTS = ((0, 0, 1, "unknown"), (2, 5, 0, "did_not"), (3, 0, 0, "worked"))
# Mirror.Embed's marks around each value in a sentence written right to left.
MARKS = re.compile("[\u202a-\u202e\u2066-\u2069\u200e\u200f]")


def reply(tries=None):
    shown = snapshot()
    if tries is not None:
        shown["status"]["advanced"]["goal_tries"] = copy.deepcopy(tries)
    return shown


def scenario(bridge, locale, *replies):
    script = PageCase.opening(bridge, locale)
    steps = [{"do": "snapshot", "reply": replies[0]}, {"do": "page", "name": "diagnostics"}]
    for each in replies:
        steps += [{"do": "snapshot", "reply": each}, {"do": "look"}]
    return locale, {"script": script, "steps": steps}, {}


def words(locale) -> dict:
    return statement.CATALOGS.words(locale)


@unittest.skipUnless(CSC.is_file() and POWERSHELL.is_file(), "needs the in-box compiler and PowerShell")
class PageTests(PageCase):
    @classmethod
    def scenario_en(cls, bridge):
        return scenario(bridge, "en", reply(TRIES))

    @classmethod
    def scenario_ko(cls, bridge):
        return scenario(bridge, "ko", reply(TRIES))

    @classmethod
    def scenario_ar(cls, bridge):
        return scenario(bridge, "ar", reply(TRIES))

    @classmethod
    def scenario_none(cls, bridge):
        # Never tried, then tried, then a status that carries none again (the record gone): no card, a card, no card.
        return scenario(bridge, "en", reply(), reply(TRIES), reply())

    @classmethod
    def scenario_unreadable(cls, bridge):
        return scenario(bridge, "en", reply({"window_seconds": 150, "engines": [], "unreadable": True}))

    def card(self, name, look=-1):
        result, _ = self.of(name)
        return result["looks"][look]["goal_tries"]

    def check_lines(self, locale, card):
        said = words(locale)
        self.assertEqual(card[0], said[KEY + "title"], "the title once, first")
        self.assertEqual(len(card), 1 + len(ENGINES), card)
        for line, engine, (worked, did_not, unknown, last) in zip(card[1:], ENGINES, COUNTS):
            plain = MARKS.sub("", line)
            pattern = re.escape(said[KEY + "row"])
            for name, value in (("engine", engine), ("worked", worked), ("did_not", did_not), ("unknown", unknown),
                                ("last", said[KEY + "last." + last])):
                pattern = pattern.replace(re.escape("{%s}" % name), re.escape(str(value)))
            pattern = pattern.replace(re.escape("{when}"), r"(\d\d\d\d-\d\d-\d\d )?\d\d:\d\d")
            self.assertRegex(plain, "^" + pattern + "$")
            self.assertNotIn("{", plain)

    def test_a_line_per_version_tried_with_each_result_in_the_person_s_words(self):
        for name, locale in (("scenario_en", "en"), ("scenario_ko", "ko"), ("scenario_ar", "ar")):
            with self.subTest(locale):
                self.check_lines(locale, self.card(name))

    def test_right_to_left_keeps_every_value_whole_in_its_own_run(self):
        card = self.card("scenario_ar")
        for line, engine in zip(card[1:], ENGINES):
            self.assertIn("\u202a" + engine + "\u202c", line)

    def test_no_try_no_card_and_no_heading(self):
        result, _ = self.of("scenario_none")
        looks = [look["goal_tries"] for look in result["looks"]]
        self.assertIsNone(looks[0], "never tried")
        self.check_lines("en", looks[1])
        self.assertIsNone(looks[2], "the status carries none again")

    def test_an_unreadable_record_says_so_in_one_line(self):
        said = words("en")
        self.assertEqual(self.card("scenario_unreadable"), [said[KEY + "title"], said[KEY + "unreadable"]])

    def test_no_id_and_no_word_of_a_conversation_reaches_a_line(self):
        for name in ("scenario_en", "scenario_ko", "scenario_ar"):
            joined = "\n".join(self.card(name))
            for value in SECRETS.values():
                with self.subTest(name=name, value=value):
                    self.assertNotIn(value, joined)


class WordsTests(unittest.TestCase):
    """The words exist in every language the edition ships, each its own, with the design's placeholders."""

    PLACES = {"title": set(), "row": {"engine", "worked", "did_not", "unknown", "last", "when"},
              "last.worked": set(), "last.did_not": set(), "last.unknown": set(), "unreadable": set()}

    def test_every_shipped_language_says_them_in_its_own_words(self):
        english = words("en")
        self.assertEqual(english[KEY + "title"], "Goal continuation tries (M2b not measured)")
        self.assertEqual(english[KEY + "row"],
                         "{engine}: worked {worked}, did not work {did_not}, unknown {unknown}; last: {last}, {when}")
        self.assertEqual(len(l10n.LOCALES), 22)
        for locale in l10n.LOCALES:
            said = words(locale)
            for name, places in self.PLACES.items():
                with self.subTest(locale=locale, key=name):
                    value = said[KEY + name]
                    self.assertTrue(value.strip())
                    self.assertEqual(set(l10n.placeholders(value)), places)
                    if locale != "en":
                        self.assertNotEqual(value, english[KEY + name])


class SourceTests(unittest.TestCase):
    def test_the_card_joins_from_the_snapshot_and_the_standard_window_holds_none_of_it(self):
        page = (ROOT / "src" / "advanced" / "gui" / "AdvancedPage.cs").read_text(encoding="utf-8")
        self.assertEqual(page.count("GoalTriesApplied(reply);"), 1)
        self.assertIn("src/advanced/gui/AdvancedGoalTries.cs",
                      (ROOT / "src" / "advanced" / "gui" / "window.sources").read_text(encoding="utf-8").splitlines())
        for path in (ROOT / "src" / "gui").glob("*.cs"):
            text = path.read_text(encoding="utf-8")
            with self.subTest(path.name):
                self.assertNotIn("goal_tries", text)
                self.assertNotIn("GoalTries", text)


if __name__ == "__main__":
    unittest.main()
