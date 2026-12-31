"""Timeline translations and the edition boundary alongside the native journal tests."""

import json
from pathlib import Path
import sys
import unittest

import current_words

ROOT = Path(__file__).resolve().parents[1]
for _path in (str(ROOT / "src"), str(ROOT / "tests")):
    if _path not in sys.path:
        sys.path.insert(0, _path)

from codex_auto_resume import l10n  # noqa: E402

ADVANCED_LOCALES = next(iter(sorted((ROOT / "src" / "advanced" / "src").glob("*/locales"))))
KEY = "page.timeline.channel_not_taken"

def advanced_catalog(locale: str) -> dict:
    return json.loads((ADVANCED_LOCALES / ("%s.json" % locale)).read_text(encoding="utf-8"))


class TimelineReasonTests(unittest.TestCase):
    def test_only_the_detail_of_the_exact_event_is_replaced(self):
        standard = ROOT / "src/rust/crates/car-window/src"
        journal = (standard / "timeline.rs").read_text(encoding="utf-8")
        self.assertEqual(journal.count("plug.timeline_line("), 1)
        self.assertIn("plug.timeline_line(&event, &mut l.row.cells[2])", journal)
        self.assertIn("if let Some(event) = l.event.take()", journal)
        overlay = (ROOT / "src/advanced/rust/crates/car-adv-window/src/lib.rs").read_text(encoding="utf-8")
        hook = overlay.split("fn timeline_line(", 1)[1].split("fn shared_flag", 1)[0]
        self.assertIn('if model::get(m, "code") == "withdraw" && model::get(m, "reason") == "channel_not_taken" {', hook)
        self.assertIn('self.words.borrow().w("timeline.channel_not_taken")', hook)
        self.assertIn(json.dumps(advanced_catalog("en")[KEY]) + ".into()", hook)

    def test_every_language_says_it_in_its_own_words(self):
        english = advanced_catalog("en")[KEY]
        for locale in l10n.LOCALES:
            with self.subTest(locale=locale):
                said = advanced_catalog(locale)[KEY]
                self.assertTrue(said.strip())
                if locale != "en":
                    self.assertNotEqual(said, english)

    def test_the_page_word_is_the_core_s_reason_in_every_language(self):
        """The advanced page's word is the core's own sentence for the reason, never a second wording: the standard
        catalog's `reason.channel_not_taken` (car-words embeds the same, test_catalog_copies)."""
        for locale in l10n.LOCALES:
            with self.subTest(locale=locale):
                self.assertEqual(advanced_catalog(locale)[KEY], current_words.read(locale)["reason.channel_not_taken"])


if __name__ == "__main__":
    unittest.main()
