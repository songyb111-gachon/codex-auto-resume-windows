"""The power card searches for the words in both logbooks, with a translated button in each catalog.

The card and the single-use query are exercised in car-window's settings/power_tests.rs and tools/log.rs.
"""
from __future__ import annotations

from scripts.build import ref26
import json
from pathlib import Path
import re
import unittest

import current_words

from codex_auto_resume import l10n

ROOT = Path(__file__).resolve().parents[1]
KEY = "logs.view"
ENGLISH = "View logs..."
WORDS = "power action"
RUST_LOCALES = ROOT / "src" / "rust" / "crates" / "car-words" / "locales"
# The power action's lines that name it otherwise: the countdown's start ("every usage-limit recovery has ended; ...") and
# a power-action.json that cannot be read - the countdown's end and every other line say "power action".
NOT_SAYING_IT = {"power_countdown", "power_file_invalid"}


def python_power_lines() -> dict:
    text = (ref26.source("src/codex_auto_resume") / "logbook.py").read_text(encoding="utf-8")
    return {name: line for name, line in re.findall(r'\("(power_[a-z_]+)", None\): "([^"]*)"', text)}


def rust_power_lines() -> dict:
    text = (ROOT / "src" / "rust" / "crates" / "car-config" / "src" / "logbook_gen.rs").read_text(encoding="utf-8")
    return {name: line for name, line in re.findall(r'\("(power_[a-z_]+)", None, "([^"]*)"\)', text)}


class LogWordsTests(unittest.TestCase):
    def test_every_power_line_but_two_carries_the_words(self):
        for name, lines in (("python", python_power_lines()), ("rust", rust_power_lines())):
            with self.subTest(name):
                self.assertGreaterEqual(len(lines), 9)
                self.assertTrue(NOT_SAYING_IT <= set(lines))
                for code, line in lines.items():
                    if code in NOT_SAYING_IT:
                        self.assertNotIn(WORDS, line.casefold(), code)
                    else:
                        self.assertIn(WORDS, line.casefold(), code)

    def test_the_two_logbooks_say_the_same(self):
        self.assertEqual(python_power_lines(), rust_power_lines())


class WordsTests(unittest.TestCase):
    def test_every_catalog_has_the_button_in_its_own_words(self):
        english = current_words.read(l10n.DEFAULT)
        self.assertEqual(english[KEY], ENGLISH)
        keys = list(english)
        self.assertEqual(keys.index(KEY), keys.index("logs.note") + 1, "right after the Log dialog's note")
        for locale in l10n.LOCALES:
            with self.subTest(locale):
                said = current_words.read(locale)[KEY]
                self.assertTrue(said.endswith("..."), "it opens a dialog")
                if locale != l10n.DEFAULT:
                    self.assertNotEqual(said, ENGLISH, "English left in another language")
                    self.assertNotEqual(said, current_words.read(locale)["logs.title"])

    def test_the_rust_core_says_the_same_words_in_every_language(self):
        for locale in l10n.LOCALES:
            with self.subTest(locale):
                catalog = json.loads((RUST_LOCALES / (locale + ".json")).read_text(encoding="utf-8"))
                self.assertEqual(catalog[KEY], current_words.read(locale)[KEY])
                self.assertEqual(list(catalog).index(KEY), list(catalog).index("logs.note") + 1)


if __name__ == "__main__":
    unittest.main()
