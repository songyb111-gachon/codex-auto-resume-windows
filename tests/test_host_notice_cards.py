"""Native card input and hold policy. See card/ledger.rs and cards/tests.rs."""
from pathlib import Path
import unittest

CRATES = Path(__file__).resolve().parents[1] / "src" / "rust" / "crates"
TRAY = CRATES / "car-tray" / "src"


class CardClickOnHostTests(unittest.TestCase):
    def test_a_click_on_the_face_opens_where_the_notice_is_about_and_the_card_goes(self):
        source = (TRAY / "card.rs").read_text(encoding="utf-8")
        self.assertIn('let request = click(&c.vm, target)', source)
        self.assertIn('self.clicked(actions, now, request)', source)

    def test_a_button_still_does_only_what_it_says(self):
        source = (TRAY / "card.rs").read_text(encoding="utf-8")
        self.assertIn('(!uri.is_empty()).then(|| Action::NoticeAction(uri.to_owned()))', source)
        self.assertIn('pressed == Some(action(target))', source)

    def test_a_right_click_and_a_demo_s_face_open_nothing(self):
        source = (TRAY / "card.rs").read_text(encoding="utf-8")
        self.assertRegex(source, 'right: true,\\s*down: false,\\s*\\.\\.\\s*\\}\\s*\\| Input::Dismiss => self.clicked\\(actions, now, None\\)')



class CardStayOnHostTests(unittest.TestCase):
    def test_a_hold_until_clicked_never_runs_out_and_asks_for_no_timer(self):
        source = (TRAY / "cards.rs").read_text(encoding="utf-8")
        self.assertIn('motion: CardMotion::new(now, hold, reduced, None)', source)
        self.assertIn('self.motion.retire(now, false)', source)

    def test_the_card_of_a_notice_that_stays_holds_until_it_is_clicked(self):
        source = (TRAY / "cards.rs").read_text(encoding="utf-8")
        self.assertRegex(source, 'let hold = if flag\\(notice, "stays"\\) \\{\\s*model::UNTIL_CLICKED')
        self.assertIn('Slot::new(card, size, notice, now, reduced, hold)', source)


if __name__ == "__main__":
    unittest.main()
