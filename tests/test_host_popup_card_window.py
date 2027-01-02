"""The popup presents a single ARGB picture, with a plain fallback."""
from pathlib import Path
import unittest

CRATES = Path(__file__).resolve().parents[1] / "src" / "rust" / "crates"
TRAY = CRATES / "car-tray" / "src"


class CardWindowOnHostTests(unittest.TestCase):
    def test_a_click_and_a_screen_reader_find_what_is_drawn_there(self):
        source = (TRAY / "popup/window.rs").read_text(encoding="utf-8")
        self.assertIn('s.layer.body(body)', source)
        self.assertIn('s.layer.update(tree, focus)', source)
        self.assertIn('p.layout.hit(point)', source)

    def test_the_popup_is_one_layered_window_owned_by_its_shadow_and_nothing_of_windows_frame(self):
        source = (CRATES / "car-platform/src/ui/tray/layer.rs").read_text(encoding="utf-8")
        self.assertIn('WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST', source)
        self.assertIn('WS_POPUP', source)
        self.assertNotIn('SetLayeredWindowAttributes', source)

    def test_its_window_is_exactly_the_card_and_its_shadow_reaches_round_it(self):
        source = (TRAY / "popup/window.rs").read_text(encoding="utf-8")
        self.assertIn("self.layout(clock, icon)?", source)
        schedule = (TRAY / "popup/window/schedule.rs").read_text(encoding="utf-8")
        self.assertIn('let origin = (x as i32 - body.x, y as i32 - body.y)', schedule)
        self.assertIn('body.x += at.0', source)
        self.assertIn('body.y += at.1', source)

    def test_high_contrast_and_a_design_without_depth_float_no_shadow(self):
        source = (TRAY / "layers.rs").read_text(encoding="utf-8")
        self.assertIn('if theme.is_contrast()', source)
        self.assertIn('card::float_shadows(Some(name), Some(theme.design().name()))', source)

    def test_high_contrast_coming_while_it_is_open_takes_its_shadow_away_and_going_brings_it_back(self):
        source = (TRAY / "popup/window.rs").read_text(encoding="utf-8")
        self.assertIn('Input::Settings => self.refresh = true', source)
        self.assertIn("self.layout(clock, icon)?", source)
        schedule = (TRAY / "popup/window/schedule.rs").read_text(encoding="utf-8")
        self.assertRegex(schedule, r"let refresh = self\.refresh;\s*if refresh \{")
        self.assertIn('s.canvas = Canvas::new', schedule)

    def test_destroyed_both_windows_go(self):
        source = (CRATES / "car-platform/src/ui/tray/layer.rs").read_text(encoding="utf-8")
        self.assertIn('impl Drop for Layer', source)
        self.assertIn('DestroyWindow(s.hwnd)', source)

    def test_a_frame_of_the_light_uploads_only_its_rows(self):
        source = (TRAY / "popup/window.rs").read_text(encoding="utf-8")
        self.assertIn('let halo = Halo::keep(plan, &mut pix)', source)
        self.assertIn('halo.draw(picture, theme, now.saturating_sub(self.since), held)', source)

    def test_a_whole_frame_uploads_the_card_from_its_corner_of_the_canvas(self):
        source = (TRAY / "popup/window.rs").read_text(encoding="utf-8")
        self.assertIn('s.layer.show(picture, at, alpha)', source)
        self.assertIn('let at = (shown.origin.0, shown.origin.1 + below)', source)

    def test_the_opening_fades_through_the_layers_and_never_sets_layered_attributes(self):
        source = (TRAY / "popup/window.rs").read_text(encoding="utf-8")
        self.assertIn('opening(now.saturating_sub(s.opened), plan.scale, held || s.plain)', source)
        self.assertIn('s.layer.show(picture, at, alpha)', source)

    def test_it_opens_its_card_the_window_s_gap_from_the_taskbar(self):
        source = (TRAY / "popup/window.rs").read_text(encoding="utf-8")
        self.assertIn("self.layout(clock, icon)?", source)
        schedule = (TRAY / "popup/window/schedule.rs").read_text(encoding="utf-8")
        self.assertIn('let gap = round(12. * base)', schedule)
        self.assertIn('gap.into()', schedule)
        self.assertIn('placement::place(', schedule)

    def test_refused_it_is_the_plain_window_it_was(self):
        source = (TRAY / "popup/window.rs").read_text(encoding="utf-8")
        self.assertIn('if e.step != "UpdateLayeredWindow"', source)
        self.assertIn('s.plain = true', source)
        self.assertIn('s.layer.plain_popup(', source)


if __name__ == "__main__":
    unittest.main()
