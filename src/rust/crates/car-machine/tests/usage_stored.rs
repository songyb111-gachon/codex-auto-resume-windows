use car_machine::domain::usage::{
    self, MAX_TEXT, MAX_WINDOWS, StoredWindows, UsageReading, UsageWindow,
};
use car_machine::json::{Options, Value, from_str, to_string};

const ROW: &str = r#"{"bucket":"codex","window":"primary","used_percent":20,"window_minutes":300,"reset_at":1800000000}"#;
const LAST: &str = r#"{"bucket":"other","window":"secondary","used_percent":-0.0,"window_minutes":null,"reset_at":null}"#;

fn compact(value: &Value) -> String {
    to_string(value, &Options::new().separators(",", ":")).unwrap()
}

#[test]
fn heartbeat_writes_compact_windows_and_projects_a_float_time() {
    let input = format!(
        r#"[{{"window_minutes":300,"window":"primary","used_percent":20,"bucket":"codex","reset_at":1800000000}},{LAST}]"#
    );
    let windows = from_str(&input).unwrap();
    let expected = format!("[{ROW},{LAST}]");
    let borrowed = StoredWindows::read(&windows).unwrap().unwrap();
    assert!(std::ptr::eq(borrowed.as_value(), &windows));
    assert_eq!(compact(borrowed.as_value()), input);
    assert_eq!(borrowed.encode().unwrap().unwrap(), expected);
    let encoded = usage::encode(&windows).unwrap().unwrap();
    assert_eq!(encoded, expected);
    let stored = usage::decode(&Value::from(encoded)).unwrap().unwrap();
    let reading = Value::Object(
        [
            ("read_at".into(), Value::Float(1799655000.0)),
            ("windows".into(), Value::Array(stored)),
        ]
        .into_iter()
        .collect(),
    );
    let projected = format!(r#"{{"read_at":1799655000.0,"windows":{expected}}}"#);
    assert_eq!(compact(&reading), projected);
    let checked = UsageReading::try_from(&reading).unwrap();
    assert!(std::ptr::eq(checked.as_value(), &reading));
    assert_eq!(checked.read_at(), 1799655000.0);
    assert_eq!(checked.windows().windows().len(), 2);
    assert_eq!(compact(checked.as_value()), projected);
    for invalid in [
        projected.replace("1799655000.0", "true"),
        projected.replace("1799655000.0", "1e999"),
        projected.replace(&expected, "[]"),
        projected.replace("300", "100801"),
        projected.replace("\"read_at\":", "\"account\":0,\"read_at\":"),
    ] {
        let odd = from_str(&invalid).unwrap();
        let usage::UsageError::Malformed(original) = UsageReading::try_from(&odd).unwrap_err()
        else {
            panic!("expected a malformed reading")
        };
        assert!(std::ptr::eq(original, &odd));
    }
    let reply = from_str(&format!(r#"{{"credits":{{}},"windows":{input}}}"#)).unwrap();
    assert_eq!(
        compact(&Value::Array(usage::windows_of(&reply).unwrap().unwrap())),
        expected
    );
}

#[test]
fn codex_accepts_windows_too_large_for_the_heartbeat() {
    for wide in [
        ROW.replace("300", "100801"),
        ROW.replace(":20,", ":10001,"),
        ROW.replace("300", "18446744073709551616"),
    ] {
        let item = from_str(&wide).unwrap();
        assert_eq!(
            compact(UsageWindow::read(&item).unwrap().unwrap().as_value()),
            wide
        );
        let windows = Value::Array(vec![item]);
        assert!(StoredWindows::read(&windows).unwrap().is_none());
    }
}

#[test]
fn stored_bounds_include_both_endpoints_and_reject_one_step_beyond() {
    assert_eq!((MAX_WINDOWS, MAX_TEXT), (8, 2048));
    let max = ROW
        .replace(":20,", ":10000.0,")
        .replace("300", "100800")
        .replace("1800000000", "4102444800");
    let min = ROW
        .replace(":20,", ":5e-324,")
        .replace("300", "1")
        .replace("1800000000", "1");
    let eight = format!("[{},{min},{max}]", [ROW; 6].join(","));
    let padded = format!("{eight:<2048}");
    let rows = usage::decode(&Value::from(padded.clone()))
        .unwrap()
        .unwrap();
    assert_eq!(usage::encode(&Value::Array(rows)).unwrap().unwrap(), eight);
    assert_eq!(usage::decode(&Value::from(format!("{padded} "))), Ok(None));
    for input in [
        "null",
        "",
        "[]",
        "{}",
        "[",
        &format!("[{}]", [ROW; 9].join(",")),
    ] {
        assert_eq!(usage::decode(&Value::from(input)), Ok(None));
    }
    for invalid in [
        max.replace("10000.0", "10000.00001"),
        max.replace("100800", "100801"),
        max.replace("4102444800", "4102444801"),
        ROW.replace("1800000000", "0"),
        ROW.replace("1800000000", "1.0"),
        ROW.replace("300", "0"),
        ROW.replace("300", "true"),
        ROW.replace("300", "300.0"),
        ROW.replace("300", "18446744073709551616"),
        ROW.replace("codex", "another"),
        ROW.replace("primary", "third"),
        ROW.replace("\"window\":", "\"account\":0,\"window\":"),
        ROW.replace("\"bucket\":", "\"credits\":"),
        ROW.replace(":20,", ":false,"),
        ROW.replace(":20,", ":-0.01,"),
        ROW.replace(":20,", ":1e999,"),
        ROW.replace(":20,", ":null,"),
    ] {
        let array = format!("[{ROW},{invalid}]");
        assert_eq!(
            usage::encode(&from_str(&array).unwrap()),
            Ok(None),
            "{array}"
        );
        assert_eq!(usage::decode(&Value::from(array)), Ok(None));
    }
}

#[test]
fn integer_overflow_stays_after_shape_and_bucket_checks_but_before_timing() {
    let huge = ROW.replace(":20,", &format!(":{},", "9".repeat(400)));
    let input = format!("[{}]", huge.replace("300", "false"));
    assert_eq!(
        usage::encode(&from_str(&input).unwrap()),
        Err("OverflowError")
    );
    assert_eq!(usage::decode(&Value::from(input)), Err("OverflowError"));
    for ignored in [
        format!("[null,{huge}]"),
        format!("[{}]", [huge.as_str(); 9].join(",")),
        format!("[{}]", huge.replace("codex", "odd")),
        format!("[{}]", huge.replace("reset_at", "other")),
    ] {
        assert_eq!(usage::encode(&from_str(&ignored).unwrap()), Ok(None));
    }
}
