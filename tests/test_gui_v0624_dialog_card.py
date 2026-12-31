"""Native window checks and the corresponding desktop observations."""
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]


class SourceTests(unittest.TestCase):
    def test_the_page_and_actions_belong_to_one_card(self):
        source = (ROOT / "src/rust/crates/car-ui/src/dialog.rs").read_text(encoding="utf-8")
        self.assertIn('tree.add(card, column().grow(1), None).unwrap()', source)
        self.assertIn('let foot = tree.add(card, style, None).unwrap();', source)
        self.assertIn('accept = Some(add(&mut tree, foot, Style::default(), affirm));', source)
        self.assertIn('cancel = Some(add(&mut tree, foot, Style::default(), dismiss));', source)
        self.assertIn('start: dips(available - a),', source)

    def test_no_spare_buttons_and_close_cancels(self):
        source = (ROOT / "src/rust/crates/car-ui/src/dialog.rs").read_text(encoding="utf-8")
        self.assertIn('Answer::Notice | Answer::Page { .. } => {}', source)
        source = (ROOT / "src/rust/crates/car-ui/src/dialog/orders.rs").read_text(encoding="utf-8")
        self.assertIn('Close if !prior.child && !prior.dirty => Some(Outcome::Cancel),', source)
        self.assertIn('Close if prior.dirty && !prior.child => assert!(state.close_requested),', source)
        # Close ends it, but under a dialog of its own, and over words not kept yet it asks first.
        session = (ROOT / "src/rust/crates/car-ui/src/dialog/session.rs").read_text(encoding="utf-8")
        self.assertRegex(session, r"Close \| Accept if self\.child => return None,\s*"
                                  r"Close if self\.dirty => self\.close_requested = true,\s*"
                                  r"_ => \{\s*self\.ended = true;\s*self\.visible = false;\s*return Some\(match e \{\s*"
                                  r"Accept => Outcome::Accept,\s*_ => Outcome::Cancel,")

    def test_the_veil_matches_the_owner_and_contrast_setting(self):
        source = (ROOT / "src/rust/crates/car-ui/src/dialog.rs").read_text(encoding="utf-8")
        self.assertIn('Appearance::Contrast(_) => return None,', source)
        self.assertIn('Appearance::Dark => (0.32_f64, Token::ShadowDark),', source)
        self.assertIn('Appearance::Light => (0.20, Token::Ink),', source)
        self.assertIn('shade(bytes, (at.w, at.h), owner.dpi().scale(), theme, corner, ink)', source)

    def test_live_observations_are_preserved(self):
        import json
        data = json.loads((ROOT / "tests/data/window_screen_cases.json").read_text(encoding="utf-8"))
        cases = [r["case"] for r in data["cases"] if r["source"] == "tests/test_gui_v0624_dialog_card.py" and r["observe"].strip()]
        self.assertEqual(cases, [
            'DialogCardTests.test_the_veil_is_on_before_the_dialog_is_seen',
            'DialogCardTests.test_a_dialog_fades_in_from_clear_once_painted_and_only_where_motion_is_allowed',
            'DialogCardTests.test_a_dialog_slow_to_paint_still_fades_from_near_clear',
        ])
