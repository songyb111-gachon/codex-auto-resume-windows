r"""The picture renders take no High Contrast and no message font size from the machine (v0.6.26,
plans/v0626-audit4/audit-tooling.md F2).

Both offscreen jobs use the requested light or dark palette and the normal text size.
Read the same constructors the jobs use, then compile the two programs. No screen is involved.
"""
from __future__ import annotations

from pathlib import Path
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts/build"))
import motion_window  # noqa: E402

CRATES = ROOT / "src/rust/crates"
WINDOW = (CRATES / "car-ui/src/render_job/window.rs").read_text(encoding="utf-8")
INSTALLER = (CRATES / "car-installer/src/render_job.rs").read_text(encoding="utf-8")
THEME = (CRATES / "car-ui/src/theme.rs").read_text(encoding="utf-8")
ROLES = (CRATES / "car-ui/src/theme/dashboard.rs").read_text(encoding="utf-8")
PIN = "Theme::new(appearance, design, None)"


def braces(text: str, start: int) -> str:
    """The block whose opening brace is the first at or after `start`."""
    at = text.index("{", start)
    depth = 0
    for i in range(at, len(text)):
        if text[i] == "{":
            depth += 1
        elif text[i] == "}":
            depth -= 1
            if depth == 0:
                return text[at:i + 1]
    raise AssertionError("no closing brace")


def check_theme(test, source):
    test.assertEqual(source.count(PIN), 1)
    for look in ('"light"', '"dark"', "Appearance::Light", "Appearance::Dark"):
        test.assertLess(source.index(look), source.index(PIN))
    test.assertNotIn("HighContrast", source)
    test.assertNotIn("high_contrast", source)


def check_font(test, source):
    test.assertIn("text: TextSize::default()", source)
    test.assertNotIn("message_font", source)
    test.assertIn("TextSize(1.0)", braces(THEME, THEME.index("impl Default for TextSize")))
    test.assertIn("mod dashboard;", THEME)
    style = braces(ROLES, ROLES.index("pub fn style(self, text: TextSize)"))
    test.assertIn("_ => 0.0,", braces(style, style.index("let larger = match self")))
    test.assertIn("let points = 9.0 + larger / DASHBOARD.get();", style)
    test.assertIn("_ => Weight::Regular,", style)
    test.assertIn("points / 72.0 * 96.0 * text.factor()", style)


class WindowRenderTests(unittest.TestCase):
    def test_the_render_is_never_in_high_contrast(self):
        check_theme(self, WINDOW)
        self.assertLess(WINDOW.index(PIN), WINDOW.index("Skin::new("))

    def test_the_render_font_is_at_windows_default_size_and_style(self):
        check_font(self, WINDOW)
        page = (CRATES / "car-window/src/page/view.rs").read_text(encoding="utf-8")
        check_font(self, braces(page, page.index("pub fn measure(")))


class InstallerRenderTests(unittest.TestCase):
    def test_the_setup_render_is_never_in_high_contrast(self):
        check_theme(self, INSTALLER)
        self.assertLess(INSTALLER.index(PIN), INSTALLER.index("Skin::new("))

    def test_the_pinned_scale_s_font_is_at_windows_default_size_and_style(self):
        draw = braces(INSTALLER, INSTALLER.index("fn draw(&mut self, job:"))
        self.assertIn("self.layout(&t, flow, &theme)", draw)
        check_font(self, braces(INSTALLER, INSTALLER.index("fn layout<'a>(")))
        check_font(self, braces(INSTALLER, INSTALLER.index("fn picture(")))


@unittest.skipUnless(motion_window.compiler_available(), "needs Windows and Cargo")
class BuildsTests(unittest.TestCase):
    def test_both_render_programs_compile_with_the_pins(self):
        with tempfile.TemporaryDirectory() as folder:
            self.assertTrue(motion_window.compile_window(Path(folder)).is_file())
        import make_install_motion
        with tempfile.TemporaryDirectory() as folder:
            self.assertTrue(make_install_motion.compile_shim(Path(folder)).is_file())


if __name__ == "__main__":
    unittest.main()
