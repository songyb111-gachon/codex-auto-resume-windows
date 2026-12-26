use super::*;

#[test]
fn regression_enter_dismisses_both_kinds_of_question() {
    use car_ui::clock::{Clock, Motion};
    let mut f = Features::default();
    f.c = catalog();
    let mut effects = vec![];
    f.ask(
        "advanced-send-now",
        Map::new(),
        f.c.w("confirm.send_now"),
        "Send".into(),
        &mut effects,
    );
    let mut c = f.c;
    c.adopt(crate::tests::listing());
    c.read_statement("example_feature", crate::tests::statement());
    c.read_statement(
        "early_reset",
        map(r#"{"done":true,"capability":"early_reset"}"#),
    );
    let mut q = crate::arm::Arm::new(&c, "armed", false)
        .question(&c, &Data::default())
        .unwrap();
    for choice in [None, Some((true, "Keep".into()))] {
        q.choice = choice;
        effects.push(q.ask(&c));
    }
    let clock = Clock::new(Motion::Nothing);
    let answers: Vec<_> = effects
        .into_iter()
        .map(|effect| {
            let mut d = build_dialog(effect);
            (d.focus == d.cancel, d.key(&clock, key(13)))
        })
        .collect();
    assert_eq!(answers, vec![(true, Some(Outcome::Cancel)); 3]);
}

pub(super) fn view(d: &Data, plug: &Advanced, run: impl FnOnce(&mut car_window::page::View<'_>)) {
    use car_platform::ui::{
        Drawing,
        text::{Reading, Typesetter},
    };
    use car_ui::{
        clock::{Clock, Motion},
        layout::{Flow, Style},
        theme::{Appearance, Design, Theme},
        tree::{Room, Tree},
    };
    let drawing = Drawing::new().unwrap();
    let setter = Typesetter::new(&drawing, "en", Reading::LeftToRight);
    let clock = Clock::new(Motion::Nothing);
    let room = Room {
        width: 960,
        height: 600,
        scale: 1.,
        flow: Flow::of("en"),
    };
    let mut tree = Tree::new(Style::default(), None);
    let host = tree.root();
    let mut nodes = car_window::page::Nodes::default();
    run(&mut car_window::page::View {
        tree: &mut tree,
        host,
        nodes: &mut nodes,
        data: d,
        locale: "en",
        theme: &Theme::new(Appearance::Light, Design::ALL[0], None),
        clock: &clock,
        room,
        measure: car_window::page::measure(&setter, room),
        plug,
    })
}
pub(crate) fn draw(f: &mut Features, d: &Data) {
    view(d, &Advanced::default(), |v| f.build(v))
}
fn dashboard(ids: &[&str]) -> Data {
    let rows=ids.iter().map(|s|format!(r#"{{"interruption_id":"{s}","code":"failed_retryable","capability":"headless_run"}}"#)).collect::<Vec<_>>().join(",");
    data(&format!(
        r#"{{"ok":true,"status":{{"advanced":{{"runs":[{rows}]}}}},"pending":[{rows}],"history":[],"week":{{}}}}"#
    ))
}
#[test]
fn regression_send_only_for_the_displayed_recovery() {
    row_press("send_now", "send.now.0")
}
#[test]
fn regression_stop_only_for_the_displayed_run() {
    row_press("headless_run", "run.stop.0")
}
fn row_press(id: &str, k: &'static str) {
    for latest in [&["b", "a"][..], &["b"][..]] {
        let mut f = feature(id, "unused", "{}");
        draw(&mut f, &dashboard(&["a", "b"]));
        let out = send(&mut f, &dashboard(latest), Message::Press(k));
        if latest.len() == 2 {
            assert_eq!(get(&f.question.unwrap().1, "interruption_id"), "a");
        } else {
            assert!(
                f.question.is_none()
                    && matches!(out.as_slice(), [Effect::Ask("advanced.notice", _)])
            );
        }
    }
}
#[test]
fn regression_reordered_tasks_profiles_and_rules_keep_identity() {
    let d = Data::default();
    for (cap, cmd, key, raw) in [
        (
            "power_after_tasks",
            "advanced-power-tasks",
            "task.pick.0",
            r#"{"running":[{"thread_id":"a"},{"thread_id":"b"}]}"#,
        ),
        (
            "account_switch",
            "advanced-accounts",
            "profile.0",
            r#"{"profiles":[{"id":"a"},{"id":"b"}]}"#,
        ),
        (
            "reset_credit",
            "advanced-resets",
            "rule.cancel.0",
            r#"{"rules":[{"rule_id":1,"capability":"reset_credit","state":"held"},{"rule_id":2,"capability":"reset_credit","state":"held"}]}"#,
        ),
        (
            "keep_going",
            "advanced-keep-going",
            "keep.stop.0",
            r#"{"rows":[{"thread_id":"a","state":"on"},{"thread_id":"b","state":"on"}]}"#,
        ),
    ] {
        let mut f = feature(cap, cmd, raw);
        draw(&mut f, &d);
        for (_, v) in f.c.cards.get_mut(cmd).unwrap().iter_mut() {
            if let Value::Array(a) = v {
                a.reverse()
            }
        }
        let actions = calls(send(&mut f, &d, Message::Press(key)));
        match cap {
            "account_switch" => assert!(f.accounts.ticked.contains("a")),
            "power_after_tasks" => assert!(f.draft.ticks.contains("a")),
            "reset_credit" => assert_eq!(int(&map(&actions[0].1), "rule"), 1),
            _ => assert_eq!(get(&map(&actions[0].1), "thread_id"), "a"),
        }
    }
}
#[test]
fn regression_saved_selection_updates_standard_actions() {
    use car_ui::{
        access::Act,
        list::{List, providers::Part},
    };
    let plug = Advanced::default();
    plug.lists.shared.replace(ready());
    let mut d = dashboard(&["a"]);
    d.page = "pending".into();
    plug.snapshot(d.snapshot.as_ref());
    let mut book = car_window::page::Book::default();
    view(&d, &plug, |v| {
        book.mount(car_window::pages::STANDARD[1], v);
        book.perform(
            Message::Virtual("records", Act::Choose, Part::Row("a".into())),
            v,
        );
        book.update(v);
        let retry = v.nodes.id("pending.retry").unwrap();
        assert!(v.nodes.stops.contains(&retry));
        plug.lists.shared.borrow_mut().saved = Some("prompt 2".into());
        book.update(v);
        assert_eq!(
            v.tree
                .get::<List>(v.nodes.id("records").unwrap())
                .unwrap()
                .selected()
                .unwrap()
                .key,
            "prompt 2"
        );
        assert!(!v.nodes.stops.contains(&retry));
    });
}
#[test]
fn regression_unbounded_waiting_rows() {
    let ids: Vec<_> = (0..205).map(|n| n.to_string()).collect();
    let d = dashboard(&ids.iter().map(String::as_str).collect::<Vec<_>>());
    let mut f = feature("send_now", "unused", "{}");
    view(&d, &Advanced::default(), |v| {
        f.build(v);
        assert!(v.nodes.id("send.now.204").is_some());
    });
    send(&mut f, &d, Message::Press("send.now.204"));
    assert_eq!(get(&f.question.unwrap().1, "interruption_id"), "204");
}

#[test]
fn regression_power_conditions_belong_to_one_arm() {
    let mut f = feature(
        "power_after_tasks",
        "advanced-power-tasks",
        r#"{"running":[{"thread_id":"a"}]}"#,
    );
    let d = Data::default();
    f.draft.failed = true;
    f.draft.interrupted = true;
    f.draft.ticks.insert("a".into());
    f.card_read("advanced-power-tasks", Map::new(), &mut vec![]);
    send(
        &mut f,
        &d,
        ok("advanced-power-tasks", r#"{"done":true,"armed":{}}"#),
    );
    assert!(f.draft.ticks.is_empty() && !f.draft.failed && !f.draft.interrupted);
}
#[test]
fn regression_ceiling_does_not_swallow_cancel() {
    let mut f = crate::tests::loaded();
    f.c.list.insert("global_hourly_default".into(), 10.into());
    f.fields.hourly = Some((3, 0.));
    let d = Data::default();
    assert!(matches!(
        send(&mut f, &d, Message::Press("watch")).as_slice(),
        [Effect::Ask("arm", _)]
    ));
    let timer = calls(send(&mut f, &d, Message::Tick));
    send(
        &mut f,
        &d,
        Message::Answered("arm", ResultOf::Dialog(Outcome::Cancel, None)),
    );
    assert!(timer.is_empty());
    assert!(matches!(
        send(&mut f, &d, Message::Press("watch")).as_slice(),
        [Effect::Ask("arm", _)]
    ));
}
#[test]
fn regression_power_phase_rebuilds_on_snapshot() {
    let mut f = feature(
        "power_after_tasks",
        "advanced-power-tasks",
        r#"{"armed":{}}"#,
    );
    let mut d = data(
        r#"{"ok":true,"pending":[],"history":[],"week":{},"status":{"power_action":{"shown":{"phase":"grace","grace_until":12}}}}"#,
    );
    d.snapshot_revision = 2;
    assert!(
        send(&mut f, &d, Message::Tick)
            .iter()
            .any(|e| matches!(e, Effect::Rebuild))
    );
}
fn draft_editor(s: &State) -> crate::editor::Editor {
    let ed = crate::editor::Editor::open(
        &s.c,
        &s.prompts,
        vec![("aaaaaaaa".into(), "Example".into())],
        None,
        &mut vec![],
    )
    .unwrap();
    ed.draft.borrow_mut().words = "draft".into();
    ed
}
/// Save, as the open dialog hands it to its page.
fn save(ed: &mut crate::editor::Editor, c: &Catalog, d: &Data, out: &mut Vec<Effect>) {
    ed.asked = true;
    let called = Message::Answered("compose", ResultOf::Called);
    let finish = ed.receive(called, c, None, d, out);
    assert!(matches!(finish, crate::editor::Finish::Open));
}
#[test]
fn regression_retry_uses_latest_generation() {
    let mut s = ready();
    let mut ed = draft_editor(&s);
    let d = Data::default();
    let mut out = vec![];
    save(&mut ed, &s.c, &d, &mut out);
    ed.receive(
        ok("advanced-prompt-add", r#"{"refusal":"stale_generation"}"#),
        &s.c,
        None,
        &d,
        &mut out,
    );
    s.c.list.insert("generation".into(), 9.into());
    save(&mut ed, &s.c, &d, &mut out);
    assert_eq!(
        calls(out)
            .iter()
            .map(|a| int(&map(&a.1), "generation"))
            .collect::<Vec<_>>(),
        [3, 9]
    );
}
#[test]
fn regression_unread_listing_keeps_editor() {
    let mut s = ready();
    let mut ed = draft_editor(&s);
    s.c.list.clear();
    let mut out = vec![];
    save(&mut ed, &s.c, &Data::default(), &mut out);
    assert!(out.is_empty(), "the dialog stays, and nothing is asked for");
    assert_eq!(ed.draft.borrow().words, "draft");
}
#[test]
fn regression_schedule_cannot_replace_an_editor_waiting_for_find() {
    let mut bar = crate::schedule::Bar::new(true);
    bar.shared.replace(ready());
    let d = Data::default();
    send(&mut bar, &d, Message::Press("schedule.add"));
    assert!(send(&mut bar, &d, Message::Press("schedule.add")).is_empty());
    let mut f = feature("prompt_queue", "advanced-prompts", r#"{"done":true}"#);
    send(&mut f, &d, Message::Press("queue.add"));
    let draft = f.editor.as_ref().unwrap().draft.clone();
    draft.borrow_mut().next = Some(crate::editor::Step::Find);
    draft.borrow_mut().words = "draft".into();
    send(&mut f, &d, Message::Answered("compose", ResultOf::Called));
    assert!(send(&mut f, &d, Message::Press("queue.add")).is_empty());
    assert_eq!(f.editor.unwrap().draft.borrow().words, "draft");
}
#[test]
fn regression_find_distinguishes_same_names() {
    let mut s = ready();
    s.names.push(("aaaaaaaa".into(), "Example".into()));
    s.remember(("bbbbbbbb2".into(), "Example".into()));
    assert_eq!(s.name("bbbbbbbb2"), "Example (bbbbbbbb)");
}
#[test]
fn regression_pending_reads_badge_changes_once() {
    let mut bar = crate::schedule::Bar::new(true);
    bar.shared.replace(ready());
    let mut d =
        data(r#"{"ok":true,"pending":[],"history":[],"week":{},"status":{"advanced":{"on":1}}}"#);
    d.snapshot_revision = 1;
    assert_eq!(
        calls(send(&mut bar, &d, Message::Tick)),
        [("advanced-list".into(), "{}".into())]
    );
    send(
        &mut bar,
        &d,
        ok(
            "advanced-list",
            r#"{"done":true,"generation":7,"capabilities":[{"id":"prompt_queue","state":"armed"}]}"#,
        ),
    );
    d.snapshot_revision = 2;
    assert!(calls(send(&mut bar, &d, Message::Tick)).is_empty());
    assert_eq!(bar.shared.borrow().c.generation(), Value::from(7));
}
#[test]
fn regression_chat_survives_an_unread_listing() {
    let mut p = chat();
    let mut d = Data::default();
    d.page = "chat".into();
    p.warm.refresh(&mut vec![]);
    send(&mut p, &d, ok("advanced-list", "{}"));
    assert!(!p.ready());
    p.warm.refresh(&mut vec![]);
    send(
        &mut p,
        &d,
        ok(
            "advanced-list",
            r#"{"done":true,"capabilities":[{"id":"codex_chat","state":"armed"}]}"#,
        ),
    );
    assert!(p.ready() && p.view.is_some());
}
#[test]
fn regression_late_chat_off_leaves_pending_alone() {
    let mut p = chat();
    let mut d = Data::default();
    d.page = "pending".into();
    p.warm.refresh(&mut vec![]);
    let off = r#"{"done":true,"capabilities":[{"id":"codex_chat","state":"off"}]}"#;
    assert!(
        !send(&mut p, &d, ok("advanced-list", off))
            .iter()
            .any(|e| matches!(e, Effect::Show(_)))
    );
}

/// History with completed messages and no finished recovery: the button is on, asks with their count and deletes them.
#[test]
fn clear_with_completed_messages_alone_asks_and_clears_them() {
    use car_ui::{
        controls::{Ability, Control, button::Button},
        tree::Widget,
    };
    let plug = Advanced::default();
    plug.lists.shared.replace(ready());
    let mut d = data(r#"{"ok":true,"status":{},"pending":[],"history":[],"week":{}}"#);
    d.page = "history".into();
    plug.snapshot(d.snapshot.as_ref());
    let mut book = car_window::page::Book::default();
    view(&d, &plug, |v| {
        book.mount(car_window::pages::STANDARD[2], v);
        book.update(v);
        let id = v.nodes.id("history.clear").unwrap();
        let button = v.tree.get::<car_ui::chrome::Spoken<Button>>(id).unwrap();
        assert_eq!(button.0.touch().ability(), Ability::Ready);
        book.send(Message::Press("history.clear"), v.data);
        book.update(v);
        book.send(Message::Tick, v.data);
    });
    book.flush(&mut d, 0);
    let (page, key, ask) = book.dialogs.pop_front().expect("it asks");
    assert_eq!(key, "schedule.clear");
    let q = build_dialog(Effect::Ask(key, ask));
    assert_eq!(
        q.tree.get::<car_ui::tree::Label>(q.body).unwrap().name(),
        catalog().fill("confirm.clear", "n", 1)
    );
    d.drain();
    book.deliver(
        page,
        Message::Answered(key, ResultOf::Dialog(Outcome::Accept, None)),
        &d,
    );
    book.flush(&mut d, 0);
    let sent: Vec<_> = d
        .drain()
        .into_iter()
        .map(|(_, c)| (c.command, c.argument))
        .collect();
    assert_eq!(
        sent,
        [(
            "advanced-prompts-clear-done".to_owned(),
            r#"{"prompts":[5],"generation":4}"#.to_owned()
        )]
    );
}
