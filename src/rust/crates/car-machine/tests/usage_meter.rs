use car_machine::domain::usage::{meter_windows, newest_made};
use car_machine::json::{Options, Value, from_str, to_string};

#[test]
fn older_or_unreadable_meters_leave_the_original_reading_alone() {
    let own = from_str(r#"{"read_at":200,"windows":true}"#).unwrap();
    for added in [
        "null",
        "{}",
        r#"{"meter":[]}"#,
        r#"{"meter":{"read_at":201}}"#,
        r#"{"meter":{"read_at":false,"windows":[]}}"#,
        r#"{"meter":{"read_at":200.0,"windows":[false]}}"#,
        r#"{"meter":{"read_at":199,"windows":[]}}"#,
    ] {
        assert_eq!(newest_made(&own, &from_str(added).unwrap()), Ok(None));
    }
    let later = from_str(r#"{"meter":{"read_at":201,"windows":[]}}"#).unwrap();
    assert_eq!(newest_made(&own, &later), Err("TypeError"));
}

#[test]
fn meter_retains_known_slots_or_orders_by_duration_when_no_usable_rows_exist() {
    let windows = r#"[{"bucket":"premium","window_minutes":300,"used_percent":1.0,"reset_at":1,"band":"warn"},{"bucket":"premium","window_minutes":null,"used_percent":0,"reset_at":null}]"#;
    let added = from_str(&format!(
        r#"{{"meter":{{"read_at":201,"windows":{windows}}}}}"#
    ))
    .unwrap();
    let expected = r#"{"read_at":201,"windows":[{"bucket":"premium","window":"primary","used_percent":1.0,"window_minutes":300,"reset_at":1},{"bucket":"premium","window":"secondary","used_percent":0,"window_minutes":null,"reset_at":null}]}"#;
    for previous in [
        "null",
        "false",
        "0",
        "-0.0",
        "[]",
        "[0,null]",
        "{}",
        "{\"name\":1}",
        r#""abc""#,
    ] {
        let own = from_str(&format!(r#"{{"read_at":100,"windows":{previous}}}"#)).unwrap();
        let selected = newest_made(&own, &added).unwrap().unwrap();
        assert_eq!(
            to_string(&selected, &Options::wire().separators(",", ":")).unwrap(),
            expected
        );
    }
    let own = from_str(r#"{"windows":[{"bucket":"premium","window_minutes":300,"window":"primary"},{"bucket":"premium","window_minutes":300.0,"window":"secondary"}]}"#).unwrap();
    let selected = newest_made(&own, &added).unwrap().unwrap();
    assert_eq!(
        to_string(&selected, &Options::wire().separators(",", ":")).unwrap(),
        expected.replace("primary", "secondary")
    );
    for previous in [
        "true",
        "1",
        "1.5",
        r#"[{"bucket":[]}]"#,
        r#"[{"window_minutes":{}}]"#,
    ] {
        let own = from_str(&format!(r#"{{"windows":{previous}}}"#)).unwrap();
        assert_eq!(
            meter_windows(&from_str(windows).unwrap(), &own),
            Err("TypeError")
        );
    }
    assert_eq!(meter_windows(&Value::Null, &own), Ok(None));
}
