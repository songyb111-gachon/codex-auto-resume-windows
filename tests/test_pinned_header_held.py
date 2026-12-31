"""History and Pending keep the measured header as part of the list across layouts."""
from pathlib import Path
import unittest

CRATES = Path(__file__).resolve().parents[1] / "src/rust/crates"
LIST = CRATES / "car-ui/src/list"


class PinnedHeaderHeldTests(unittest.TestCase):
    def test_a_collection_leaves_the_header_pinned(self):
        # There is no external callback to collect. Every layout reads the owned height.
        view = (LIST / "view.rs").read_text(encoding="utf-8")
        self.assertIn("let header = px(self.header)", view)
        self.assertIn("let body = place(0, header, width, height)", view)
        self.assertIn("let r = place(x, 0, n, header)", view)
        for path in LIST.glob("*.rs"):
            self.assertNotRegex(path.read_text(encoding="utf-8"), r"self\.header\s*=(?!=)", path)

    def test_the_list_holds_what_pins_its_header(self):
        table = (CRATES / "car-window/src/actions/table.rs").read_text(encoding="utf-8")
        self.assertIn("List::new(name, cols, List::header_height(&m), font)", table)
        model = (LIST / "mod.rs").read_text(encoding="utf-8")
        self.assertIn("pub header: f32,", model)
        self.assertRegex(model, r"columns,\s+header,\s+font_height,")

    def test_the_pin_changes_the_header_where_the_screen_is_not_at_the_pinned_scale(self):
        page = (CRATES / "car-window/src/page/view.rs").read_text(encoding="utf-8")
        self.assertIn("setter.set_scale(room.scale)", page)
        view = (LIST / "view.rs").read_text(encoding="utf-8")
        height = view.split("pub fn header_height(", 1)[1].split("\n    }", 1)[0]
        self.assertIn("m.measure.extent(", height)
        self.assertIn("Setting::line(Role::Body.style(m.text))", height)
        self.assertIn("m.up(line.height) as f32 / m.scale + exact(4., m.scale)", height)
        self.assertNotRegex(height, r"monitor|desktop|system_dpi")


if __name__ == "__main__":
    unittest.main()
