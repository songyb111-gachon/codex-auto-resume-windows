"""Menu commands, action isolation and failure acknowledgements in the native tray."""
from scripts.build import ref26
from pathlib import Path
import unittest

CRATES = Path(__file__).resolve().parents[1] / "src" / "rust" / "crates"
TRAY = CRATES / "car-tray" / "src"


class TrayMenuOnHostTests(unittest.TestCase):
    def test_open_opens(self):
        source = (TRAY / "menu.rs").read_text(encoding="utf-8")
        self.assertIn('1 | 4 => Action::Dashboard', source)
        self.assertRegex(source, '"pending".into\\(\\)\\s*\\} else \\{\\s*Value::Null')

    def test_stop_stops(self):
        source = (TRAY / "menu.rs").read_text(encoding="utf-8")
        self.assertIn('3 => Action::Stop,', source)

    def test_the_one_item_that_changes_its_mind_is_told_which_way(self):
        source = (TRAY / "surfaces.rs").read_text(encoding="utf-8")
        self.assertIn('menu::action(id, self.paused, &self.power_nonce)', source)
        self.assertIn('self.actions.ask(a, move |answer|', source)

    def test_closing_the_menu_without_choosing_does_nothing(self):
        source = (TRAY / "menu.rs").read_text(encoding="utf-8")
        source = source.split("pub fn action(", 1)[1].split("\n}", 1)[0]
        self.assertNotIn('0 =>', source)
        self.assertIn('_ => return None', source)

    def test_an_id_that_is_not_a_menu_item_does_nothing(self):
        source = (TRAY / "menu.rs").read_text(encoding="utf-8")
        source = source.split("pub fn action(", 1)[1].split("\n}", 1)[0]
        self.assertEqual(source.count("=>"), 5)
        self.assertIn('_ => return None', source)

    def test_an_action_that_throws_is_logged_and_never_ends_the_watcher(self):
        source = (TRAY / "pump.rs").read_text(encoding="utf-8")
        self.assertIn('let result = catch(|| work(&*this.core))', source)
        self.assertRegex(source, 'if result.is_err\\(\\) \\{\\s*this.log.write\\("tray action failed')

    def test_a_menu_with_nothing_wired_to_it_is_harmless(self):
        source = (TRAY / "surfaces.rs").read_text(encoding="utf-8")
        self.assertIn('else if let Some(a) = menu::action(', source)
        self.assertIn('self.actions.post(a)', source)

    def test_pending_opens_the_page_where_those_actions_live(self):
        source = (TRAY / "menu.rs").read_text(encoding="utf-8")
        self.assertRegex(source, 'page: if id == 4 \\{\\s*"pending".into')

    def test_the_menu_numbers_are_the_references(self):
        reference = ref26.source("src/codex_auto_resume/ui/tray/menu.py").read_text(encoding="utf-8")
        self.assertIn("MENU_OPEN, MENU_TOGGLE, MENU_STOP, MENU_PENDING = 1, 2, 3, 4", reference)
        self.assertIn("MENU_POWER_OFF = 5", reference)
        menu = (TRAY / "menu.rs").read_text(encoding="utf-8")
        for command in ("1 | 4 => Action::Dashboard", "2 => Action::Toggle", "3 => Action::Stop", "5 => Action::DisarmPower"):
            self.assertIn(command, menu)



class IconOnHostTests(unittest.TestCase):
    def test_every_second_the_icon_asks_and_the_shell_is_told_what_it_found(self):
        source = (TRAY / "icon.rs").read_text(encoding="utf-8")
        self.assertIn('let tip = self.parts().tooltip()', source)
        self.assertIn('self.tray.notify(Change::Modify, &tip, system)', source)

    def test_a_click_that_opens_the_popup_sees_the_failure(self):
        source = (TRAY / "surfaces.rs").read_text(encoding="utf-8")
        self.assertIn('self.views.want_seen = icon.unseen() && shown(&self.views.popup)', source)
        self.assertIn('self.actions.post(Action::FailureSeen(at))', source)

    def test_the_icon_asks_the_control_layer_and_nothing_else_decides(self):
        source = (TRAY / "icon.rs").read_text(encoding="utf-8")
        self.assertIn('let unseen = |key| failures && get(s, key) == &Value::Bool(true)', source)
        self.assertIn('unseen("failure_unseen")', source)

    def test_opening_the_popup_sees_it_and_only_when_it_is_shown(self):
        source = (TRAY / "surfaces.rs").read_text(encoding="utf-8")
        self.assertIn('self.acknowledge(painted)', source)
        self.assertIn('self.views.want_seen = false;', source)


if __name__ == "__main__":
    unittest.main()
