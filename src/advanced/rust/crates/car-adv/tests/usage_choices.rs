use car_adv::engine::{anchor, usage};
use car_adv_machine::vocabulary::OptionKey;
use car_machine::json::{Map, Value, from_str};

#[test]
fn choices_and_readings_preserve_the_complete_decision() {
    let now = 1_764_000_000.;
    for (choice, enabled, minutes) in [
        (None, true, vec![]),
        (Some(Value::Null), false, vec![]),
        (Some(Value::Bool(true)), true, vec![]),
        (Some(Value::from(0)), false, vec![]),
        (Some(Value::from(-1)), false, vec![]),
        (Some(Value::Float(f64::NAN)), false, vec![]),
        (Some(Value::from("1")), false, vec![]),
        (Some(Value::from(62)), false, vec![60]),
        (Some(Value::Float(1.)), true, vec![]),
    ] {
        let mut map = Map::new();
        map.insert("unrelated".into(), Value::from(2));
        if let Some(v) = choice {
            for key in [
                OptionKey::AnchorAt1,
                OptionKey::AnchorAt2,
                OptionKey::AnchorAfterReset,
            ] {
                map.insert(key.as_str().into(), v.clone());
            }
        }
        let options = Value::Object(map);
        for (windows, decision, running) in [
            ("", "unreadable", None),
            ("null", "unreadable", None),
            (
                r#"[{"bucket":"codex","window_minutes":10080,"used_percent":80}]"#,
                "unreadable",
                None,
            ),
            (
                r#"[{"bucket":"codex","window":"primary","window_minutes":300,"used_percent":100,"reset_at":1764001000}]"#,
                "running",
                Some(1764001000),
            ),
            (
                r#"[{"bucket":"legacy","window_minutes":300,"used_percent":50,"reset_at":1763999999}]"#,
                "running",
                None,
            ),
            (
                r#"[{"bucket":"codex","window":"primary","window_minutes":300,"used_percent":1,"reset_at":1764001000},{"bucket":"codex","window":"secondary","window_minutes":10080,"used_percent":100,"reset_at":1764002000}]"#,
                "weekly",
                Some(1764001000),
            ),
        ] {
            let reading = |at: i64| {
                if windows.is_empty() {
                    return Value::Null;
                }
                from_str(&format!(r#"{{"at":{at},"credits":2,"windows":{windows}}}"#)).unwrap()
            };
            let first = reading(1764000000);
            let second = reading(1764000020);
            assert_eq!(
                (
                    anchor::picked(&options),
                    anchor::reset_due(&options, now, &Value::from(1763999940), &Value::Null),
                    anchor::judge(&first, &second),
                    anchor::running_reset(&first, now)
                ),
                (
                    minutes.clone(),
                    Ok(enabled.then_some(1763999940)),
                    Ok(decision),
                    Ok(running)
                )
            );
        }
    }
}

#[test]
fn order_and_warning_are_one_answer() {
    for (input, answer) in [
        ("{}", Ok((None, None))),
        (
            r#"{"usage_pause":{"pause_five_hour":94}}"#,
            Ok((None, Some("stop_before_words"))),
        ),
        (
            r#"{"usage_pause":{"pause_five_hour":94},"usage_meter":{"warn_weekly":91}}"#,
            Ok((Some("order"), None)),
        ),
        (
            r#"{"usage_meter":{"warn_five_hour":90},"usage_wrap_up":{"wrap_five_hour":90}}"#,
            Ok((None, None)),
        ),
        (
            r#"{"usage_wrap_up":{"wrap_weekly":95}}"#,
            Ok((Some("order"), None)),
        ),
        (
            r#"{"usage_meter":{"warn_five_hour":null}}"#,
            Err(car_adv_machine::raised::Raised::new("TypeError")),
        ),
    ] {
        let values = from_str(input).unwrap().into_object().unwrap();
        assert_eq!(usage::order_problem(&values, &[300, 10080]), answer);
    }
}

#[test]
fn reset_checks_leave_unused_slots_alone() {
    let mut options = Map::new();
    options.insert(OptionKey::AnchorAt1.as_str().into(), Value::from(i64::MIN));
    assert_eq!(
        anchor::reset_due(
            &Value::Object(options),
            200.,
            &Value::from(140),
            &Value::Null
        ),
        Ok(Some(140))
    );
}
