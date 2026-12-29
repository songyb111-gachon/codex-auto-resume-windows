use car_codex::usage::parse_usage;
use car_machine::json::{Options, Value, to_string};

const UNKNOWN: &str = r#"{"available":null,"reset_at":null,"limit_type":"unknown","reason":"usage_snapshot_unknown"}"#;
const EMPTY: &str = r#"{"available":null,"reset_at":null,"limit_type":"unknown","reason":"usage_no_exposed_windows","windows":[]}"#;

fn compare(raw: &str, expected: Result<&str, &str>) {
    let source = car_machine::compat::loads(raw).unwrap();
    let options = Options::wire().separators(",", ":");
    let old = parse_usage(&source).map(|row| to_string(&Value::Object(row), &options).unwrap());
    assert_eq!(old.as_deref().map_err(|e| *e), expected, "{raw}");
    let mut storage = Value::Null;
    let direct = car_codex::usage::usage_answer(&source, &mut storage)
        .map(|answer| to_string(answer.as_value(), &options).unwrap())
        .map_err(|fault| fault.class());
    assert_eq!(direct, old, "{raw}");
    let owned = car_codex::usage::usage_reply(&source);
    drop(source);
    let owned = owned
        .map(|reply| to_string(reply.answer().unwrap().as_value(), &options).unwrap())
        .map_err(|fault| fault.class());
    assert_eq!(owned, old, "{raw}");
}

#[test]
fn recorded_readings_keep_all_five_fields_in_order() {
    compare(
        r#"{"rateLimitsByLimitId":{"codex":{"primary":{"usedPercent":100,"windowDurationMins":300,"resetsAt":1788631600},"secondary":null}},"account":"someone"}"#,
        Ok(
            r#"{"available":false,"reset_at":1788631600,"limit_type":"300m","reason":"one_or_more_exposed_windows_exhausted_blocking_bucket_not_attributed","windows":[{"bucket":"codex","window":"primary","used_percent":100,"window_minutes":300,"reset_at":1788631600}]}"#,
        ),
    );
    compare(
        r#"{"rateLimitsByLimitId":{"codex":{"primary":{"usedPercent":98.0,"windowDurationMins":300,"resetsAt":1788645827},"secondary":{"usedPercent":34.0,"windowDurationMins":10080,"resetsAt":1789108889}},"premium":{"primary":null,"secondary":null}}}"#,
        Ok(
            r#"{"available":true,"reset_at":null,"limit_type":"exposed_windows","reason":"exposed_windows_available_specific_model_bucket_not_guaranteed","windows":[{"bucket":"codex","window":"primary","used_percent":98.0,"window_minutes":300,"reset_at":1788645827},{"bucket":"codex","window":"secondary","used_percent":34.0,"window_minutes":10080,"reset_at":1789108889}]}"#,
        ),
    );
}

#[test]
fn every_unreadable_restriction_with_an_open_window_withholds_availability() {
    for odd in [
        "true",
        "false",
        "-1",
        "1e999",
        "-1e999",
        "null",
        r#""\udfff""#,
        r#""""#,
        "[]",
        "{}",
        r#"{"\u0000bytes":"00fF"}"#,
    ] {
        for slot in ["primary", "daily"] {
            compare(
                &format!(
                    r#"{{"rateLimits":{{"secondary":{{"usedPercent":0}},"{slot}":{{"usedPercent":{odd}}}}}}}"#
                ),
                Ok(UNKNOWN),
            );
        }
    }
    for odd in [
        r#""rateLimitReachedType":"future""#,
        r#""rateLimitReachedType":[] "#,
        r#""spendControlReached":0"#,
        r#""daily":{"usedPercent":1,"resetsAt":4102444801}"#,
        r#""daily":{"usedPercent":0,"windowDurationMins":0}"#,
        r#""daily":{"usedPercent":100}"#,
    ] {
        compare(
            &format!(r#"{{"rateLimits":{{"primary":{{"usedPercent":1}},{odd}}}}}"#),
            Ok(UNKNOWN),
        );
    }
    compare(
        r#"{"rateLimitsByLimitId":{"codex":{"primary":null,"secondary":null,"rateLimitReachedType":"future"}}}"#,
        Ok(EMPTY),
    );
    compare(
        r#"{"rateLimitsByLimitId":{"codex":{"primary":null}}}"#,
        Ok(UNKNOWN),
    );
}

#[test]
fn only_exposed_percent_overflow_escapes_and_only_when_reached() {
    let huge = "9".repeat(400);
    for (name, expected) in [("primary", Err("OverflowError")), ("daily", Ok(UNKNOWN))] {
        compare(
            &format!(
                r#"{{"rateLimits":{{"secondary":{{"usedPercent":0}},"{name}":{{"usedPercent":{huge}}}}}}}"#
            ),
            expected,
        );
    }
    compare(
        &format!(
            r#"{{"rateLimitsByLimitId":{{"a":false,"b":{{"primary":{{"usedPercent":{huge}}}}}}}}}"#
        ),
        Ok(UNKNOWN),
    );
    compare(
        &format!(
            r#"{{"rateLimitsByLimitId":{{"a":{{"primary":{{"usedPercent":{huge}}}}},"b":false}}}}"#
        ),
        Err("OverflowError"),
    );
}

#[test]
fn proven_spending_outweighs_an_unfamiliar_limit_but_never_an_invalid_slot() {
    for reason in [
        "workspace_owner_credits_depleted",
        "workspace_member_credits_depleted",
        "workspace_owner_usage_limit_reached",
        "workspace_member_usage_limit_reached",
    ] {
        compare(
            &format!(
                r#"{{"rateLimitsByLimitId":{{"a":{{"rateLimitReachedType":"future"}},"b":{{"rateLimitReachedType":"{reason}"}}}}}}"#
            ),
            Ok(
                r#"{"available":false,"reset_at":null,"limit_type":"spend_or_credits","reason":"account_spend_or_credit_block","windows":[]}"#,
            ),
        );
    }
    compare(
        r#"{"rateLimits":{"spendControlReached":true,"primary":{"usedPercent":100},"secondary":false}}"#,
        Ok(UNKNOWN),
    );
}
