from pathlib import Path
import unittest

from codex_auto_resume import l10n
from codex_auto_resume_advanced import statement

KEY = "page.diagnostics.local_proof."


CATALOGS = statement.Catalogs(Path(__file__).resolve().parents[3] / "src/advanced/src/codex_auto_resume_advanced/locales")


def words(locale) -> dict:
    return CATALOGS.words(locale)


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

ROOT = Path(__file__).resolve().parents[3]
WINDOW = ROOT / "src/advanced/rust/crates/car-adv-window/src"


class NativeWindowTests(unittest.TestCase):
    def test_the_card_is_built_from_the_snapshot(self):
        source = (WINDOW / "status.rs").read_text(encoding="utf-8")
        self.assertIn('object(status, "local_proof")', source)
        self.assertIn('c.w("diagnostics.local_proof.title")', source)

    def test_the_row_embeds_the_counts_from_the_status(self):
        source = (WINDOW / "status.rs").read_text(encoding="utf-8")
        self.assertIn('for entry in maps(m, "capabilities")', source)
        self.assertIn('&self.embed(int(entry, key))', source)
        self.assertIn('self.embed(time(self, d, at))', source)


class EditionTests(unittest.TestCase):
    def test_the_standard_window_holds_none_of_the_card(self):
        for path in (ROOT / "src/rust/crates/car-window/src").rglob("*.rs"):
            with self.subTest(path):
                text = path.read_text(encoding="utf-8")
                self.assertNotIn("local_proof", text)
                self.assertNotIn("LocalProof", text)

    def test_the_status_alone_chooses_the_features(self):
        source = (WINDOW / "status.rs").read_text(encoding="utf-8")
        card = source.split("fn proof(", 1)[1].split("\n}", 1)[0]
        for capability in ("account_switch", "parallel_dispatch", "reset_credit", "keep_going", "prompt_queue",
                           "subagent_parent", "usage_analytics", "goal_continuation"):
            with self.subTest(capability):
                self.assertNotIn('"%s"' % capability, card)
        for path in (ROOT / "src" / "codex_auto_resume" / "locales").glob("*.json"):
            with self.subTest(path.name):
                self.assertNotIn(KEY, path.read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
