use super::*;

#[test]
fn schedule_card_also_reads_recent_once_and_caps_the_picker() {
    let mut f = feature("prompt_queue", "advanced-prompts", "{}");
    let shared = crate::lists::Shared::default();
    f.shared = Some(shared.clone());
    let d = Data::default();
    for visit in [true, false] {
        if visit {
            send(&mut f, &d, Message::Shown);
        } else {
            f.refresh(&mut vec![]);
        }
        let list = f.c.list.clone();
        send(
            &mut f,
            &d,
            Message::Reply(
                "advanced-list",
                Ok(Reply::Ok(fields([("result", list.into())]))),
            ),
        );
        send(
            &mut f,
            &d,
            ok(
                "advanced-statement",
                r#"{"done":true,"capability":"prompt_queue"}"#,
            ),
        );
        send(&mut f, &d, ok("advanced-watch-log", "{}"));
        let reads = calls(send(&mut f, &d, ok("advanced-prompts", r#"{"done":true}"#)));
        if visit {
            assert_eq!(reads, [("advanced-conversations".into(), "{}".into())]);
            send(
                &mut f,
                &d,
                ok(
                    "advanced-conversations",
                    r#"{"done":true,"conversations":[{"thread_id":"a","name":"A"}]}"#,
                ),
            );
            assert_eq!(
                shared.borrow().schedule_choices(),
                [("a".into(), "A".into())]
            );
        } else {
            assert!(reads.is_empty());
        }
    }
    let mut s = shared.borrow_mut();
    s.recent = (0..200).map(|i| (i.to_string(), i.to_string())).collect();
    s.names.push(("older".into(), "Older".into()));
    assert_eq!(s.schedule_choices(), s.recent);
}

#[test]
fn schedule_reads_recent_conversations_once_per_visit() {
    let mut bar = crate::schedule::Bar::new(true);
    bar.shared.replace(ready());
    let mut d = Data::default();
    let read = || [("advanced-conversations".to_string(), "{}".to_string())];
    assert_eq!(calls(send(&mut bar, &d, Message::Shown)), read());
    let reply = r#"{"done":true,"conversations":[{"thread_id":"new","name":"New"},{"thread_id":"old","name":"Old"}]}"#;
    send(&mut bar, &d, ok("advanced-conversations", reply));
    d.snapshot_revision += 1;
    assert!(calls(send(&mut bar, &d, Message::Tick)).is_empty());
    send(&mut bar, &d, Message::Press("schedule.add"));
    let draft = bar.shared.borrow().composing.borrow().upgrade().unwrap();
    assert_eq!(
        draft.borrow().names,
        [("new".into(), "New".into()), ("old".into(), "Old".into())]
    );
    assert!(
        bar.shared.borrow().names.is_empty(),
        "other pickers stay unchanged"
    );
    assert_eq!(calls(send(&mut bar, &d, Message::Shown)), read());
    send(
        &mut bar,
        &d,
        ok(
            "advanced-conversations",
            r#"{"done":true,"conversations":[]}"#,
        ),
    );
    assert!(bar.shared.borrow().recent.is_empty());
}

#[test]
fn conversations_of_one_name_and_one_minute_are_told_apart() {
    let ids = [
        "019abcde-0001-7000-8000-000000000001",
        "019abcde-0002-7000-8000-000000000002",
        "019abcff-0002-7000-8000-000000000003",
    ];
    let mut s = crate::lists::State {
        recent: ids.map(|id| (id.into(), "Review".into())).to_vec(),
        ..Default::default()
    };
    let labels = |names: Vec<(String, String)>| -> Vec<String> {
        names.into_iter().map(|(_, label)| label).collect()
    };
    assert_eq!(
        labels(s.schedule_choices()),
        [
            "Review (019abcde-0001)",
            "Review (019abcde-0002)",
            "Review (019abcff)"
        ]
    );
    s.recent.remove(0);
    assert_eq!(
        labels(s.schedule_choices()),
        ["Review (019abcde)", "Review (019abcff)"],
        "eight characters where they are enough, as before"
    );
    let mut names = vec![(ids[0].to_owned(), "Review".to_owned())];
    for id in &ids[1..] {
        crate::lists::add_conversation(&mut names, ((*id).into(), "Review".into()));
    }
    assert_eq!(
        labels(names),
        ["Review", "Review (019abcde-0002)", "Review (019abcff)"]
    );
    let found: Map = fields([
        ("done", true.into()),
        (
            "conversations",
            car_machine::json::Value::Array(
                ids[..2]
                    .iter()
                    .map(|id| {
                        fields([("thread_id", (*id).into()), ("name", "Review".into())]).into()
                    })
                    .collect(),
            ),
        ),
    ]);
    let sheet = crate::find::Sheet::find(&Default::default(), &found);
    assert_eq!(sheet.rows[0].cells[0], "Review (019abcde-0001)");
    assert_eq!(sheet.rows[1].cells[0], "Review (019abcde-0002)");
}

#[test]
fn dashboard_regression_history_loads_names_on_its_own() {
    let mut bar = crate::schedule::Bar::new(false);
    bar.shared.replace(ready());
    let d = Data::default();
    assert_eq!(
        calls(send(&mut bar, &d, Message::Shown)),
        [("advanced-conversations".into(), "{}".into())]
    );
}

#[test]
fn dashboard_regression_history_uses_picker_labels() {
    let mut state = ready();
    state.recent = ["12345678a", "12345678b"]
        .map(|id| (id.into(), "Review".into()))
        .to_vec();
    state.prompts = map(
        r#"{"prompts":[{"completed":true,"prompt_id":5,"thread_id":"12345678b","reason":"delivered","finished_at":7}]}"#,
    );
    state.rebuild(&Data::default());
    let Value::Array(cells) = &state.history[0]["row_cells"] else {
        panic!()
    };
    assert!(
        cells.contains(&Value::from(state.schedule_choices()[1].1.clone())),
        "{cells:?}"
    );
}

#[test]
fn dashboard_regression_history_recovers_without_a_revision() {
    for refused in [false, true] {
        let mut bar = crate::schedule::Bar::new(false);
        bar.shared.replace(ready());
        bar.shared.borrow_mut().prompts.clear();
        let mut d = Data::default();
        assert_eq!(
            calls(send(&mut bar, &d, Message::Tick))[0].0,
            "advanced-prompts"
        );
        if refused {
            send(&mut bar, &d, ok("advanced-prompts", r#"{"done":false}"#));
        }
        for _ in 0..100 {
            assert!(calls(send(&mut bar, &d, Message::Tick)).is_empty());
        }
        d.now += 15.;
        assert_eq!(
            calls(send(&mut bar, &d, Message::Tick)),
            [("advanced-prompts".into(), "{}".into())],
            "refused={refused}"
        );
        send(
            &mut bar,
            &d,
            ok(
                "advanced-prompts",
                r#"{"done":true,"prompts":[{"completed":true,"prompt_id":5,"reason":"delivered","finished_at":7}]}"#,
            ),
        );
        assert_eq!(bar.shared.borrow().history.len(), 1);
    }
}

#[test]
fn dashboard_regression_missing_shared_prompts_and_late_reads() {
    let mut bar = crate::schedule::Bar::new(false);
    bar.shared.replace(ready());
    let d = Data::default();
    assert!(calls(send(&mut bar, &d, Message::Tick)).is_empty());
    bar.shared.borrow_mut().prompts.clear();
    assert_eq!(
        calls(send(&mut bar, &d, Message::Tick))[0].0,
        "advanced-prompts"
    );
    assert!(send(&mut bar, &d, ok("advanced-list", "{}")).is_empty());
    assert!(calls(send(&mut bar, &d, Message::Tick)).is_empty());
}

#[test]
fn due_message_explains_both_rows_and_accepts_an_older_answer() {
    let mut state = ready();
    let d = Data::default();
    state.resets.clear();
    let words = car_window::display::Words {
        locale: "en",
        data: &d,
    };
    let time = words.clock_time(1900000000.);
    for newer in [false, true] {
        let mut row = map(r#"{"prompt_id":1,"state":"ready","trigger":"after_turn"}"#);
        if newer {
            row.insert("retry_at".into(), Value::Float(1900000000.));
        }
        state.prompts = fields([("prompts", Value::Array(vec![row.into()]))]);
        state.rebuild(&d);
        let said = get(&state.pending[0], "row_said");
        if !newer {
            assert!(said.contains("After this turn"));
            continue;
        }
        assert!(said.contains("check") && said.contains(&time), "{said}");
        assert_eq!(state.history.len(), 1);
        assert_eq!(get(&state.history[0], "row_said"), said);
        for row in [&state.pending[0], &state.history[0]] {
            let cells = car_window::display::items(row, "row_cells");
            assert_eq!(cells[1], Value::from("retry scheduled"));
        }
        assert!(state.completed().next().is_none());
    }
}
