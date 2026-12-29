use car_machine::json::{Options, Value, from_str, to_string};
use car_policy::settings::statusfile::{clean, content};

const PREFIX: &str = r#"{"format":"codex-auto-resume/status/1","written_at":1800000000.0,"version":"v","watcher":"running","recovery":"on","engine":"verified","pending":0,"states":{},"next_check_at":null,"usage":"#;
const ROW: &str = r#"{"bucket":"codex","window":"primary","used_percent":-0.0,"window_minutes":300,"reset_at":1}"#;
const SHUFFLED: &str = r#"{"reset_at":1,"window_minutes":300,"used_percent":-0.0,"window":"primary","bucket":"codex"}"#;

fn compact(value: &Value) -> String {
    to_string(value, &Options::new().separators(",", ":")).unwrap()
}

fn document(reading: &str) -> Result<String, &'static str> {
    let yes = Value::Bool(true);
    content(
        &Value::from(1800000000),
        &Value::lit("v"),
        &yes,
        &yes,
        &Value::Bool(false),
        &Value::lit("verified"),
        &Value::Null,
        &from_str(reading).unwrap(),
    )
    .map(|value| compact(&value))
}

#[test]
fn output_projects_only_the_timestamp_and_canonical_windows() {
    let input = format!(r#"{{"unused":true,"windows":[{SHUFFLED}],"read_at":7}}"#);
    let raw = from_str(&input).unwrap();
    let (at, windows) = car_policy::settings::statusfile::usage_projection(&raw)
        .unwrap()
        .unwrap();
    assert_eq!(at, 7.0);
    let Value::Object(fields) = &raw else {
        unreachable!()
    };
    assert!(std::ptr::eq(windows.as_value(), &fields["windows"]));
    let expected = format!(r#"{PREFIX}{{"read_at":7.0,"windows":[{ROW}]}}}}"#);
    assert_eq!(document(&input).unwrap(), expected);
    let exact = format!(r#"{PREFIX}{{"read_at":7,"windows":[{SHUFFLED}]}}}}"#);
    assert_eq!(compact(&clean(&from_str(&exact).unwrap()).unwrap()), exact);
    for odd in [
        exact.replace(r#""read_at":7"#, r#""read_at":true"#),
        exact.replace(r#""read_at":7"#, r#""read_at":7,"account":0"#),
        exact.replace("300", "100801"),
        format!(r#"{PREFIX}{{"windows":[{ROW}],"read_at":7}}}}"#),
    ] {
        assert_eq!(clean(&from_str(&odd).unwrap()), Err("ValueError"));
    }
}

#[test]
fn malformed_windows_are_omitted_on_write_and_refused_on_read() {
    for bad in [
        String::new(),
        [ROW; 9].join(","),
        ROW.replace("300", "0"),
        ROW.replace("-0.0", "10001"),
        ROW.replace("-0.0", "false"),
        ROW.replace(r#""bucket""#, r#""credits":0,"bucket""#),
    ] {
        let input = format!(r#"{{"read_at":7,"windows":[{bad}]}}"#);
        assert_eq!(document(&input).unwrap(), format!("{PREFIX}null}}"));
        let full = format!("{PREFIX}{input}}}");
        assert_eq!(clean(&from_str(&full).unwrap()), Err("ValueError"));
    }
}

#[test]
fn cleaning_checks_the_time_first_but_content_checks_both_fields() {
    let huge = "9".repeat(400);
    let input = format!(
        r#"{{"read_at":false,"windows":[{}]}}"#,
        ROW.replace("-0.0", &huge)
    );
    assert_eq!(document(&input), Err("OverflowError"));
    assert_eq!(
        clean(&from_str(&format!("{PREFIX}{input}}}")).unwrap()),
        Err("ValueError")
    );
    assert_eq!(
        document(&format!(r#"{{"read_at":{huge},"windows":[]}}"#)),
        Err("OverflowError")
    );
}

#[test]
fn writing_converts_time_and_cleaning_preserves_it() {
    for (at, written) in [
        ("201", Some("201.0")),
        ("0", Some("0.0")),
        ("-0.0", Some("-0.0")),
        ("201.5", Some("201.5")),
        ("253402300799", Some("253402300799.0")),
        ("253402300799.5", None),
        ("-1.0", None),
    ] {
        let reading = format!(r#"{{"read_at":{at},"windows":[{SHUFFLED}]}}"#);
        let original = format!("{PREFIX}{reading}}}");
        let cleaned = clean(&from_str(&original).unwrap()).map(|value| compact(&value));
        if let Some(time) = written {
            assert_eq!(cleaned.unwrap(), original);
            assert_eq!(
                document(&reading).unwrap(),
                format!(r#"{PREFIX}{{"read_at":{time},"windows":[{ROW}]}}}}"#)
            );
        } else {
            assert_eq!(cleaned, Err("ValueError"));
            assert_eq!(document(&reading).unwrap(), format!("{PREFIX}null}}"));
        }
    }
}
