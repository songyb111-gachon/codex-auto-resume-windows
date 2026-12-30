//! A button held down in a dialog while the window under it builds its page again, as each new reading makes it.
use super::*;
use car_platform::ui::{
    Point,
    window::{Held, Press},
};

fn accept(own: &Own) -> Point {
    let found = own.session.with_dialog(|d| {
        let mut found = None;
        d.tree.walk(|seen| {
            if Some(seen.id) == d.accept {
                found = Some(seen.shown)
            }
        });
        found.unwrap()
    });
    let r = found.unwrap();
    Point {
        x: (r.x + r.w / 2.) * own.text,
        y: (r.y + r.h / 2.) * own.text,
    }
}
fn give(b: &Bench, event: Pointer) {
    let mail = &b.own(0).mail;
    mail.borrow_mut().0.push_back(Event::Pointer(event));
}

#[test]
#[ignore = "gui_lock.sh, a hidden window and its dialogs, never shown"]
fn a_press_is_one_press_while_the_window_under_the_dialog_is_built_again() {
    asking(|bench, surface, s| {
        for key in ["versions", "low"] {
            send(bench, surface, key);
            bench.step(surface, s);
            let at = accept(bench.own(0));
            let press = Press::Left;
            give(
                bench,
                Pointer::Down {
                    at,
                    press,
                    twice: false,
                    held: Held::default(),
                },
            );
            bench.step(surface, s);
            let holds = |b: &Bench| b.own(0).session.with_window(Window::captured);
            assert_eq!(holds(bench), Some(true), "{key}");
            // What the window's loop does each time its page is built again.
            capture(&bench.owner, &bench._mail, false);
            assert_eq!(holds(bench), Some(true), "{key}");
            bench.step(surface, s);
            assert_eq!(TOLD.take(), [], "{key}");
            give(bench, Pointer::Up { at, press });
            bench.step(surface, s);
            assert_eq!(TOLD.take(), [(key, Outcome::Accept)]);
        }
    })
}
