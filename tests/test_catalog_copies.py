"""The Rust core's catalogs say what the Python's catalogs say (seat catjson, the maintainer's decision of 2026-12-09: one
source per language, the JSON catalogs).

The language checks (test_l10n, test_typeface, test_language_faces, test_words_fit, ...) read the Python's catalogs,
`src/codex_auto_resume/locales/<locale>.json`, through `l10n.catalog`. The Rust product ships its own copies,
`rust/crates/car-words/locales/<locale>.json` (embedded with `include_str!`, written by tests/rustdiff/gen_catalogs.py).
So the checks cover what the Rust product shows only while the two are the same: here, for all 22 locales, every key of
each is in the other, in the same place, with the same text - both ways. A key that may differ is named in EXCEPTIONS
with its reason, and must really differ (a stale exception fails too).
"""
from __future__ import annotations

import json
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
PYTHON = ROOT / "src" / "codex_auto_resume" / "locales"
RUST = ROOT / "rust" / "crates" / "car-words" / "locales"
LOCALES = ("en", "ko", "ja", "zh-CN", "zh-TW", "es", "de", "fr", "pt-BR", "ru", "it", "tr", "pl", "uk", "vi", "id", "ar",
           "he", "fa", "cs", "hu", "th")

# key -> why the Rust copy's text differs from the Python catalog's (the key stays in both, in the same place).
EXCEPTIONS = {
    # nopy (maintainer, 2026-12-06): the Rust build needs no Python, so its first-run hint names none; src/ keeps the
    # tag's sentence (gen_catalogs.NOPY, intended.json nopy-not-installed-hint).
    "msg.not_installed_hint": "the Rust copy drops the Python clause (nopy)",
}
# key -> why the key is in the Python catalog alone (a word car-words' beta.rs laid into the Dashboard's strings).
PYTHON_ONLY = {
    "power.unavailable.no_power_action": "car-words' beta.rs TRANSLATED carries it and lays it in (O4)",
}


def read(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


class CatalogCopiesTests(unittest.TestCase):
    def test_both_directories_hold_the_22_catalogs(self):
        for where in (PYTHON, RUST):
            self.assertEqual(sorted(path.stem for path in where.glob("*.json")), sorted(LOCALES), where)

    def test_every_key_and_text_is_the_same_both_ways(self):
        for locale in LOCALES:
            with self.subTest(locale=locale):
                python, rust = read(PYTHON / (locale + ".json")), read(RUST / (locale + ".json"))
                shared = [key for key in python if key not in PYTHON_ONLY]
                self.assertEqual(list(rust), shared, "%s: the keys, in their order" % locale)
                for key in shared:
                    if key in EXCEPTIONS:
                        self.assertNotEqual(rust[key], python[key], "%s %s: a stale exception" % (locale, key))
                    else:
                        self.assertEqual(rust[key], python[key], "%s %s" % (locale, key))
                for key in PYTHON_ONLY:
                    self.assertIn(key, python, "%s %s: a stale Python-only key" % (locale, key))

    def test_the_exceptions_are_named_keys_of_both(self):
        english = read(PYTHON / "en.json")
        for key in list(EXCEPTIONS) + list(PYTHON_ONLY):
            self.assertIn(key, english)
        self.assertFalse(set(EXCEPTIONS) & set(PYTHON_ONLY))


if __name__ == "__main__":
    unittest.main()
