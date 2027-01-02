use car_adv_control::control::meter::{METER, PAUSE, WRAP_UP, acting, percent, reached};
use car_machine::json::{Map, Value, from_str};

#[test]
fn missing_switches_and_only_integer_thresholds_keep_their_meaning() {
    let row = from_str(r#"{"used_percent":90,"reset_at":1000}"#)
        .unwrap()
        .into_object()
        .unwrap();
    for (source, on, threshold) in [
        ("{}", true, None),
        (r#"{"other":2}"#, true, None),
        (
            r#"{"window_five_hour":null,"warn_five_hour":null}"#,
            false,
            None,
        ),
        (
            r#"{"window_five_hour":true,"warn_five_hour":true}"#,
            true,
            None,
        ),
        (
            r#"{"window_five_hour":1.0,"warn_five_hour":90.0}"#,
            true,
            None,
        ),
        (
            r#"{"window_five_hour":"1","warn_five_hour":"90"}"#,
            false,
            None,
        ),
        (
            r#"{"window_five_hour":0,"warn_five_hour":0}"#,
            false,
            Some(0),
        ),
        (
            r#"{"window_five_hour":-1,"warn_five_hour":-1}"#,
            false,
            Some(-1),
        ),
        (
            r#"{"window_five_hour":1,"warn_five_hour":90}"#,
            true,
            Some(90),
        ),
    ] {
        let options = from_str(source).unwrap().into_object().unwrap();
        let limit = percent(&options, METER, &Value::Float(300.0));
        let hits = [999., 1059., 1060.].map(|at| reached(&row, limit.as_ref(), at).unwrap());
        assert_eq!(
            (acting(&options), limit, hits),
            (
                if on { vec![300, 10080] } else { vec![10080] },
                threshold.map(Value::from),
                [threshold.is_some(), threshold.is_some(), false]
            ),
            "{source}"
        );
    }
    let mut choices = Map::new();
    choices.insert("window_weekly".into(), Value::Float(f64::NAN));
    choices.insert("warn_weekly".into(), Value::Float(f64::INFINITY));
    choices.insert("wrap_weekly".into(), Value::from(80));
    choices.insert("pause_weekly".into(), Value::from(95));
    assert_eq!(acting(&choices), vec![300]);
    assert_eq!(
        [METER, WRAP_UP, PAUSE, "other"].map(|stage| percent(&choices, stage, &Value::from(10080))),
        [None, Some(Value::from(80)), Some(Value::from(95)), None]
    );
}
