use super::*;
use crate::wire::{decode, text};
use std::{cell::RefCell, rc::Rc};

#[derive(Default)]
struct StandIn(Rc<RefCell<Vec<String>>>, bool);
impl Popup for StandIn {
    fn visible(&self) -> bool {
        self.1
    }
    fn pending(&self) -> bool {
        false
    }
    fn attention(&self) -> bool {
        true
    }
    fn open(&mut self, why: Open, _: Option<Pixels>) -> Drawn<()> {
        self.0.borrow_mut().push(format!("{why:?}"));
        self.1 = true;
        Ok(())
    }
    fn hide(&mut self) {
        self.1 = false
    }
    fn snapshot(&mut self, view: &Value) {
        self.0.borrow_mut().push(text(view, "id").into())
    }
    fn strings(&mut self, _: &Content) {}
    fn settings(&mut self, _: &Value) {}
    fn tick(&mut self, _: &Clock, _: &Icon) -> Drawn<(Option<Duration>, bool)> {
        Ok((None, self.visible()))
    }
    fn openings(&self) -> u64 {
        0
    }
}
#[test]
fn second_right_click_delivers_the_first_menus_release() {
    let mut old = Some(Some(Outcome::Chosen(2)));
    assert_eq!(
        dismiss_menu(&mut old, Option::take),
        Some(Outcome::Chosen(2))
    );
    assert!(old.is_none());
}
#[test]
fn failure_seen_requires_a_presented_frame() {
    let mut views = Views {
        want_seen: true,
        popup: Some(Box::new(StandIn(Default::default(), true))),
        ..Default::default()
    };
    assert_eq!(
        views.frame(|_| Ok((Some(Duration::ZERO), false))),
        Ok((Some(Duration::ZERO), false))
    );
    assert_eq!(views.frame(|_| Ok((None, true))), Ok((None, true)));
    assert_eq!(views.frame(|_| Ok((None, true))), Ok((None, false)));
}
#[test]
fn cancelling_before_paint_cannot_acknowledge_on_the_next_double_click() {
    let mut views = Views {
        want_seen: true,
        popup: Some(Box::new(StandIn::default())),
        ..Default::default()
    };
    assert_eq!(views.frame(|_| Ok((None, false))), Ok((None, false)));
    views
        .open(Open::Double, None, || panic!("already created"))
        .unwrap();
    assert_eq!(views.frame(|_| Ok((None, true))), Ok((None, false)));
}
#[test]
fn delayed_layer_failure_disables_the_popup() {
    let mut views = Views {
        want_seen: true,
        popup: Some(Box::new(StandIn(Default::default(), true))),
        ..Default::default()
    };
    assert!(
        views
            .frame(|_| Err(car_platform::ui::DrawError {
                step: "CreateWindowExW",
                code: 5
            }))
            .is_err()
    );
    assert!(views.broken && views.popup.is_none() && !views.want_seen);
}
#[test]
fn the_first_click_gets_the_last_view_without_a_second_read() {
    let mut views = Views::default();
    let popup = StandIn::default();
    let seen = popup.0.clone();
    views.snapshot(&decode(r#"{"id":"old"}"#));
    views.snapshot(&decode(r#"{"id":"current"}"#));
    views.snapshot(&Value::Null);
    assert!(!views.attention());
    views
        .open(Open::Select { keyboard: true }, None, || {
            Ok(Box::new(popup))
        })
        .unwrap();
    assert!(views.attention());
    views.hide();
    assert!(!views.attention());
    views.snapshot(&decode(r#"{"id":"next"}"#));
    views
        .open(Open::Double, None, || panic!("created twice"))
        .unwrap();
    assert_eq!(
        *seen.borrow(),
        ["current", "Select { keyboard: true }", "next", "Double"]
    )
}
#[test]
fn only_one_closed_even_on_creation_failure_or_twice_asked() {
    let mut life = Life::default();
    assert!(!life.end());
    life.started = true;
    assert!(life.end());
    assert!(!life.end());
}
