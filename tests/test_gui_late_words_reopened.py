"""Only a reopen for late words consumes the extra language change.

The native transitions are exercised in app/replacement.rs and reopen.rs.
Both sources of a late reply must reach that decision in the real event loop.
"""
from pathlib import Path
import unittest


WINDOW = Path(__file__).resolve().parents[1] / "src/rust/crates/car-window/src"


class SourceTests(unittest.TestCase):
    def setUp(self):
        self.replacement = (WINDOW / "app/replacement.rs").read_text(encoding="utf-8")
        self.reopen = (WINDOW / "reopen.rs").read_text(encoding="utf-8")

    def test_both_reply_paths_take_the_words_before_deciding_whether_to_reopen(self):
        app = (WINDOW / "app.rs").read_text(encoding="utf-8")
        self.assertRegex(app, r"data\.complete\(Read::Strings, answer, ms\);\s*follow\.late_words\(&data\);")
        self.assertRegex(app, r"data\.receive\(read, answer, ms\);\s*if read == Read::Strings \{\s*"
                              r"follow\.late_words\(&data\);")

    def test_manual_update_and_theme_reopens_all_have_the_same_language_chance(self):
        late = self.replacement.split("pub fn late_words(", 1)[1].split("\n    }", 1)[0]
        self.assertNotIn("generation", late)
        self.assertIn("} else if !self.next.late_words {", late)
        self.assertIn("self.check.late = true;", late)
        self.assertIn("self.check.opened.language = Some(String::new());", late)
        self.assertIn("self.first = false;", late)
        self.assertIn("self.pending = true;", late)
        self.assertRegex(self.reopen, r"if first \{\s*self\.generation\.saturating_add\(1\)\.min\(9\)\s*"
                                      r"\} else \{\s*1\s*\}")

    def test_only_the_immediate_replacement_inherits_the_marker(self):
        self.assertIn('"--late-words" => self.late_words = true', self.reopen)
        self.assertRegex(self.reopen, r'if for_late_words \{\s*out.push\("--late-words".into\(\)\)')
        start = self.replacement.split("pub fn start(", 1)[1].split("SystemStarter", 1)[0]
        self.assertIn("self.next.generation = self.check.next(self.first)", start)
        self.assertRegex(start, r"self\.next\.arguments\(\s*&plug\.reopen_arguments\(&self\.next\),\s*"
                                r"data\.stuck\.is_some\(\),\s*self\.check\.late,")
        recorded = self.replacement.split("fn recorded(", 1)[1].split("\n    }", 1)[0]
        self.assertIn("next.arguments(&edition(&next), data.stuck.is_some(), false)", recorded)


if __name__ == "__main__":
    unittest.main()
