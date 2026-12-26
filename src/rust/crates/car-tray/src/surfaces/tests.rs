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
    fn settle(&mut self, _: &Clock, _: &Icon) {
        self.0.borrow_mut().push("settle".into())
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
        icon.content.snapshot = crate::wire::object([
            (
                "failures",
                decode(r#"{"failed_at":12,"unconfirmed_at":12}"#),
            ),
            (flag, true.into()),
        ]);
        icon.refresh(false);
        assert!(icon.unseen());
        h.act(6);
        assert!(rx.try_recv().is_err());
        h.draw();
        assert_eq!(
            rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            Action::FailureSeen(12.)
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
fn cancelling_a_pending_popup_does_not_mark_the_failure_seen() {
    let (mut h, rx) = host();
    let icon = h.icon.as_mut().unwrap();
    icon.content.snapshot =
        crate::wire::object([("failures", 1.into()), ("failure_unseen", true.into())]);
    icon.refresh(false);
    h.views.popup = Some(Box::new(crate::popup::Window::new(
        &icon.content,
        h.actions.clone(),
    )));
    h.input(Input::Select(true));
    assert!(h.views.want_seen);
    h.input(Input::Select(false));
    assert!(!h.views.want_seen);
    h.draw();
    assert!(rx.recv_timeout(Duration::from_millis(300)).is_err());
    h.actions.log.flush(Duration::from_secs(1));
}

/// The first click opened it before the failure came; the second closes it with the failure on it.
#[test]
fn the_click_that_closes_the_popup_has_seen_the_failure() {
    let (mut h, rx) = host();
    let fails = |h: &mut Host, on: bool| {
        let icon = h.icon.as_mut().unwrap();
        icon.content.snapshot = crate::wire::object([
            ("failures", decode(r#"{"failed_at":20}"#)),
            ("failure_unseen", on.into()),
        ]);
        icon.refresh(false)
    };
    let popup = crate::popup::Window::new(&h.icon.as_ref().unwrap().content, h.actions.clone());
    h.views.popup = Some(Box::new(popup));
    h.views.snapshot(&decode(
        r#"{"read":true,"attention":false,"view":{"title":"Example","tasks":[]},"menus":[]}"#,
    ));
    let select = |h: &mut Host| h.open(Open::Select { keyboard: false });
    select(&mut h);
    h.draw();
    assert!(h.views.visible() && rx.try_recv().is_err());
    assert!(!h.views.presented, "the first frame is transparent");
    fails(&mut h, true);
    h.clock.tick(Duration::from_secs(1));
    h.draw();
    assert!(h.views.presented, "the failure is on an opaque frame");
    assert!(rx.try_recv().is_err());
    select(&mut h);
    assert!(!h.views.visible());
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(2)).unwrap(),
        Action::FailureSeen(20.)
    );
    h.actions.log.flush(Duration::from_secs(1));
}
/// Both clicks on the icon take what was pressed in the popup before they close it.
#[test]
fn the_icon_never_overtakes_the_popup() {
    let (mut h, _) = host();
    let told = Rc::new(RefCell::new(vec![]));
    for input in [Input::Select(false), Input::Menu, Input::Restart] {
        h.views.popup = Some(Box::new(StandIn(told.clone(), true)));
        h.input(input);
        assert_eq!(told.take()[0], "settle");
        h.menu = None;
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

#[test]
fn close_takes_the_pending_release_before_destroying_the_popup() {
    let (mut h, _rx) = host();
    assert!(h.life.begin());
    let told = Rc::new(RefCell::new(vec![]));
    h.views.popup = Some(Box::new(StandIn(told.clone(), true)));
    h.close();
    assert_eq!(told.take(), ["settle"]);
}

#[test]
fn power_menu_understands_the_watchers_snapshot() {
    for armed in ["sleep", "hibernate", "shut_down", "", "unknown"] {
        let snapshot = crate::wire::object([(
            "power_armed",
            if armed.is_empty() {
                Value::Null
            } else {
                armed.into()
            },
        )]);
        let entries = menu::items(&snapshot, &Value::Null, 0., true, true);
        let off = entries
            .iter()
            .any(|v| crate::wire::get(v, "id") == &Value::from(5));
        assert_eq!(
            off,
            matches!(armed, "sleep" | "hibernate" | "shut_down"),
            "{armed}"
        );
    }
}

#[test]
fn a_suppressed_open_never_acknowledges_a_failure() {
    let (mut h, rx) = host();
    let popup = crate::popup::Window::new(&h.icon.as_ref().unwrap().content, h.actions.clone());
    h.views.popup = Some(Box::new(popup));
    h.views.snapshot(&decode(
        r#"{"read":true,"attention":false,"view":{"title":"Example","tasks":[]},"menus":[]}"#,
    ));
    let select = Open::Select { keyboard: false };
    h.open(select);
    h.draw();
    h.open(select);
    let icon = h.icon.as_mut().unwrap();
    icon.content.snapshot = decode(r#"{"failures":{"failed_at":10},"failure_unseen":true}"#);
    icon.refresh(false);
    h.open(select);
    assert!(!h.views.visible());
    assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
}

#[test]
fn seen_names_only_the_failure_shown_at_the_click() {
    let (mut h, rx) = host();
    let icon = h.icon.as_mut().unwrap();
    icon.content.snapshot = decode(r#"{"failures":{"failed_at":10},"failure_unseen":true}"#);
    icon.refresh(false);
    h.act(6);
    h.icon.as_mut().unwrap().content.snapshot =
        decode(r#"{"failures":{"failed_at":20},"failure_unseen":true}"#);
    h.draw();
    let request = rx.recv_timeout(Duration::from_secs(5)).unwrap().request();
    assert_eq!(crate::wire::get(&request, "through"), &Value::from(10.));
}
