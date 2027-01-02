use super::*;

#[test]
fn a_withheld_message_is_carried_once_after_the_hold_ends() {
    let log = usage_case("carry-choice", |made, shared| {
        let state = &made.held.state;
        let os = car_config::Os::here(false, Arc::new(Links));
        let root = std::path::Path::new(&made.paths.home);
        car_adv_codex::codex::inuse::tell(
            &made.paths.home,
            &root.join("no-codex.exe").to_string_lossy(),
            &made.paths.home,
            &os,
        )
        .unwrap();
        let mut script = turns("interrupted");
        script.insert("home".into(), Value::from(made.paths.home.as_str()));
        shared.merge(&script);
        common::lock(&made.held.armed).push("reset_message".into());
        state
            .set_mark("usage_wrap_up", "wrap_after_reset", Some(1))
            .unwrap();
        assert!(
            state
                .add_continuation(
                    &"a".repeat(64).into(),
                    &"usage_pause".into(),
                    &"after_reset".into(),
                    &THREAD.into(),
                    &"Continue.".into(),
                    &42.into(),
                    &300.into(),
                    &Value::Null
                )
                .unwrap()
        );
        let rule = state
            .add_reset_rule(
                &"reset_message".into(),
                &"codex".into(),
                &300.into(),
                &1.into(),
                &false.into(),
                &false.into(),
                &THREAD.into(),
                &"Check the tests.".into(),
                &"b".repeat(64).into(),
                &Value::Null,
            )
            .unwrap();
        assert!(
            state
                .change_rule(
                    &rule.into(),
                    &Value::Null,
                    &vec![
                        ("state".into(), "ready".into()),
                        ("due_at".into(), 1800003600.0.into())
                    ]
                )
                .unwrap()
        );
        shared.merge(&turns("interrupted"));
        merged(shared, "ipc", r#"{"start":["started","started"]}"#);
        let look = || {
            stop(made, shared).with(|inner| {
                inner
                    .after_reset(&ScriptView(shared), &mut shared.guards())
                    .unwrap();
            })
        };
        *common::lock(&made.clock) = 1800003700.0;
        state
            .set_mark("account_switch", "holds_pending", Some(1))
            .unwrap();
        look();
        let before = list(&shared.take_log());
        assert_eq!(calls(&before, "ipc.start"), 0, "{before:?}");
        state
            .set_mark("account_switch", "holds_pending", None)
            .unwrap();
        look();
        look();
        car_adv_codex::codex::inuse::forget(&made.paths.home);
    });
    let starts: Vec<_> = log
        .iter()
        .map(list)
        .filter(|entry| entry[0] == "ipc.start".into())
        .collect();
    assert_eq!(starts.len(), 1, "{log:?}");
    assert_eq!(starts[0].last(), Some(&Value::Bool(true)));
    assert!(car_machine::pytext::py_str(&starts[0][2]).starts_with("Check the tests."));
}
