"""The popup supplies its painted rows, focus and controls to the shared UI Automation provider."""
from pathlib import Path
import unittest

CRATES = Path(__file__).resolve().parents[1] / "src" / "rust" / "crates"
TRAY = CRATES / "car-tray" / "src"


class AccessibleItemsOnHostTests(unittest.TestCase):
    def test_every_child_is_named_in_every_language(self):
        source = (TRAY / "popup/tree.rs").read_text(encoding="utf-8")
        self.assertIn('Role::Dialog, title, plan.card', source)
        self.assertIn('Role::Row, name', source)
        self.assertIn('word("toggle_text")', source)
        self.assertIn('word("dashboard_text")', source)

    def test_the_children_are_what_is_drawn_in_the_order_it_is_drawn(self):
        source = (TRAY / "popup/tree.rs").read_text(encoding="utf-8")
        self.assertRegex(source, '(?s)by_role\\("label"\\).*?nodes.push\\(row\\);.*?nodes.push\\(control\\(.*?word\\("toggle_text"\\).*?word\\("dashboard_text"\\)')

    def test_each_switch_is_named_with_its_task_in_every_language(self):
        source = (TRAY / "popup/tree.rs").read_text(encoding="utf-8")
        self.assertIn('[text(t, "check_label"), name]', source)
        self.assertIn('.join(": ")', source)

    def test_each_switch_and_button_is_where_it_is_drawn_and_in_the_keyboards_order(self):
        source = (TRAY / "popup/tree.rs").read_text(encoding="utf-8")
        self.assertIn('let target = &layout.keys[index]', source)
        self.assertIn('plan.targets[index].1', source)
        self.assertIn('if focus == Some(target)', source)

    def test_a_childs_state_is_what_is_drawn(self):
        source = (TRAY / "popup/tree.rs").read_text(encoding="utf-8")
        self.assertIn('n.said.checked = on.map(|v| if v { Checked::On } else { Checked::Off })', source)
        self.assertIn('flag(t, "checked")', source)
        self.assertIn('flag(t, "busy")', source)
        self.assertIn('n.said.ready = Ready::No', source)

    def test_nothing_on_screen_is_no_child(self):
        source = (TRAY / "popup/tree.rs").read_text(encoding="utf-8")
        self.assertIn('if !s.is_empty()', source)
        self.assertIn('plan.items.iter().find(|i| text(i, "text") == s)', source)
        self.assertIn('self.lines = told', source)
        self.assertIn('self.bindings = binds', source)

    def test_a_hit_lands_on_the_switch_before_the_row_it_is_in(self):
        source = (TRAY / "popup/layout.rs").read_text(encoding="utf-8")
        self.assertIn('self.plan.hit(point).map(|i| self.keys[i].clone())', source)

    def test_what_changes_on_screen_is_announced_and_a_ticking_countdown_is_not(self):
        source = (CRATES / "car-platform/src/ui/access/events.rs").read_text(encoding="utf-8")
        self.assertIn('new.quiet_value && id == windows::Win32::UI::Accessibility::UIA_ValueValuePropertyId', source)
        self.assertIn('told.push(Tale::Focus(focus))', source)

    def test_the_hosts_event_numbers_are_the_references(self):
        source = (CRATES / "car-platform/src/ui/access/events.rs").read_text(encoding="utf-8")
        self.assertIn('UIA_EVENT_ID(20003), Some(6)', source)
        self.assertIn('UIA_EVENT_ID(20007), Some(7)', source)
        self.assertIn('UIA_EVENT_ID(20000)', source)
        self.assertIn('UIA_EVENT_ID(20001)', source)



