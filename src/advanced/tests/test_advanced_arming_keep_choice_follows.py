from __future__ import annotations

import json
from pathlib import Path
import re
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))

from codex_auto_resume import l10n  # noqa: E402

ROOT = Path(__file__).resolve().parents[3]
KEY = "page.confirm.keep_choice_off"
TICKED = "page.confirm.keep_choice"
FAILED = "page.confirm.keep_failed_here"
LABEL = "page.keep_on"

WINDOW = ROOT / "src/advanced/rust/crates/car-adv-window/src"
STANDARD = ROOT / "src/rust/crates"


class NativeWindowTests(unittest.TestCase):
    def test_the_question_follows_the_box_and_includes_what_it_needs(self):
        source = (WINDOW / "arm.rs").read_text(encoding="utf-8")
        self.assertIn('let checked = with_line(if enabled {\n                "confirm.keep_choice"', source)
        self.assertIn('with_line("confirm.keep_choice_off")', source)
        self.assertIn('line.push_str(&c.w("confirm.keep_needs"))', source)
        self.assertIn('q.insert_str(q.find(GAP)', source)
        self.assertIn('when_checked: &checked', source)
        self.assertIn('checked: enabled', source)

    def test_the_dialog_measures_both_readings(self):
        source = (STANDARD / "car-ui/src/dialog.rs").read_text(encoding="utf-8")
        self.assertIn('.max(measure::message(other, m))', source)
        self.assertIn('let tall = [prompt.body, other]', source)
        self.assertIn('[prompt.body.to_owned(), other.to_owned()]', source)


class CatalogTests(unittest.TestCase):
    def tables(self) -> dict:
        directory = ROOT / "src/advanced/src/codex_auto_resume_advanced/locales"
        return {locale: l10n.read_catalog(directory / ("%s.json" % locale)) for locale in l10n.LOCALES}

    def test_every_language_has_the_unticked_sentence_and_it_is_its_own(self):
        tables = self.tables()
        self.assertEqual(len(tables), 22)
        for locale, table in tables.items():
            with self.subTest(locale):
                self.assertIn(KEY, table)
                self.assertTrue(table[KEY].strip())
                self.assertNotEqual(table[KEY], table[TICKED])
                self.assertNotEqual(table[KEY], table[FAILED])
                # About as long as the ticked sentence it mirrors: a sentence that dropped half its reasons is not one.
                self.assertGreater(len(table[KEY]), len(table[TICKED]) * 0.6, locale)
                if locale != "en":
                    self.assertNotEqual(table[KEY], tables["en"][KEY])

    def test_each_names_the_box_as_its_language_does_elsewhere(self):
        """The label is the box's own words: the ticked sentence, the failed-here sentence and the label name it alike."""
        for locale, table in self.tables().items():
            with self.subTest(locale):
                label = table[LABEL]
                # Korean writes the label inside quotation marks; the rest name it as the ticked sentence does, so the
                # words of the label (without a trailing mark) are what every sentence has in common.
                self.assertIn(label, table[TICKED], "the ticked sentence names the box")
                self.assertIn(label, table[FAILED], "the failed-here sentence names the box")
                self.assertIn(label, table[KEY], "the unticked sentence names the box")

    def test_the_key_is_in_the_generated_page_keys_and_every_translation_basis(self):
        generated = (ROOT / "src" / "advanced" / "rust" / "crates" / "car-adv-policy" / "src" / "statement_gen.rs").read_text(encoding="utf-8")
        self.assertEqual(len(re.findall(r'"%s"' % re.escape(KEY), generated)), 1)
        english = self.tables()["en"]
        import hashlib
        digest = hashlib.sha256(english[KEY].encode("utf-8")).hexdigest()[:16]
        for locale in l10n.LOCALES:
            if locale == "en":
                continue
            with self.subTest(locale):
                basis = json.loads((ROOT / "scripts" / "build" / "l10n" / "advanced" / (locale + ".basis.json")).read_text(encoding="utf-8"))
                self.assertEqual(basis[KEY], digest)


if __name__ == "__main__":
    unittest.main()
