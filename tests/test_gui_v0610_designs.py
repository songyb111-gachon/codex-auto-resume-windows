"""Design changes paint only. Native pixel tests live in car-ui/tests/ledger/w1c.rs.
test_gui_theme compares the native colours, shadows and corner sizes with the Python contracts.
"""
from pathlib import Path
import unittest

CRATES = Path(__file__).resolve().parents[1] / "src/rust/crates"


def source(name):
    return (CRATES / name).read_text(encoding="utf-8")


class DesignSourceRuleTests(unittest.TestCase):
    def test_every_motion_in_the_window_reads_the_one_gate(self):
        clock = source("car-ui/src/clock.rs")
        gate = clock.split("pub fn of(quiet: Quiet)", 1)[1].split("\n    }", 1)[0]
        for stop in ("quiet.reduced", "quiet.animations_off", "quiet.contrast", "quiet.unseen"):
            self.assertIn(stop, gate)
        self.assertNotIn("Design", gate)
        main = source("car-window/src/app.rs")
        self.assertIn("Clock::new(Motion::of(quiet))", main)
        self.assertIn("clock.set_motion(Motion::of(quiet))", main)
        self.assertIn("clock.motion() != Motion::All", source("car-ui/src/light.rs"))

    def test_the_design_adds_nothing_to_what_the_window_asks_of_windows(self):
        theme = source("car-ui/src/theme.rs").split("#[cfg(test)]")[0]
        for asked in ("windows::", "Registry", "SystemParametersInfo", "std::env::"):
            self.assertNotIn(asked, theme)
        self.assertIn('text(map, "design")', source("car-window/src/app/preferences.rs"))

    def test_list_rows_use_hairlines_in_every_design(self):
        view = source("car-ui/src/list/view.rs")
        self.assertIn("colour(Token::Line)", view)
        for decoration in ("theme.design(", "theme.depth(", "theme.accent_bar(", "theme.glow(", "theme.radius("):
            self.assertNotIn(decoration, view)