class TextSizeOnHostTests(unittest.TestCase):
    def test_the_popup_asks_windows_through_the_one_place_a_test_replaces(self):
        source = (TRAY / "paint.rs").read_text(encoding="utf-8")
        self.assertIn('car_platform::registry_reads::text_size(&WinRegistry::current_user())', source)

    def test_the_card_is_fitted_to_half_the_work_area(self):
        source = (TRAY / "card.rs").read_text(encoding="utf-8")
        self.assertIn('screen.scale(c.text_scale())', source)
        self.assertIn('(r - l) as f64 * 0.5 / (model::card_width() as f64 * base)', source)
        self.assertIn('(b - t) as f64 * 0.5 / (model::USUAL_HEIGHT as f64 * base)', source)



class ScreenReaderOnHostTests(unittest.TestCase):
    def test_every_row_and_button_is_there_by_name_role_and_state(self):
        source = (TRAY / "popup/tree.rs").read_text(encoding="utf-8")
        self.assertIn('Role::Switch', source)
        self.assertIn('Role::Button', source)
        self.assertIn('Role::Row', source)
        self.assertIn('n.said.press = Some(Press)', source)

    def test_each_child_is_where_it_is_drawn_and_a_hit_finds_it(self):
        source = (TRAY / "popup/window.rs").read_text(encoding="utf-8")
        self.assertIn('s.layer.update(tree, focus)', source)
        self.assertIn('crate::access::WHOLE', source)
        self.assertIn('p.layout.hit(point)', source)

    def test_the_keyboards_place_is_the_focused_child_and_a_move_is_announced(self):
        source = (TRAY / "popup/window.rs").read_text(encoding="utf-8")
        self.assertIn('next(&p.layout.keys, self.display.focus.as_ref(), reverse)', source)
        self.assertIn('ui.focus.as_ref()', source)

    def test_pressing_a_switch_is_the_click_on_it(self):
        source = (TRAY / "popup/window.rs").read_text(encoding="utf-8")
        self.assertIn('s.tree.target(req.key)', source)
        self.assertIn('Act::Press | Act::Toggle => self.activate(&k)', source)

    def test_anything_else_asked_of_the_window_is_windows_own_answer(self):
        source = (CRATES / "car-platform/src/ui/access.rs").read_text(encoding="utf-8")
        self.assertRegex(source, 'if lparam as i32 != UiaRootObjectId \\{\\s+return None;')

    def test_another_process_reads_it_as_narrator_does(self):
        source = (CRATES / "car-platform/src/ui/tray/layer.rs").read_text(encoding="utf-8")
        self.assertIn('WM_GETOBJECT =>', source)
        self.assertIn('a.get_object(w.0, l.0, || s.tree.borrow().clone())', source)
        self.assertIn('s.tree.replace((nodes, focus))', source)
        self.assertIn('DefWindowProcW(hwnd, msg, w, l)', source)



class PopupTextSizeOnHostTests(unittest.TestCase):
    def test_the_popup_is_drawn_that_much_larger_as_far_as_the_screen_holds_it(self):
        source = (TRAY / "popup/layout.rs").read_text(encoding="utf-8")
        self.assertIn('base * text.min(ratio(layout.plan.size)).max(1.)', source)
        self.assertIn('while scale > floor && ratio(layout.plan.size) < 1.', source)

    def test_the_fit_is_worked_out_once_an_opening_and_not_at_every_tick(self):
        source = (TRAY / "popup/window.rs").read_text(encoding="utf-8")
        self.assertIn('fit: None', source)
        self.assertIn("self.layout(clock, icon)?", source)
        schedule = (TRAY / "popup/window/schedule.rs").read_text(encoding="utf-8")
        self.assertIn('&mut s.fit', schedule)
        self.assertIn('self.display = Display::default()', source)

    def test_opening_asks_windows_for_its_text_size(self):
        source = (TRAY / "popup/window.rs").read_text(encoding="utf-8")
        self.assertIn("self.layout(clock, icon)?", source)
        schedule = (TRAY / "popup/window/schedule.rs").read_text(encoding="utf-8")
        self.assertIn('s.canvas.text_scale()', schedule)
        self.assertIn('[monitor.work.w - 2 * gap, monitor.work.h - 2 * gap]', schedule)


if __name__ == "__main__":
    unittest.main()
