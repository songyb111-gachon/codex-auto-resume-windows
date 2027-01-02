use super::*;
use crate::actions::tests::*;
use crate::page::{Book, ResultOf};
use car_surface::wire::Part;
use car_ui::dialog::Outcome;

#[test]
fn both_ways_off_ask_before_their_distinct_writes() {
    let d = data("pending");
    let w = Words {
        locale: "en",
        data: &d,
    };
    let row = map(r#"{"thread_id":"t","interruption_id":"i","thread_enabled":true}"#);
    for (action, command) in [
        (Action::Switch, "interruption-recovery"),
        (Action::Thread, "cancel-thread"),
    ] {
        let mut state = actions::Actions::default();
        let mut out = vec![];
        state.start(action, Some(&row), true, &w, &mut out);
        assert!(matches!(out.pop(), Some(Effect::Ask("question", _))));
        state.receive(
            Message::Answered("question", ResultOf::Dialog(Outcome::Accept, None)),
            &w,
            &mut out,
        );
        assert!(matches!(out.pop(),Some(Effect::Call(_,call,_)) if call.command==command));
    }
}

#[test]
fn only_the_conversation_can_be_turned_on() {
    let d = data("pending");
    let w = Words {
        locale: "en",
        data: &d,
    };
    let row = map(r#"{"thread_id":"t","row_key":"off:t","off_only":true,"thread_enabled":false}"#);
    for action in [Action::Thread, Action::Switch] {
        let mut state = actions::Actions::default();
        let mut out = vec![];
        state.start(action, Some(&row), false, &w, &mut out);
        assert!(matches!(out.pop(), Some(Effect::Ask("question", _))));
        state.receive(
            Message::Answered("question", ResultOf::Dialog(Outcome::Accept, None)),
            &w,
            &mut out,
        );
        assert!(
            matches!(out.pop(),Some(Effect::Call(_,call,_)) if call.command=="thread-enabled" && !call.argument.contains("interruption_id"))
        );
    }
    for action in [
        Action::Retry,
        Action::Cancel,
        Action::Timeline,
        Action::Postpone("m5"),
        Action::Release,
        Action::Message,
        Action::Once,
        Action::Rescan,
        Action::All,
    ] {
        assert!(!action.offered(Some(&row), false, 0.));
    }
}

#[test]
fn disabled_rows_are_last_spoken_and_never_counted() {
    use car_machine::json::Value;
    use car_surface::wire::PendingRow;
    use car_ui::{
        controls::{Control, Input, Key as ButtonKey},
        list::providers::Providers,
    };
    let mut d = data("pending");
    let read = |s: &str| PendingRow::read(Value::Object(map(s))).unwrap();
    d.snapshot.as_mut().unwrap().pending = Part::Got(vec![]);
    d.off_conversations = Some(vec![
        read(r#"{"thread_id":"a","name":"A"}"#),
        read(
            r#"{"thread_id":"b","name":"B","category":"usage_limit","completed_at":1799999999.0}"#,
        ),
        read(r#"{"thread_id":"c","name":"C","category":"timeout","completed_at":1799999990.0}"#),
    ]);
    assert_eq!(d.counts().unwrap(), crate::data::Counts::default());
    matrix(false, |layout, _, skin| {
        let mut book = Book::default();
        let mut shell = mount(layout, &d, &mut book);
        audit(&shell, layout, skin);
        let rows = list(&shell).rows();
        assert_eq!(
            rows.iter().map(|r| r.cells[0].as_str()).collect::<Vec<_>>(),
            ["B", "C", "A"]
        );
        let chip = d.word(layout.locale, "overlay.thread_disabled");
        assert_eq!(rows[0].cells[1], chip);
        assert!(
            rows.iter()
                .all(|r| r.switch == Some(false) && r.cells[3].is_empty() && r.cells[4] == "—")
        );
        let gates = shell
            .tree
            .get::<Gates>(shell.nodes.id("pending.gates").unwrap())
            .unwrap();
        assert!(gates.checks.rows.is_empty());
        assert!(
            gates
                .checks
                .body
                .contains(&d.word(layout.locale, "why.thread_disabled"))
        );
        assert!(gates.checks.body.contains(&rows[0].cells[2]));
        let mut providers = Providers::default();
        let (nodes, _) = providers.read(&shell.tree, layout.clock, "", None, layout.room.flow);
        assert!(nodes.iter().any(|n| n.said.name.contains(&chip)));
        assert!(
            !nodes
                .iter()
                .any(|n| n.said.name == d.word(layout.locale, "pending.empty"))
        );
        let v = view(&mut shell, &d, layout);
        let id = v.nodes.id(LIST).unwrap();
        let at = table::at(&v, id);
        v.tree.change::<List>(id, |l| {
            assert_eq!(
                l.handle(at, Input::KeyDown(ButtonKey::Space)).event,
                Some(Hit::Toggle("off:b".into()))
            );
            None
        });
        book.send(Message::Press("pending.thread"), &d);
        book.flush(&mut d, 0);
        assert_eq!(book.dialogs.len(), 1);
    });
    d.snapshot.as_mut().unwrap().pending = Part::Got(vec![read(
        r#"{"thread_id":"a","interruption_id":"r","code":"scheduled","name":"Z"}"#,
    )]);
    matrix(false, |layout, _, _| {
        let mut shell = mount(layout, &d, &mut Book::default());
        let v = view(&mut shell, &d, layout);
        let mut order = actions::order::Order::default();
        for i in 0..6 {
            order.click(i);
            let mut rows = table::records(&v, true).unwrap();
            order.pending(&mut rows, v.locale);
            disabled::append(&v, &mut rows);
            assert_eq!(
                rows.iter()
                    .map(|(_, r)| r.cells[0].as_str())
                    .collect::<Vec<_>>(),
                ["Z", "B", "C"]
            );
        }
    });
}

#[test]
fn keyboard_and_row_menu_ask_then_enable_the_same_conversation() {
    use car_machine::json::Value;
    use car_surface::wire::PendingRow;
    matrix(false, |layout, _, _| {
        for keys in [&[32_u16][..], &[93, 13]] {
            let mut d = data("pending");
            d.snapshot.as_mut().unwrap().pending = Part::Got(vec![]);
            d.off_conversations = Some(vec![
                PendingRow::read(Value::Object(map(
                    r#"{"thread_id":"one","name":"Example"}"#,
                )))
                .unwrap(),
            ]);
            let mut book = Book::default();
            let mut shell = mount(layout, &d, &mut book);
            shell.nodes.focused = shell.nodes.id(LIST);
            for &code in keys {
                let key = Event::Key(car_platform::ui::window::Key {
                    code,
                    held: Default::default(),
                    down: true,
                    again: false,
                });
                assert!(book.input(&key, Some(LIST), &mut view(&mut shell, &d, layout)));
            }
            book.flush(&mut d, 0);
            assert!(d.drain().is_empty());
            assert_eq!(book.dialogs.pop_front().unwrap().1, "question");
            book.send(
                Message::Answered("question", ResultOf::Dialog(Outcome::Accept, None)),
                &d,
            );
            book.flush(&mut d, 0);
            let calls = d.drain();
            assert_eq!(calls.len(), 1);
            assert_eq!(calls[0].1.command, "thread-enabled");
            assert_eq!(calls[0].1.argument, r#"{"thread_id":"one","enabled":true}"#);
        }
    });
}

#[test]
fn a_fresh_overview_needs_just_one_supplement_when_pending_opens() {
    use crate::{bridge::Call, data::Read};
    let mut d = data("overview");
    d.show("pending", 1);
    d.show("pending", 2);
    assert_eq!(d.drain(), [(Read::Dashboard, Call::pending_dashboard())]);
    let mut answer = crate::data::tests::golden("dashboard");
    let Ok(car_surface::wire::Reply::Ok(fields)) = &mut answer else {
        panic!("dashboard fixture");
    };
    fields.insert(
        "off_conversations".into(),
        car_machine::json::from_str(r#"[{"thread_id":"one"}]"#).unwrap(),
    );
    d.complete(Read::Dashboard, answer, 3);
    assert!(d.snapshot.is_some());
    assert_eq!(d.off_conversations.as_ref().unwrap().len(), 1);
    d.show("pending", 4);
    assert!(d.drain().is_empty());
}
