"""Rescan shares the bulk action eligibility and reports all four counts only after confirmation."""

import unittest

import current_words
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1] / "src" / "rust" / "crates"


class NativeTests(unittest.TestCase):
    def test_the_question_and_result_use_the_shipped_catalog(self):
        source = (ROOT / "car-window/src/actions.rs").read_text(encoding="utf-8")
        import json
        from codex_auto_resume import l10n

        self.assertIn('Rescan => ("confirm.rescan", w.s("action.rescan"), false)', source)
        self.assertIn('Rescan => return Call::read("rescan")', source)
        self.assertIn("All | Rescan | Clear => any", source)
        notes = (ROOT / "car-window/src/actions/notes.rs").read_text(encoding="utf-8")
        self.assertIn('w.s("result.rescan")', notes)
        for locale in l10n.LOCALES:
            shipped = json.loads((ROOT / "car-words/locales" / (locale + ".json")).read_text(encoding="utf-8"))
            for key in ("confirm.rescan", "action.rescan", "result.rescan"):
                self.assertEqual(shipped[key], current_words.read(locale)[key])
