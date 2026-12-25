use super::*;
use crate::wire::{decode, text};
use std::{cell::RefCell, rc::Rc};

#[derive(Default)]
struct StandIn(Rc<RefCell<Vec<String>>>, bool);
impl Popup for StandIn {
    fn visible(&self) -> bool {
        self.1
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
    fn tick(&mut self, _: &Clock, _: &Icon) -> Option<Duration> {
        None
    }
    fn openings(&self) -> u64 {
        0
    }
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
