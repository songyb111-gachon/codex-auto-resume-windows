use super::*;

#[test]
fn schedule_uses_only_default_home_names() {
    let d = data(
        r#"{"ok":true,"status":{},"pending":[
        {"interruption_id":"1","thread_id":"a","home":"Extra","name":"Blue"},
        {"interruption_id":"2","thread_id":"b","home":"Extra","name":"Other"}],
        "history":[{"interruption_id":"3","thread_id":"a","home":null,"name":"Local"}],"week":{}}"#,
    );
    let mut s = ready();
    s.snapshot(d.snapshot.as_ref());
    assert_eq!(s.schedule_choices(), [("a".into(), "Local".into())]);
    let saved =
        map(r#"{"state":"waiting","prompt_id":7,"thread_id":"b","words":"saved","sent_count":0}"#);
    let draft =
        crate::editor::Draft::new(&s.c, &s.prompts, s.schedule_choices(), Some(&saved)).unwrap();
    assert_eq!(draft.thread, "b");
    assert_eq!(draft.names.last().unwrap(), &("b".into(), "b".into()));
    let (_, args) = draft.command(1800000000., Value::from(7)).unwrap();
    assert_eq!(args["prompt"], Value::from(7));
    assert_eq!(args["revision"], Value::Object(saved));
    assert!(!args.contains_key("thread_id"));

    s.recent.push(("c".into(), "Recent".into()));
    assert_eq!(
        s.schedule_choices(),
        [("c".into(), "Recent".into()), ("a".into(), "Local".into())]
    );
}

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
        // A refused reading soon, one without an answer once the bridge must have given it.
        d.now += if refused { 15. } else { 181. };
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
fn literal_labels_cannot_mask_a_destination() {
    let found = map(r#"{"done":true,"conversations":[
        {"thread_id":"abc","name":"Review"},
        {"thread_id":"xyz","name":"Review"},
        {"thread_id":"lit","name":"Review (abc)"}]}"#);
    let mut s = crate::lists::State::default();
    s.adopt("advanced-conversations", &found, &Data::default());
    let sheet = crate::find::Sheet::find(&Default::default(), &found);
    let mut added = s.recent[1..].to_vec();
    crate::lists::add_conversation(&mut added, s.recent[0].clone());
    for list in [s.schedule_choices(), added] {
        assert_eq!(
            list.iter()
                .map(|p| &p.1)
                .collect::<std::collections::HashSet<_>>()
                .len(),
            3
        );
    }
    assert_ne!(sheet.rows[0].cells, sheet.rows[2].cells);
}

#[test]
fn scheduled_draft_holds_install_only_while_changed() {
    let mut bar = crate::schedule::Bar::new(true);
    bar.shared.replace(ready());
    send(&mut bar, &Data::default(), Message::Press("schedule.add"));
    let draft = bar.shared.borrow().composing.borrow().upgrade().unwrap();
    assert!(!bar.dirty());
    draft.borrow_mut().words = "edited".into();
    assert!(bar.dirty());
    assert_eq!(bar.draft_tab().unwrap().1, "Pending");
    draft.borrow_mut().words.clear();
    assert!(!bar.dirty());
    draft.borrow_mut().queue = true;
    assert!(bar.dirty());
}

