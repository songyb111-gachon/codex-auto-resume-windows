"""The same single unavailable reason in all shipped catalogs and on the native card."""
from __future__ import annotations

import json
from pathlib import Path
import unittest

import current_words

from codex_auto_resume import l10n

ROOT = Path(__file__).resolve().parents[1]
KEY = "power.unavailable.no_power_action"
ENGLISH = ("Nothing is offered: CAR_NO_POWER_ACTION is set for this program, so it never puts this PC to sleep or shuts it "
           "down.")
RUST_LOCALES = ROOT / "src" / "rust" / "crates" / "car-words" / "locales"


def rust_words() -> dict:
    """The Rust core's sentences of KEY, by locale, from the catalogs car-words embeds (in l10n.LOCALES' order)."""
    found = {}
    for locale in l10n.LOCALES:
        catalog = json.loads((RUST_LOCALES / (locale + ".json")).read_text(encoding="utf-8"))
        if KEY in catalog:
            found[locale] = catalog[KEY]
    return found


class WordsTests(unittest.TestCase):
    def test_every_catalog_has_the_line_in_its_own_words(self):
        english = current_words.read(l10n.DEFAULT)
        self.assertEqual(english[KEY], ENGLISH)
        keys = list(english)
        self.assertEqual(keys.index(KEY), keys.index("power.unavailable.privilege") + 1, "right after the privilege line")
        for locale in l10n.LOCALES:
            with self.subTest(locale):
                said = current_words.read(locale)[KEY]
                self.assertIn("CAR_NO_POWER_ACTION", said)
                if locale != l10n.DEFAULT:
                    self.assertNotEqual(said, ENGLISH, "English left in another language")
                    self.assertNotEqual(said, current_words.read(locale)["power.unavailable.privilege"])

    def test_the_rust_core_says_the_same_words_in_every_language(self):
        words = rust_words()
        self.assertEqual(list(words), list(l10n.LOCALES), "every shipped language, in the catalogs' order")
        for locale in l10n.LOCALES:
            with self.subTest(locale):
                self.assertEqual(words[locale], current_words.read(locale)[KEY])
