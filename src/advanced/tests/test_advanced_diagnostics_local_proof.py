# ADVANCED-EDITION-CODE: in the advanced edition's tree, never the standard one's.
"""What this PC proved of each narrowed feature, on the Dashboard's Diagnostics page (v0.6.27 beta.6; seat localproof).

NARROW-TRY-DESIGN section 3: "Diagnostics: one `local_proof` row per capability; the export carries the counts". The
narrowed features record what each of their tries came to on this computer, per version of Codex (localproof.json);
the status and the export carry it for the version in force as `local_proof` (car-adv surfaces.rs,
Arming::local_proof_view), for the features whose tries are recorded there alone (car-adv localproof.rs RECORDING, seat
b6fix: the account switch and parallel workers never write the file, so "none yet" of them would be false - they have no
entry, and the card, which names no feature of its own, has no line for them). The window puts one card under Diagnostics' compatibility card
(src/advanced/gui/AdvancedLocalProof.cs): its title once, one line per feature - the counts in goal continuation's result
words, or "none yet" - and nothing at all, no card and no heading, while the status carries none. A record that cannot
be read says so in one line. The lines carry a feature's name, numbers, a result word and a time: no id and no word of a
conversation, whatever else the status's map holds.

The window is driven as the other page modules drive it (pagecase.py): never shown, its replies made by the test.
GUI test module: compiles real executables, so it runs on its own (gui_lock.sh, one module at a time).

    CODEX_AR_EDITION=advanced PYTHONPATH="src;src/advanced/src;tests" python -m unittest src/advanced/tests/test_advanced_diagnostics_local_proof.py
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

KEY = "page.diagnostics.local_proof."
LAST = "page.diagnostics.goal_tries.last."
ENGINE = "codex-cli 0.171.0"
# Planted beside the record's own fields, as a status that carried more than it should would: none may reach a line.
SECRETS = {"thread_id": "deadbeef-aaaa-7bbb-8ccc-0123456789ab", "goal": "goal-0123456789abcdef",
           "queue_id": "queue-fedcba9876543210", "key": "c0ffee00c0ffee00c0ffee00c0ffee00",
           "conversation": "Please refactor the billing module", "path": "C:\\Users\\ExampleUser\\.codex"}


def entry(capability, verified, contradicted, unknown, last, last_at, **more):
    return dict({"capability": capability, "route": capability + ".route", "measurement": "mk", "standing": "unsettled",
                 "wide": False, "because": "not_yet", "verified": verified, "contradicted": contradicted,
                 "unknown": unknown, "last": last, "last_at": last_at}, **more)


PROVED = {"engine": ENGINE, "readable": True, "capabilities": [
    entry("reset_credit", 0, 0, 0, None, None),
    dict(entry("keep_going", 3, 0, 1, "unknown", ac.NOW - 7200.0), **SECRETS),
    entry("subagent_parent", 0, 1, 0, "contradicted", ac.NOW - 90.5),
    entry("prompt_queue", 2, 0, 0, "verified", ac.NOW - 30.0)],
    "pending": [{"key": SECRETS["key"], "goal": SECRETS["goal"]}]}
# Each line in order: the feature, then None for "none yet" or (worked, did not work, unknown, the result word's key).
LINES = (("reset_credit", None), ("keep_going", (3, 0, 1, "unknown")), ("subagent_parent", (0, 1, 0, "did_not")),
         ("prompt_queue", (2, 0, 0, "worked")))
TRIES = {"window_seconds": 150, "engines": [
    {"engine": ENGINE, "worked": 1, "did_not": 0, "unknown": 0, "last": "worked", "last_at": ac.NOW - 60.0}]}
# Mirror.Embed's marks around each value in a sentence written right to left.
MARKS = re.compile("[\u202a-\u202e\u2066-\u2069\u200e\u200f]")


def reply(proved=None, tries=None):
    shown = snapshot()
    if proved is not None:
        shown["status"]["advanced"]["local_proof"] = copy.deepcopy(proved)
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
        return scenario(bridge, "en", reply(PROVED))

    @classmethod
    def scenario_ko(cls, bridge):
        return scenario(bridge, "ko", reply(PROVED))

    @classmethod
    def scenario_ar(cls, bridge):
        return scenario(bridge, "ar", reply(PROVED))

    @classmethod
    def scenario_none(cls, bridge):
        # Nothing seen, then something, then a status that carries none again (the record gone): no card, a card, none.
        return scenario(bridge, "en", reply(), reply(PROVED), reply())

    @classmethod
    def scenario_unreadable(cls, bridge):
        return scenario(bridge, "en", reply({"engine": ENGINE, "readable": False, "capabilities": []}))

    @classmethod
    def scenario_beside_goal_tries(cls, bridge):
        return scenario(bridge, "en", reply(PROVED, TRIES))

    def look(self, name, look=-1):
        result, _ = self.of(name)
        return result["looks"][look]

    def card(self, name, look=-1):
        return self.look(name, look)["local_proof"]

    def check_lines(self, locale, card):
        said = words(locale)
        self.assertEqual(card[0], said[KEY + "title"], "the title once, first")
        self.assertEqual(len(card), 1 + len(LINES), card)
        for line, (capability, counts) in zip(card[1:], LINES):
            plain = MARKS.sub("", line)
            feature = said["name." + capability]
            if counts is None:
                self.assertEqual(plain, said[KEY + "none_yet"].replace("{feature}", feature))
                continue
            worked, did_not, unknown, last = counts
            pattern = re.escape(said[KEY + "row"])
            for name, value in (("feature", feature), ("worked", worked), ("did_not", did_not),
                                ("unknown", unknown), ("last", said[LAST + last])):
                pattern = pattern.replace(re.escape("{%s}" % name), re.escape(str(value)))
            pattern = pattern.replace(re.escape("{when}"), r"(\d\d\d\d-\d\d-\d\d )?\d\d:\d\d")
            self.assertRegex(plain, "^" + pattern + "$")
            self.assertNotIn("{", plain)

    def test_a_line_per_feature_with_its_counts_or_none_yet_in_the_person_s_words(self):
        for name, locale in (("scenario_en", "en"), ("scenario_ko", "ko"), ("scenario_ar", "ar")):
            with self.subTest(locale):
                self.check_lines(locale, self.card(name))

    def test_right_to_left_keeps_every_value_whole_in_its_own_run(self):
        card = self.card("scenario_ar")
        said = words("ar")
        for line, (capability, _counts) in zip(card[1:], LINES):
            name = said["name." + capability]
            # Mirror.Embed: the run's direction is its first letter's (Soft Mirror.Strong).
            first = next((c for c in name if c.isalpha()), "a")
            opening = "\u202b" if "\u0590" <= first <= "\u08ff" else "\u202a"
            self.assertIn(opening + name + "\u202c", line)

    def test_nothing_seen_no_card_and_no_heading(self):
        result, _ = self.of("scenario_none")
        looks = [look["local_proof"] for look in result["looks"]]
        self.assertIsNone(looks[0], "nothing seen")
        self.check_lines("en", looks[1])
        self.assertIsNone(looks[2], "the status carries none again")

    def test_an_unreadable_record_says_so_in_one_line(self):
        said = words("en")
        self.assertEqual(self.card("scenario_unreadable"), [said[KEY + "title"], said[KEY + "unreadable"]])

    def test_the_goal_tries_card_and_this_one_stand_together_each_whole(self):
        look = self.look("scenario_beside_goal_tries")
        self.check_lines("en", look["local_proof"])
        self.assertEqual(len(look["goal_tries"]), 2, look["goal_tries"])

    def test_no_id_and_no_word_of_a_conversation_reaches_a_line(self):
        for name in ("scenario_en", "scenario_ko", "scenario_ar"):
            joined = "\n".join(self.card(name))
            for value in SECRETS.values():
                with self.subTest(name=name, value=value):
                    self.assertNotIn(value, joined)
            for route in ("reset_credit", "keep_going.route", "not_yet", "unsettled", "mk"):
                with self.subTest(name=name, value=route):
                    self.assertNotIn(route, joined)


class WordsTests(unittest.TestCase):
    """The words exist in every language the edition ships, each its own, with the placeholders the window fills."""

    PLACES = {"title": set(), "row": {"feature", "worked", "did_not", "unknown", "last", "when"},
              "none_yet": {"feature"}, "unreadable": set()}

    def test_every_shipped_language_says_them_in_its_own_words(self):
        english = words("en")
        self.assertEqual(english[KEY + "title"], "Worked here, by feature (this version of Codex)")
        self.assertEqual(english[KEY + "row"],
                         "{feature}: worked {worked}, did not work {did_not}, unknown {unknown}; last: {last}, {when}")
        self.assertEqual(english[KEY + "none_yet"], "{feature}: none yet")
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

    def test_the_row_says_goal_continuation_s_results_in_the_same_words(self):
        # The same counts as the Goal tries card's row, a feature in place of a version: one sentence a language.
        for locale in l10n.LOCALES:
            said = words(locale)
            with self.subTest(locale):
                self.assertEqual(said[KEY + "row"].replace("{feature}", "{engine}"),
                                 said["page.diagnostics.goal_tries.row"])


class SourceTests(unittest.TestCase):
    def test_the_card_joins_from_the_snapshot_and_the_standard_window_holds_none_of_it(self):
        page = (ROOT / "src" / "advanced" / "gui" / "AdvancedPage.cs").read_text(encoding="utf-8")
        self.assertEqual(page.count("LocalProofApplied(reply);"), 1)
        self.assertIn("src/advanced/gui/AdvancedLocalProof.cs",
                      (ROOT / "src" / "advanced" / "gui" / "window.sources").read_text(encoding="utf-8").splitlines())
        for path in (ROOT / "src" / "gui").glob("*.cs"):
            text = path.read_text(encoding="utf-8")
            with self.subTest(path.name):
                self.assertNotIn("local_proof", text)
                self.assertNotIn("LocalProof", text)
        # Which features have a line is the status's to say (car-adv localproof.rs RECORDING, the one list): the card keeps
        # no list of its own, so it can never add a line for a feature whose tries nothing records.
        card = (ROOT / "src" / "advanced" / "gui" / "AdvancedLocalProof.cs").read_text(encoding="utf-8")
        for capability in ("account_switch", "parallel_dispatch", "reset_credit", "keep_going", "prompt_queue",
                           "subagent_parent", "usage_analytics", "goal_continuation"):
            with self.subTest(capability):
                self.assertNotIn('"%s"' % capability, card)
        for path in (ROOT / "src" / "codex_auto_resume" / "locales").glob("*.json"):
            with self.subTest(path.name):
                self.assertNotIn(KEY, path.read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
