"""The same cases feed the native tray comparisons and lifecycle checks."""
import json
from pathlib import Path
import unittest

import current_words

from codex_auto_resume import interface
from codex_auto_resume.ui.tray import words

TRAY = Path(__file__).resolve().parents[1] / "src/rust/crates/car-tray"


class SurfaceWindowTests(unittest.TestCase):
    @current_words.installed()
    def test_shell_and_full_card_in_every_catalog(self):
        rows = (TRAY / "tests/plans.jsonl").read_text(encoding="utf-8").splitlines()
        first = json.loads(rows[0])
        cases = {row["locale"]: row["words"] for row in map(json.loads, rows) if "words" in row}
        self.assertEqual(set(interface.STRINGS), set(cases))
        for locale, examples in cases.items():
            for key, edition, shell, full in examples:
                args = first["snapshots"][key], interface.STRINGS[locale], first["now"], edition
                self.assertEqual(words.tooltip(*args), shell)
                self.assertEqual(words.tooltip_joined(words.tooltip_parts(*args)), full)

    def test_placement_uses_the_supplied_folders_and_bounds_the_search(self):
        source = (TRAY / "src/render/placement.rs").read_text(encoding="utf-8")
        self.assertIn('.take(16)', source)
        self.assertIn('registry(keys, get(task, "folders"), uid)', source)

    def test_the_lifecycle_checks_follow_the_live_frames(self):
        for file, paint in (
            ("tip_card.rs", ".show(&self.frame.picture, self.frame.origin, alpha)?"),
            ("menu_window.rs", "self.layer.show(pic, at, frame.0)?"),
            ("popup/window.rs", "s.layer.show(picture, at, alpha)"),
            ("card.rs", ".show(&pic.layers.joined, (at.0 - pad, at.1 - pad), alpha)"),
            ("icon.rs", ".tray.notify(Change::Delete"),
        ):
            with self.subTest(file=file):
                self.assertIn(paint, (TRAY / "src" / file).read_text(encoding="utf-8"))
