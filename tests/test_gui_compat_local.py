"""Catalog and scope checks for the native compatibility facts.

car-window's compat/local_tests.rs checks the actual values and legends,
including missing and unusable reports, for every locale.
"""
from pathlib import Path
import re
import sys
import unittest

import current_words

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "src"))

from codex_auto_resume import l10n  # noqa: E402

ENGLISH = current_words.read("en")
WINDOW = ROOT / "src/rust/crates/car-window/src"


class CardTests(unittest.TestCase):
    def test_the_legend_says_what_the_line_is_not(self):
        said = ENGLISH["compat.local.meaning"]
        for part in ("this computer's own records", "never sent anywhere", "change nothing", "not a check",
                     "does not make a version verified"):
            with self.subTest(part):
                self.assertIn(part, said)
        self.assertTrue(ENGLISH["compat.meaning.COMPATIBLE"].endswith(
            "Worked here shows what this computer's own recoveries on it came to."))

    def test_every_language_says_both_lines_in_its_own_words(self):
        self.assertEqual(ENGLISH["compat.local.none_yet"], "none yet")
        self.assertEqual(ENGLISH["compat.route.queue"], "codex queue")
        self.assertEqual(ENGLISH["compat.route.app_server"], "Codex's app server (codex queue changed)")
        for locale in l10n.LOCALES:
            if locale == "en":
                continue
            table = current_words.read(locale)
            for key in ("compat.local", "compat.local.counts", "compat.local.none_yet", "compat.local.meaning",
                        "compat.route", "compat.route.app_server", "compat.route.meaning"):
                with self.subTest(locale=locale, key=key):
                    self.assertNotEqual(table[key], ENGLISH[key])

    def test_local_is_the_second_muted_fact_and_route_an_ordinary_fact(self):
        card = (WINDOW / "compat/card.rs").read_text(encoding="utf-8")
        facts = card.split("const FACTS:", 1)[1].split("];", 1)[0]
        self.assertEqual(re.findall(r'"compat\.([a-z]+)"', facts),
                         ["overall", "engine", "reported", "local", "server", "route", "checked", "data"])
        self.assertIn("FACTS.map(|k| Row::add(", card)
        self.assertRegex(card, r"for row in &facts\[2\.\.4\] \{\s*v\.tree\.change::<Fact>[^{}]+\{\s*"
                               r'f\.label = Label::new\("-", Role::Body, Token::Secondary\);')

    def test_only_the_card_reads_the_two_lines_and_no_private_fields(self):
        model = (WINDOW / "compat/model.rs").read_text(encoding="utf-8")
        counts = model.split("fn counts(", 1)[1].split("\n}", 1)[0]
        self.assertIn('text(m, "state")', counts)
        self.assertIn('if local { "recovered" } else { "worked" }', counts)
        self.assertIn('for field in [first, "failed", "neither"]', counts)
        self.assertNotRegex(counts, r"last_day|conversation|thread_id")
        self.assertEqual(re.findall(r'\w+\(local, "(\w+)"\)', model), ["state"])
        for folder in (WINDOW, ROOT / "src/advanced/rust/crates/car-adv-window/src"):
            for source in folder.rglob("*.rs"):
                if source.parent == WINDOW / "compat":
                    continue
                text = source.read_text(encoding="utf-8")
                for key in ('"compat.local', '"compat.route'):
                    self.assertNotIn(key, text, str(source))


if __name__ == "__main__":
    unittest.main()
