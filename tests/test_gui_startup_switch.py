"""Startup writes follow actual edits and the first readable registration, and every catalog explains an unreadable status."""

import unittest

import current_words
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1] / "src" / "rust" / "crates"


class NativeTests(unittest.TestCase):
    def test_save_reads_an_unknown_entry_and_writes_only_a_change(self):
        source = (ROOT / "car-window/src/settings/save.rs").read_text(encoding="utf-8")
        from codex_auto_resume import l10n

        self.assertIn("(m.startup != m.registered.unwrap_or(false)).then_some(m.startup)", source)
        self.assertIn("m.registered.is_none() && save.startup.is_some()", source)
        self.assertIn('call("startup.read", "status", String::new()', source)
        self.assertIn("&& startup != was", source)
        self.assertIn('"settings.startup_unchecked"', source)
        for locale in l10n.LOCALES:
            with self.subTest(locale=locale):
                key = "settings.startup_unchecked"
                said = current_words.read(locale)[key]
                self.assertTrue(said)
                import json
                shipped = ROOT / "car-words/locales" / (locale + ".json")
                self.assertEqual(json.loads(shipped.read_text(encoding="utf-8"))[key], said)
