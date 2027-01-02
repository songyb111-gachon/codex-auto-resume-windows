"""Native icon cadence, with state transitions exercised in car-tray icon/tests.rs."""
from pathlib import Path
import unittest

CRATES = Path(__file__).resolve().parents[1] / "src" / "rust" / "crates"
TRAY = CRATES / "car-tray" / "src"


class OpenFlyoutTickOnHostTests(unittest.TestCase):
    def test_an_icon_in_the_open_flyout_moves_and_its_frame_timer_runs(self):
        source = (TRAY / "icon.rs").read_text(encoding="utf-8")
        self.assertIn('self.tray.timer(FRAME, pace)', source)
        self.assertIn('self.motion.pace = pace', source)

    def test_every_moving_state_moves_in_the_open_flyout(self):
        source = (TRAY / "icon.rs").read_text(encoding="utf-8")
        self.assertIn('icon_frame_ms(Some(self.motion.state), ms, !self.motion.moving, f.fine)', source)
        self.assertRegex(source, r'let wall = now\(\);\s*if self\.motion\.frames\.is_some\(\) \{\s*'
                                 r'self\.motion\.state = ICON_FOR_LIGHT\.at\(words::light\(&shown, wall, attention\)\)\.s\(\);')

    def test_the_closed_flyout_still_holds_it_still(self):
        source = (TRAY / "icon.rs").read_text(encoding="utf-8")
        hidden = source.split("fn hidden(&mut self) -> bool {", 1)[1].split("\n    }", 1)[0]
        self.assertTrue(hidden.rstrip().endswith("self.placement.hidden()"))
        self.assertRegex(source, r"&& !self\.hidden\(\)\s*&& self\.rect\(\)\.is_some\(\)")
        self.assertIn('&& self.rect().is_some()', source)

    def test_reduce_motion_or_windows_animations_off_hold_it_still_in_the_open_flyout(self):
        source = (TRAY / "icon.rs").read_text(encoding="utf-8")
        self.assertRegex(source, 'icon_motion_allowed\\(\\s*self.content.reduced\\(\\),\\s*contrast,\\s*self.held\\(\\)')

    def test_the_icon_asks_whether_the_flyout_is_open(self):
        source = (CRATES / "car-platform/src/ui/tray/placement.rs").read_text(encoding="utf-8")
        self.assertIn('overflowed == Some(true) && !open()', source)


if __name__ == "__main__":
    unittest.main()
