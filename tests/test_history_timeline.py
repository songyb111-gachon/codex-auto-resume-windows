"""Catalog and sort indicators for the native History list. The row cases run in car-window and car-adv-window."""
import json
from pathlib import Path
import unittest

import srcscan

ROOT = Path(__file__).resolve().parents[1]
WINDOW = ROOT / "src" / "rust" / "crates" / "car-window" / "src"


class SourceTests(unittest.TestCase):
    def test_the_detected_column_starts_newest_first_and_the_arrow_follows_the_order(self):
        order = (WINDOW / "actions" / "order.rs").read_text(encoding="utf-8")
        self.assertRegex(order, r"col: 3,\s*down: true")
        history = (WINDOW / "history.rs").read_text(encoding="utf-8")
        self.assertIn("order: Order,", history)
        self.assertIn("Some((self.order.col, self.order.down))", history)
        table = (WINDOW / "actions" / "table.rs").read_text(encoding="utf-8")
        self.assertIn("let arrow = sort.filter(|&(k, _)| j == k).map(|(_, down)| down)", table)
        self.assertIn("col.descending = arrow", table)

    def test_every_new_word_is_in_every_catalog(self):
        keys = ("history.filter.all_conversations", "history.filter.all_kinds", "history.filter.all_outcomes",
                "history.filter.clear", "history.filter.day", "history.filter.none")
        # Every catalog git tracks (srcscan.tracked), not a glob of the package's own folder.
        locales = sorted(ROOT / name for name in srcscan.tracked()
                         if name.startswith("src/%s/locales/" % srcscan.PACKAGE) and name.endswith(".json"))
        self.assertEqual(len(locales), 22)
        for path in locales:
            catalog = json.loads(path.read_text(encoding="utf-8"))
            for key in keys:
                with self.subTest(catalog=path.name, key=key):
                    self.assertTrue(catalog.get(key, "").strip())
        whole = (WINDOW / "history.rs").read_text(encoding="utf-8")
        for key in keys:
            self.assertIn('"%s"' % key, whole)


if __name__ == "__main__":
    unittest.main()
