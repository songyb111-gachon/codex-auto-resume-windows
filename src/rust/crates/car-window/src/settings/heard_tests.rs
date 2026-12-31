//! The power card on an open page: what is no news leaves it, and what another place did reaches it.
use super::{
    interaction::page,
    power_tests::{calls, offers, on, send, with},
    tests::{data, reply},
    *,
};

const ARMED: &str =
    r#""armed":{"action":"shut_down","after":"all_recovered","repeat":"once","grace_seconds":300}"#;
fn status(power: &str) -> Answer {
    let power = if power.is_empty() {
        String::new()
    } else {
        format!(r#","power_action":{{{power}}}"#)
    };
    reply(&format!(
        r#"{{"ok":true,"status":{{"watcher_running":true{power}}}}}"#
    ))
}
/// One answered question of the open page.
fn polled(d: &mut Data, power: &str) {
    for i in 0..5 {
        d.live_tick(i, || 0, false);
    }
    assert!(d.loading(Read::Failure));
    d.complete(Read::Failure, status(power), 5);
}
fn help(v: &View<'_>) -> String {
    let id = v.nodes.id(power::SWITCH).unwrap();
    v.tree.get::<PowerSwitch>(id).unwrap().said().help.into()
}

#[test]
fn a_list_that_changed_and_a_status_that_failed_leave_an_armed_action_on() {
    let mut d = data(0);
    let view = format!(r#"{{{ARMED},"shown":null,"last":null}}"#);
    page(&data(0), |s, v, _, _| {
        assert!(!on(v));
        send(s, v, Message::Press(power::SWITCH));
        let yes = Message::Answered("power.confirm", ResultOf::Dialog(Outcome::Accept, None));
        assert_eq!(calls(&send(s, v, yes)), ["power-arm"]);
        let armed = reply(&format!(r#"{{"ok":true,"result":{view}}}"#));
        send(s, v, Message::Reply("power-arm", armed));
        let reread = reply(&format!(r#"{{"ok":true,"result":{{"view":{view}}}}}"#));
        send(s, v, Message::Reply("power-action", reread));
        assert!(on(v));
        // The demonstration's row moves on: a new list, and no status with it.
        d.snapshot_revision += 1;
        send(s, &mut with(v, &d), Message::Tick);
        assert!(on(v), "a changed list says nothing of the power action");
        d.complete(
            Read::Dashboard,
            reply(r#"{"ok":true,"status_error":"busy","pending":[],"history":[],"week":{}}"#),
            1,
        );
        send(s, &mut with(v, &d), Message::Tick);
        assert!(on(v), "a status that was not read says nothing either");
        let mut v = with(v, &d);
        assert_eq!(
            calls(&send(s, &mut v, Message::Press(power::SWITCH))),
            ["power-disarm"]
        );
    });
}

#[test]
fn an_open_page_follows_the_countdown_and_a_turning_off_from_elsewhere() {
    let mut d = offers(4);
    page(&offers(4), |s, v, _, _| {
        assert!(on(v));
        polled(
            &mut d,
            &format!(r#"{ARMED},"shown":{{"phase":"grace","grace_until":1800000300}},"last":null"#),
        );
        send(s, &mut with(v, &d), Message::Tick);
        assert!(on(v));
        let words = Words {
            locale: "en",
            data: &d,
        };
        let time = words.clock_time(1800000300.);
        assert_eq!(
            help(v),
            words.field("power.state.grace.shut_down", "time", time)
        );
        polled(&mut d, "");
        send(s, &mut with(v, &d), Message::Tick);
        assert!(!on(v));
        assert_eq!(help(v), v.word("power.state.off"));
        assert!(!d.busy.waiting());
    });
}

/// Asked before the action was turned off here, answered after it.
#[test]
fn a_question_older_than_the_persons_own_switch_changes_nothing() {
    let mut d = offers(4);
    page(&offers(4), |s, v, _, _| {
        for i in 0..5 {
            d.live_tick(i, || 0, false);
        }
        let press = Message::Press(power::SWITCH);
        assert_eq!(calls(&send(s, &mut with(v, &d), press)), ["power-disarm"]);
        let done = reply(r#"{"ok":true,"result":{"changed":true}}"#);
        send(s, &mut with(v, &d), Message::Reply("power-disarm", done));
        let off = reply(r#"{"ok":true,"result":{"view":{"armed":null,"shown":null,"last":null}}}"#);
        send(s, &mut with(v, &d), Message::Reply("power-action", off));
        d.complete(Read::Failure, status(ARMED), 5);
        send(s, &mut with(v, &d), Message::Tick);
        assert!(!on(v));
        polled(&mut d, ARMED);
        send(s, &mut with(v, &d), Message::Tick);
        assert!(on(v), "the next one is news again");
    });
}

/// Save asks for the switch, first reads what is registered, and the person turns it back meanwhile.
#[test]
fn a_switch_turned_back_after_save_began_stays_and_is_unsaved() {
    for registered in [true, false] {
        let mut d = data(0);
        d.status = None;
        page(&d, |s, v, _, _| {
            let switch = || Message::Press("setting.__startup");
            send(s, v, switch());
            assert_eq!(calls(&send(s, v, Message::Press("save"))), ["update"]);
            let asked = send(s, v, Message::Reply("save", reply(r#"{"ok":true}"#)));
            assert_eq!(calls(&asked), ["status"]);
            send(s, v, switch());
            assert!(!s.model.startup);
            let read = format!(r#"{{"ok":true,"status":{{"startup_enabled":{registered}}}}}"#);
            let out = send(s, v, Message::Reply("startup.read", reply(&read)));
            if !registered {
                assert_eq!(
                    calls(&out),
                    ["startup"],
                    "as it was asked when Save was pressed"
                );
                send(s, v, Message::Reply("startup", reply(r#"{"ok":true}"#)));
            }
            assert!(!s.model.startup, "registered: {registered}");
            assert_eq!(s.model.registered, Some(true));
            assert!(s.dirty(), "registered: {registered}");
        });
    }
}
