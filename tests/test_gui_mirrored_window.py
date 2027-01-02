"""Mirroring in the shipped windows. Native geometry and key tests live with the controls."""
from pathlib import Path
import re
import unittest

from codex_auto_resume import l10n

SRC = Path(__file__).resolve().parents[1] / "src"
CRATES = SRC / "rust/crates"
UI = CRATES / "car-ui/src"
WINDOW = CRATES / "car-window/src"


class MirrorSourceTests(unittest.TestCase):
    def test_the_language_is_known_before_measuring_the_window(self):
        self.assertEqual(set(l10n.RIGHT_TO_LEFT), {"ar", "fa", "he"})
        app = (WINDOW / "app.rs").read_text(encoding="utf-8")
        flow = app.index("let flow = Flow::of(&locale)")
        self.assertLess(app.index("initial_data(&client"), flow)
        self.assertLess(flow, app.index("setter(&drawing, &locale, flow)"))
        layout = (UI / "layout.rs").read_text(encoding="utf-8")
        for part in ("car_words::l10n::right_to_left(language)", "Flow::LeftToRight => rect",
                     "Flow::LeftToRight => at", "each.at = flow.place_pixels(each.at, room)",
                     "flow.place_pixels(from_start, page.w)"):
            self.assertIn(part, layout)

    def test_the_controls_take_the_same_direction_but_the_light_stays_put(self):
        for module, part in {
            "callout": "w.flow.place", "chrome": "flow == Flow::RightToLeft",
            "combo": "flow.place(", "combo/draw": "w.flow == Flow::LeftToRight",
            "controls/choice": "with.flow.place", "controls/number": "flow.place",
            "controls/switch": "from_start(with.flow", "controls/toggle": "with.flow.place",
            "controls/words": "self.margin, flow", "dialog": "self.room.flow == Flow::RightToLeft",
            "edit/view": "with.flow", "list/view": "flow.place(Rect::new",
            "menu/draw": "w.flow == Flow::LeftToRight", "scroll": "flow == crate::layout::Flow::RightToLeft",
        }.items():
            with self.subTest(module=module):
                self.assertIn(part, (UI / (module + ".rs")).read_text(encoding="utf-8"))
        self.assertNotRegex((UI / "paint/depth.rs").read_text(encoding="utf-8"), r"\b(?:flow|Flow|mirrored)\b")

    def test_inserted_numbers_keep_their_own_direction(self):
        self.assertIn("l10n::embedded_text(value, self.0)",
                      (CRATES / "car-installer/src/words.rs").read_text(encoding="utf-8"))
        self.assertIn("l10n::embedded_text(&v.to_string(), self.locale)",
                      (WINDOW / "display.rs").read_text(encoding="utf-8"))
        self.assertIn("let count = |v: f64| w.embed(", (WINDOW / "own_report.rs").read_text(encoding="utf-8"))
        raw = re.compile(r'\.replace\(\s*"\{[a-z_]+\}",\s*&(?:\w+\.to_string\(\)|number\()')
        for root in (WINDOW, SRC / "advanced/rust/crates/car-adv-window/src"):
            for path in root.rglob("*.rs"):
                with self.subTest(source=path):
                    code = path.read_text(encoding="utf-8").split("#[cfg(test)]\nmod tests")[0]
                    self.assertNotRegex(code, raw)


if __name__ == "__main__":
    unittest.main()
