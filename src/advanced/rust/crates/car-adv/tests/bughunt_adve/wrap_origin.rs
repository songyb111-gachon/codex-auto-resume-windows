use super::*;

#[test]
fn the_first_home_to_see_a_delivered_wrap_owns_the_answer() {
    for before in [true, false] {
        wrap_case(
            if before { "early-home" } else { "late-home" },
            |made, shared, wrap| {
                let state = &made.held.state;
                state.set_mark(CAP, "wrap_after_reset", Some(1)).unwrap();
                let key = Value::from("a".repeat(64));
                assert!(
                    state
                        .add_continuation(
                            &key,
                            &CAP.into(),
                            &"wrap_up".into(),
                            &THREAD.into(),
                            &"Wrap up.".into(),
                            &42.into(),
                            &300.into(),
                            &START.into()
                        )
                        .unwrap()
                );
                state
                    .continuation_moved(&key, &"delivered".into(), &START.into(), &Value::Null)
                    .unwrap()
                    .unwrap();
                shared.merge(&turns("completed"));
                wrap.home = Some("First".into());
                if before {
                    assert!(handed(made, shared, wrap, START + 1.0).is_empty());
                    wrap.home = Some("Second".into());
                    merged(
                        shared,
                        "turns",
                        &format!(
                            r#"{{"latest":{{"{THREAD}":{{"status":"completed","ordinal":42,"turn_id":"44444444-4444-4444-8444-444444444444"}}}}}}"#
                        ),
                    );
                    assert!(handed(made, shared, wrap, START + 4000.0).is_empty());
                    shared.merge(&turns("completed"));
                    wrap.home = Some("First".into());
                }
                assert_eq!(handed(made, shared, wrap, START + 5000.0).len(), 1);
                wrap.home = Some("Second".into());
                assert!(handed(made, shared, wrap, START + 6000.0).is_empty());
            },
        );
    }
}
