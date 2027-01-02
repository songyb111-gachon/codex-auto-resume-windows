use car_machine::domain::usage::{Bucket, UsageAnswer, UsageDecision, UsagePercent, WindowSlot};
use car_machine::json::{self, Int, Options, Value, from_str};

const WINDOW: &str = r#"{"window":"primary","used_percent":-0.0,"bucket":"legacy","reset_at":1,"window_minutes":300}"#;
const OPEN: &str = r#"{"reason":"exposed_windows_available_specific_model_bucket_not_guaranteed","available":true,"reset_at":null,"limit_type":"exposed_windows","windows":[WINDOW]}"#;

#[test]
fn a_borrowed_answer_keeps_field_order_and_exact_numbers() {
    for (percent, minutes) in [
        ("-0.0", "300"),
        ("5e-324", "18446744073709551616"),
        ("0", "null"),
        ("99.99", "100801"),
    ] {
        let window = WINDOW.replace("-0.0", percent).replace("300", minutes);
        let raw = from_str(&OPEN.replace("WINDOW", &window)).unwrap();
        let answer = UsageAnswer::try_from(&raw).unwrap();
        assert!(std::ptr::eq(answer.as_value(), &raw));
        let UsageDecision::Available(proof) = answer.decision() else {
            panic!("expected availability")
        };
        let item = proof.windows().next().unwrap();
        assert_eq!(item.bucket(), Bucket::Legacy);
        assert_eq!(item.slot(), WindowSlot::Primary);
        assert_eq!(item.reset_at(), Some(1));
        assert_eq!(item.minutes(), Int::parse(minutes).as_ref());
        match (item.used_percent(), from_str(percent).unwrap()) {
            (UsagePercent::Integer(n), Value::Int(ref expected)) => assert_eq!(n, expected),
            (UsagePercent::Float(x), Value::Float(expected)) => {
                assert_eq!(x.to_bits(), expected.to_bits())
            }
            pair => panic!("{pair:?}"),
        }
        assert_eq!(
            json::to_string(item.as_value(), &Options::wire()),
            json::to_string(&from_str(&window).unwrap(), &Options::wire())
        );
    }
}

fn refused(raw: &Value) {
    let car_machine::domain::usage::UsageError::Malformed(original) =
        UsageAnswer::try_from(raw).expect_err("must not grant availability")
    else {
        panic!("expected a malformed answer")
    };
    assert!(std::ptr::eq(original, raw));
    for options in [Options::new(), Options::wire()] {
        assert_eq!(
            json::to_string(original, &options),
            json::to_string(raw, &options)
        );
    }
}

#[test]
fn malformed_answers_stay_available_for_output_only() {
    let good = OPEN.replace("WINDOW", WINDOW);
    for bad in [
        "null".to_owned(),
        "{}".into(),
        r#"{"available":true}"#.into(),
        OPEN.replace("WINDOW", ""),
        OPEN.replace("[WINDOW]", "null"),
        OPEN.replace(",\"windows\":[WINDOW]", ""),
        good.replace("true", "1"),
        good.replace("true", "null"),
        good.replace("null", "1"),
        good.replace("exposed_windows\"", "unknown\""),
        good.replace("guaranteed", "changed"),
        good.replace("legacy", "private"),
        good.replace("primary", "daily"),
        good.replace("300", "0"),
        good.replace("300", "1.0"),
        good.replace("300", "true"),
        good.replace(":1,", ":0,"),
        good.replace(":1,", ":4102444801,"),
        good.replace(":1,", ":1.0,"),
        good.replace("\"window_minutes\":300", "\"extra\":300"),
        good.replace("\"window\":", "\"credits\":{},\"window\":"),
        good.replace("\"reason\":", "\"account\":0,\"reason\":"),
        OPEN.replace("WINDOW", &format!("{WINDOW},null")),
    ] {
        refused(&from_str(&bad).unwrap());
    }
    for bad in [
        "null",
        "false",
        "true",
        "-1",
        "100",
        "100.0",
        "18446744073709551616",
        "1e999",
        "-1e999",
        r#""""#,
        r#""\udfff""#,
        "[]",
        "{}",
        r#"{"\u0000bytes":"00fF"}"#,
        r#"{"\u0000bytes":""}"#,
        r#"{"\u0000bytes":"f"}"#,
        r#"{"\u0000bytes":0}"#,
        r#"{"\u0000bytes":"00","x":null}"#,
    ] {
        refused(&car_machine::compat::loads(&good.replace("-0.0", bad)).unwrap());
    }
    let mut raw = from_str(&good).unwrap();
    let Value::Object(map) = &mut raw else {
        unreachable!()
    };
    map.insert(
        "first".into(),
        car_machine::compat::loads(r#""\ud800""#).unwrap(),
    );
    map.insert("z".into(), Value::Float(f64::NEG_INFINITY));
    map.insert(
        "a".into(),
        Value::Int(Int::parse(&"9".repeat(4301)).unwrap()),
    );
    refused(&raw);
}

#[test]
fn omitted_and_empty_cannot_be_interchanged() {
    let unknown = r#"{"available":null,"reset_at":null,"limit_type":"unknown","reason":"usage_snapshot_unknown"}"#;
    let named = r#"{"available":null,"reset_at":null,"limit_type":"unknown","reason":"usage_no_exposed_windows","windows":[]}"#;
    let raw = from_str(unknown).unwrap();
    let missing = UsageAnswer::try_from(&raw).unwrap();
    assert!(matches!(missing.decision(), UsageDecision::Unknown));
    assert!(missing.windows().is_none());
    let raw = from_str(named).unwrap();
    let empty = UsageAnswer::try_from(&raw).unwrap();
    assert!(matches!(empty.decision(), UsageDecision::NoExposedWindows));
    assert_eq!(empty.windows().unwrap().len(), 0);
    refused(&from_str(&unknown.replace("snapshot_unknown", "no_exposed_windows")).unwrap());
    refused(&from_str(&named.replace("no_exposed_windows", "snapshot_unknown")).unwrap());
}

#[test]
fn exhausted_labels_and_reset_only_describe_the_exhausted_windows() {
    let blocked = WINDOW.replace("-0.0", "100");
    let other = blocked
        .replace("300", "10")
        .replace("primary", "secondary")
        .replace(":1,", ":5,");
    let spare = WINDOW
        .replace("legacy", "other")
        .replace("300", "30")
        .replace(":1,", ":9,");
    let reply = format!(
        r#"{{"available":false,"reset_at":5,"limit_type":"10m,300m","reason":"one_or_more_exposed_windows_exhausted_blocking_bucket_not_attributed","windows":[{blocked},{other},{spare}]}}"#
    );
    let raw = from_str(&reply).unwrap();
    let answer = UsageAnswer::try_from(&raw).unwrap();
    assert!(matches!(
        answer.decision(),
        UsageDecision::Exhausted { reset_at: Some(5) }
    ));
    assert_eq!(
        json::to_string(answer.as_value(), &Options::wire().separators(",", ":")).unwrap(),
        reply
    );
    for bad in [
        "10m",
        "10m,300m,30m",
        "10m,10m,300m",
        "300m,10m",
        "010m,300m",
    ] {
        refused(&from_str(&reply.replace("10m,300m", bad)).unwrap());
    }
    refused(&from_str(&reply.replacen(":5,", ":9,", 1)).unwrap());
}
