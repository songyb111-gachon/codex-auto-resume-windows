use car_codex::usage::parse_usage;
use car_machine::domain::usage::{UsageAnswer, UsageDecision, UsageError};
use car_machine::json::{Options, Value, from_str, to_string};

#[test]
fn many_distinct_durations_keep_wire_order_and_sorted_labels() {
    for n in [1, 10, 100, 1000] {
        let rows = (1..=n)
            .map(|i| {
                format!(
                    r#""bucket{i}":{{"primary":{{"usedPercent":100,"windowDurationMins":{i}}}}}"#
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let doc = from_str(&format!(r#"{{"rateLimitsByLimitId":{{{rows}}}}}"#)).unwrap();
        let mut labels = (1..=n).map(|i| format!("{i}m")).collect::<Vec<_>>();
        labels.sort();
        let windows=(1..=n).map(|i|format!(r#"{{"bucket":"other","window":"primary","used_percent":100,"window_minutes":{i},"reset_at":null}}"#)).collect::<Vec<_>>().join(",");
        let expected = format!(
            r#"{{"available":false,"reset_at":null,"limit_type":"{}","reason":"one_or_more_exposed_windows_exhausted_blocking_bucket_not_attributed","windows":[{windows}]}}"#,
            labels.join(",")
        );
        let answer = Value::Object(parse_usage(&doc).unwrap());
        let checked = UsageAnswer::try_from(&answer).unwrap();
        assert!(matches!(
            checked.decision(),
            UsageDecision::Exhausted { reset_at: None }
        ));
        assert_eq!(
            to_string(checked.as_value(), &Options::wire().separators(",", ":")).unwrap(),
            expected
        );
    }
}

#[test]
fn invalid_denials_lend_the_exact_original() {
    let denied = r#"{"available":false,"reset_at":null,"limit_type":"unattributed","reason":"server_reports_ordinary_usage_blocked","windows":[]}"#;
    for odd in [
        denied.replace("false","true"),
        denied.replace("null","1"),
        denied.replace("unattributed","unknown"),
        denied.replace("blocked","other"),
        denied.replace("[]",r#"[{"bucket":"legacy","window":"primary","used_percent":100,"window_minutes":null,"reset_at":null}]"#)
    ] {
        let raw=from_str(&odd).unwrap();
        let UsageError::Malformed(original)=UsageAnswer::try_from(&raw).unwrap_err() else {panic!("wrong error")};
        assert!(std::ptr::eq(original,&raw));
        assert_eq!(to_string(original,&Options::wire().separators(",",":")).unwrap(),odd);
    }
}