#[test]
fn scheduled_draft_on_feature_page_holds_install() {
    let mut f = feature("prompt_queue", "advanced-prompts", r#"{"done":true}"#);
    send(&mut f, &Data::default(), Message::Press("queue.add"));
    let draft = f.editor.as_ref().unwrap().draft.clone();
    assert!(!f.dirty());
    draft.borrow_mut().words = "edited".into();
    assert!(f.dirty());
    assert_eq!(f.draft_tab().unwrap().1, f.c.w("nav"));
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

/// The next try is told while it is ahead and nothing else holds the message. After that it waits as any other does.
#[test]
fn a_next_try_that_is_past_or_held_by_a_turn_is_not_promised() {
    let mut d = Data::default();
    d.now = 1000.;
    let look = |at: f64, reason: &str, d: &Data| {
        let mut state = ready();
        state.resets.clear();
        let mut row = map(r#"{"prompt_id":1,"state":"ready","trigger":"at_time","due_at":900}"#);
        if at > 0. {
            row.insert("retry_at".into(), Value::Float(at));
        }
        if !reason.is_empty() {
            row.insert("reason".into(), reason.into());
        }
        state.prompts = fields([("prompts", Value::Array(vec![row.into()]))]);
        state.rebuild(d);
        let row = &state.pending[0];
        (
            get(row, "row_said").to_owned(),
            row["row_cells"].clone(),
            state.history.len(),
        )
    };
    let plain = look(0., "", &d);
    assert_eq!(plain.2, 0);
    for reason in ["", "expired"] {
        let ahead = look(1001., reason, &d);
        assert!(ahead.0.contains("check") && ahead.2 == 1, "{ahead:?}");
        assert_ne!(ahead.1, plain.1);
        for at in [999., 1000.] {
            assert_eq!(look(at, reason, &d), plain, "{reason} {at}");
        }
    }
    for reason in ["turn_running", "other_home"] {
        assert_eq!(look(1001., reason, &d), plain, "{reason}");
    }
}

#[test]
fn history_replacement_through_book_ignores_both_orders_of_late_answers() {
    use car_window::{data::Read, page::Book, pages::PageSpec};
    thread_local! {static LIST: crate::lists::Shared = Default::default();}
    const PAGE: &str = "edition.history";
    for old_first in [true, false] {
        let mut book = Book::default();
        let mut d = Data::default();
        book.page(PageSpec {
            name: PAGE,
            tab: "",
            create: || {
                let mut bar = crate::schedule::Bar::new(false);
                bar.shared = LIST.with(Clone::clone);
                bar.shared.replace(ready());
                bar.shared.borrow_mut().prompts.clear();
                Box::new(bar)
            },
        });
        let mut tick = |now| {
            d.now = now;
            book.deliver(PAGE, Message::Tick, &d);
            book.flush(&mut d, 0);
            d.drain()
                .into_iter()
                .filter_map(|(read, c)| match read {
                    Read::Page(id) if c.command == "advanced-prompts" => Some(id),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let first = tick(100.)[0];
        assert!(tick(279.).is_empty());
        let replacement = tick(281.);
        assert_eq!(replacement.len(), 1);
        let second = replacement[0];
        assert_ne!(first, second);
        for id in if old_first {
            [first, second]
        } else {
            [second, first]
        } {
            let word = if id == first { "old" } else { "new" };
            book.reply(
                id,
                Ok(Reply::Ok(fields([(
                    "result",
                    fields([("done", true.into()), ("marker", word.into())]).into(),
                )]))),
                &mut d,
            );
            LIST.with(|s| {
                assert_eq!(
                    get(&s.borrow().prompts, "marker"),
                    if old_first && id == first { "" } else { "new" }
                )
            });
        }
    }
}

#[test]
fn history_replacement_survives_an_older_pending_reply() {
    let mut pending = crate::schedule::Bar::new(true);
    let mut history = crate::schedule::Bar::new(false);
    history.shared = pending.shared.clone();
    pending.shared.replace(ready());
    pending.shared.borrow_mut().prompts.clear();
    let d = Data::default();
    for bar in [&mut pending, &mut history] {
        assert_eq!(calls(send(bar, &d, Message::Tick))[0].0, "advanced-prompts");
    }
    send(
        &mut history,
        &d,
        ok("advanced-prompts", r#"{"done":true,"marker":"new"}"#),
    );
    send(
        &mut pending,
        &d,
        ok("advanced-prompts", r#"{"done":true,"marker":"old"}"#),
    );
    assert_eq!(get(&history.shared.borrow().prompts, "marker"), "new");
}

/// The reset rules a failed reading would have brought stay as they were, and the bar that is shown asks for them again.
#[test]
fn a_failed_reading_of_the_rules_keeps_them_and_either_bar_asks_again() {
    let mut history = crate::schedule::Bar::new(false);
    let mut pending = crate::schedule::Bar::new(true);
    pending.shared = history.shared.clone();
    history.shared.replace(ready());
    let mut d = data(
        r#"{"ok":true,"status":{"advanced":{"messages":1}},"pending":[],"history":[],"week":{}}"#,
    );
    let list =
        r#"{"done":true,"generation":3,"capabilities":[{"id":"prompt_queue","state":"armed"}]}"#;
    // Every reading is answered at once, the rules' only while they can be read.
    let look = |bar: &mut crate::schedule::Bar, d: &Data, rules: bool| {
        let mut asked = calls(send(bar, d, Message::Tick));
        let mut all = vec![];
        while let Some((cmd, _)) = asked.pop() {
            let answer = match cmd.as_str() {
                "advanced-list" => ok("advanced-list", list),
                "advanced-resets" if rules => ok(
                    "advanced-resets",
                    r#"{"done":true,"rules":[{"rule_id":7,"state":"counting"}]}"#,
                ),
                "advanced-resets" => {
                    Message::Reply("advanced-resets", Err(car_window::bridge::Error::Lost))
                }
                "advanced-prompts" => ok("advanced-prompts", r#"{"done":true,"prompts":[]}"#),
                other => panic!("{other}"),
            };
            all.push(cmd);
            asked.extend(calls(send(bar, d, answer)));
        }
        all
    };
    let rules = |bar: &crate::schedule::Bar| {
        let s = bar.shared.borrow();
        let keys = s.pending.iter().map(|m| get(m, "row_key").to_owned());
        keys.filter(|k| k.starts_with("rule")).collect::<Vec<_>>()
    };
    let resets = |all: &[String]| all.iter().filter(|c| *c == "advanced-resets").count();
    assert_eq!(resets(&look(&mut history, &d, false)), 1);
    assert_eq!(rules(&history), ["rule 1"]);
    for now in [1., 9.] {
        d.now = now;
        assert_eq!(resets(&look(&mut pending, &d, true)), 0, "{now}");
    }
    d.now = 11.;
    assert_eq!(resets(&look(&mut pending, &d, true)), 1);
    assert_eq!(rules(&pending), ["rule 7"]);
    d.now = 40.;
    for bar in [&mut history, &mut pending] {
        assert_eq!(resets(&look(bar, &d, true)), 0, "nothing is owed any more");
    }
}

/// A bridge that takes 12 s for each answer, one after another, as on a slow PC.
#[test]
fn an_answer_slower_than_ten_seconds_is_shown_and_asked_for_once() {
    use car_window::{data::Read, page::Book, pages::PageSpec};
    thread_local! {static LIST: crate::lists::Shared = Default::default();}
    const PAGE: &str = "edition.history";
    let mut book = Book::default();
    let mut d = Data::default();
    book.page(PageSpec {
        name: PAGE,
        tab: "",
        create: || {
            let mut bar = crate::schedule::Bar::new(false);
            bar.shared = LIST.with(Clone::clone);
            bar.shared.replace(ready());
            bar.shared.borrow_mut().prompts.clear();
            Box::new(bar)
        },
    });
    let mut line = std::collections::VecDeque::new();
    let (mut asked, mut began) = (0, 0);
    for now in 0..60 {
        d.now = f64::from(now);
        if now - began >= 12
            && let Some(id) = line.pop_front()
        {
            began = now;
            let result = fields([("done", true.into()), ("marker", (id as i64).into())]);
            let answer = fields([("result", result.into())]);
            book.reply(id, Ok(Reply::Ok(answer)), &mut d);
        }
        book.deliver(PAGE, Message::Tick, &d);
        book.flush(&mut d, 0);
        for (read, c) in d.drain() {
            if let Read::Page(id) = read
                && c.command == "advanced-prompts"
            {
                if line.is_empty() {
                    began = now;
                }
                line.push_back(id);
                asked += 1;
            }
        }
        let shown = LIST.with(|s| s.borrow().prompts.contains_key("marker"));
        assert_eq!(shown, now >= 12, "{now}");
        assert!(line.len() <= 1, "{now}");
    }
    assert_eq!(asked, 1);
}
