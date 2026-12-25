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

fn host() -> (Host, std::sync::mpsc::Receiver<Action>) {
    let (actions, rx) = crate::stage::actions();
    let mut host = Host::new(actions.clone()).with(Box::new(Live));
    host.icon = Icon::create(&Value::Null, actions);
    host.views.popup = Some(Box::<StandIn>::default());
    (host, rx)
}
#[test]
fn ledger_hold_at_open() {
    use crate::stage::presence::SAVER;
    let (mut h, _) = host();
    for (status, want) in [
        (Some(true), Motion::OnceOnly),
        (None, Motion::All),
        (Some(true), Motion::OnceOnly),
        (Some(false), Motion::All),
    ] {
        SAVER.set(status);
        h.open(Open::Show);
        assert_eq!(h.clock.motion(), want);
        h.views.hide();
    }
    h.actions.log.flush(Duration::from_secs(1));
}
#[test]
fn ledger_hold_after_session() {
    let (mut h, _) = host();
    for (code, want) in [
        (7, Motion::OnceOnly),
        (2, Motion::OnceOnly),
        (8, Motion::OnceOnly),
        (1, Motion::All),
    ] {
        h.icon
            .as_ref()
            .unwrap()
            .tray
            .messages
            .borrow_mut()
            .push_back(Message::Session(code));
        h.messages();
        assert_eq!(h.clock.motion(), want);
    }
    h.actions.log.flush(Duration::from_secs(1));
}

#[test]
fn ledger_commands_and_failure_seen() {
    use std::sync::mpsc::TryRecvError;
    let (mut h, rx) = host();
    for id in [0, 7, u32::MAX] {
        h.act(id)
    }
    assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));
    for was in [true, false] {
        h.paused = was;
        assert_eq!(menu::action(2, was), Some(Action::Toggle(was)));
        h.act(2);
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            Action::Toggle(was)
        );
    }
    for flag in ["failure_unseen", "unconfirmed_unseen"] {
        let icon = h.icon.as_mut().unwrap();
        icon.content.snapshot = crate::wire::object([("failures", 1.into()), (flag, true.into())]);
        icon.refresh(false);
        assert!(icon.unseen());
        h.act(6);
        assert!(rx.try_recv().is_err());
        h.draw();
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            Action::FailureSeen
        );
        h.draw();
        assert!(!h.views.want_seen);
        let icon = h.icon.as_mut().unwrap();
        icon.content.snapshot = crate::wire::object([("failures", 1.into()), (flag, false.into())]);
        icon.refresh(false);
        assert!(!icon.unseen());
        h.act(6);
        h.draw();
        assert!(rx.try_recv().is_err());
    }
    h.actions.log.flush(Duration::from_secs(1));
}
#[test]
fn ledger_menu_retry_and_hover() {
    use crate::stage::{ERROR, NATIVE};
    let (mut h, _) = host();
    h.views.popup = None;
    h.input(Input::Move);
    assert!(h.tip.is_none());
    h.input(Input::Tip((900, 670)));
    assert!(h.tip.is_some());
    ERROR.set(Some("SetForegroundWindow"));
    h.menu();
    assert!(h.tip.is_none() && h.menu.is_none() && !h.menu_broken);
    assert_eq!(NATIVE.get(), 1);
    h.menu();
    assert!(h.menu.is_some());
    ERROR.set(Some("drawing"));
    h.menu();
    assert!(h.menu_broken && h.menu.is_none());
    h.menu();
    assert_eq!(NATIVE.get(), 3);
    h.actions.log.flush(Duration::from_secs(1));
}
