use super::*;

#[test]
fn cancel_ends_the_series_on_either_side_of_delivery() {
    for before in [false, true] {
        scratch(
            &format!("cancel-series-{before}"),
            &["prompt_queue"],
            |runtime| {
                let id = saved(runtime, "series", "day");
                AT.set(Some(DUE));
                let record = core_takes(runtime, &On)
                    .unwrap()
                    .remove(0)
                    .into_object()
                    .unwrap();
                core_asks(runtime, &record, &["claim", "launch"]);
                let none = Value::Null;
                let moved = |word: &str| {
                    runtime
                        .state
                        .prompt_moved(
                            &record["record_id"],
                            &text(word),
                            &none,
                            &none,
                            &none,
                            &none,
                        )
                        .unwrap()
                        .unwrap()
                };
                moved("sent");
                if before {
                    moved("delivered");
                }
                runtime.conversation_off(&text(THREAD)).unwrap();
                if !before {
                    moved("delivered");
                }
                AT.set(Some(DUE + DAY));
                assert!(
                    core_takes(runtime, &On).unwrap().is_empty(),
                    "{before}: {:?}",
                    row(runtime, &id)
                );
                inuse::forget(&runtime.paths.home);
            },
        );
    }
}

fn successor(clear: bool, running: bool) {
    TURN.set(Some(running));
    scratch(
        &format!("successor-{clear}-{running}"),
        &["prompt_queue"],
        |runtime| {
            let first = saved(runtime, "first", "");
            let next = saved(runtime, "second", "");
            let now = DUE + DAY + HOUR;
            AT.set(Some(now));
            let state = &runtime.state;
            state.writing(|db|{
            db.execute("UPDATE prompts SET state='done',reason='delivered',words=NULL,finished_at=? WHERE prompt_id=1",[now])?;
            if running {db.execute("UPDATE prompts SET while_running='wait' WHERE prompt_id=2",[])?;}
            Ok(())
        }).unwrap();
            if clear {
                state
                    .clear_done(&Value::Array(vec![first]), &generation(runtime))
                    .unwrap();
            }
            if running {
                for step in [1., 2.] {
                    AT.set(Some(now + step * HOUR));
                    assert!(core_takes(runtime, &On).unwrap().is_empty());
                    assert_eq!(row(runtime, &next)["state"], text("waiting"));
                }
                TURN.set(Some(false));
            }
            AT.set(Some(now + DAY - 1.));
            assert_eq!(words(&core_takes(runtime, &On).unwrap()), [text("second")]);
            inuse::forget(&runtime.paths.home);
        },
    );
    TURN.set(None);
}

#[test]
fn clearing_history_keeps_the_successors_day() {
    successor(false, false);
    successor(true, false);
}

#[test]
fn waiting_for_a_running_turn_keeps_the_successors_day() {
    successor(false, true);
}
