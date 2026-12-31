"""The native custom period uses the same translated words as the shipped catalogs."""
import json
from pathlib import Path
import unittest

import current_words
import srcscan

ROOT = Path(__file__).resolve().parents[1]
WINDOW = ROOT / "src" / "rust" / "crates" / "car-window" / "src"
KEYS = tuple("history.filter." + key for key in (
    "apply", "count", "custom", "days", "from", "last", "last_days", "last_days_one", "last_hours", "last_hours_one", "period",
    "range", "range_refused", "to"))

class SourceTests(unittest.TestCase):
    def test_every_word_is_in_every_catalog_and_both_copies_translated_and_read_by_the_window(self):
        english = current_words.read("en")
        history = (WINDOW / "history.rs").read_text(encoding="utf-8")
        period = (WINDOW / "history" / "period.rs").read_text(encoding="utf-8").split("pub(super) fn ask(", 1)[1]
        model = (WINDOW / "history" / "model.rs").read_text(encoding="utf-8")
        self.assertIn('let unit = if *hours { "hours" } else { "days" }', model)
        self.assertIn('format!("history.filter.last_{unit}")', model)
        self.assertIn('w.s(&format!("{k}_one"))', model)
        self.assertIn('w.field(&k, "n", count)', model)
        locales = sorted(name for name in srcscan.tracked()
                         if name.startswith("src/%s/locales/" % srcscan.PACKAGE) and name.endswith(".json"))
        self.assertEqual(len(locales), 22)
        for name in locales:
            locale = Path(name).stem
            catalog = json.loads((ROOT / name).read_text(encoding="utf-8"))
            copy = json.loads((ROOT / "src" / "rust" / "crates" / "car-words" / "locales" / (locale + ".json")).read_text(encoding="utf-8"))
            for key in KEYS:
                with self.subTest(locale=locale, key=key):
                    self.assertTrue(catalog.get(key, "").strip())
                    self.assertEqual(copy.get(key), catalog[key])
                    self.assertEqual("{n}" in catalog[key], key in ("history.filter.last_days", "history.filter.last_hours"))
                    if locale != "en":
                        self.assertNotEqual(catalog[key], english[key], "a translation, not the English")
                    if not key.startswith("history.filter.last_"):
                        self.assertIn('"%s"' % key, history if key == "history.filter.custom" else period)

    def test_period_returns_focus_to_the_date_filter_and_room_fits_both_days(self):
        history = (WINDOW / "history.rs").read_text(encoding="utf-8")
        self.assertIn("out.push(Effect::Focus(FILTERS[3]))", history)
        width = history.split("fn date_width(", 1)[1].split("impl History", 1)[0]
        self.assertIn("Period::Range", width)
        self.assertIn("examples.iter().map(|p| p.label(&w))", width)
        self.assertIn("fields::width(&probe,", width)
        self.assertIn("let width = date_width(v, &combo)", history)


if __name__ == "__main__":
    unittest.main()
