from pathlib import Path
import unittest

from codex_auto_resume import l10n
from codex_auto_resume_advanced import statement

KEY = "page.diagnostics.goal_tries."


CATALOGS = statement.Catalogs(Path(__file__).resolve().parents[3] / "src/advanced/src/codex_auto_resume_advanced/locales")


def words(locale) -> dict:
    return CATALOGS.words(locale)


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

ROOT = Path(__file__).resolve().parents[3]
WINDOW = ROOT / "src/advanced/rust/crates/car-adv-window/src"


class NativeWindowTests(unittest.TestCase):
    def test_the_card_is_built_from_the_snapshot(self):
        source = (WINDOW / "status.rs").read_text(encoding="utf-8")
        self.assertIn('object(status, "goal_tries")', source)
        self.assertIn('c.w("diagnostics.goal_tries.title")', source)

    def test_the_row_embeds_each_count_and_outcome(self):
        source = (WINDOW / "runs.rs").read_text(encoding="utf-8")
        self.assertIn('for key in ["worked", "did_not", "unknown"]', source)
        self.assertIn('&self.embed(int(r, key))', source)
        self.assertIn('&self.embed(self.w(&format!("diagnostics.goal_tries.last.{last}")))', source)


class EditionTests(unittest.TestCase):
    def test_the_standard_window_holds_none_of_the_card(self):
        for path in (ROOT / "src/rust/crates/car-window/src").rglob("*.rs"):
            with self.subTest(path):
                text = path.read_text(encoding="utf-8")
                self.assertNotIn("goal_tries", text)
                self.assertNotIn("GoalTries", text)


if __name__ == "__main__":
    unittest.main()
