use super::*;

#[test]
fn two_full_looks_reach_two_batches() {
    scratch("batches", &["prompt_queue"], |runtime| {
        drive(runtime, "First");
        for n in 0..2 * RECORDS_LIMIT {
            let thread = format!("{}{:02x}", &THREAD[..THREAD.len() - 2], n);
            runtime
                .state
                .add_prompt(
                    &text(&thread),
                    &text("due"),
                    &text("after_turn"),
                    &Default::default(),
                )
                .unwrap();
        }
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..2 {
            for row in runtime.records(&On).unwrap().iter().take(RECORDS_LIMIT) {
                seen.insert(format!("{:?}", field(row, "thread_id")));
            }
        }
        assert_eq!(seen.len(), 2 * RECORDS_LIMIT);
        inuse::forget(&runtime.paths.home);
    });
}

#[test]
fn nine_answers_after_a_reset_take_two_looks() {
    scratch(
        "nine-answers",
        &["usage_meter", "usage_wrap_up"],
        |runtime| {
            drive(runtime, "First");
            let cap = text("usage_wrap_up");
            let db = rusqlite::Connection::open(&runtime.state.path).unwrap();
            db.execute(
                "INSERT OR REPLACE INTO options VALUES ('usage_wrap_up','wrap_after_reset',1)",
                [],
            )
            .unwrap();
            for n in 0..=RECORDS_LIMIT {
                let thread = format!("{}{:02x}", &THREAD[..THREAD.len() - 2], n);
                assert!(
                    runtime
                        .state
                        .add_continuation(
                            &text(&format!("{:064x}", n + 1)),
                            &cap,
                            &text("after_reset"),
                            &text(&thread),
                            &text("continue"),
                            &5.into(),
                            &1.into(),
                            &Value::Null
                        )
                        .unwrap()
                );
            }
            let mut seen = std::collections::BTreeSet::new();
            for _ in 0..2 {
                for row in runtime.records(&On).unwrap().iter().take(RECORDS_LIMIT) {
                    seen.insert(format!("{:?}", field(row, "thread_id")));
                }
            }
            assert_eq!(seen.len(), RECORDS_LIMIT + 1);
            inuse::forget(&runtime.paths.home);
        },
    );
}
