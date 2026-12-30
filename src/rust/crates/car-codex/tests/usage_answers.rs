use car_codex::usage::parse_usage;
use car_machine::domain::usage::{UsageAnswer, UsageDecision};
use car_machine::json::{Options, Value, from_str, to_string};

fn check(input: &str, expected: &str) {
    let answer = Value::Object(parse_usage(&from_str(input).unwrap()).unwrap());
    let compact = Options::wire().separators(",", ":");
    let owned = car_codex::usage::usage_reply(&from_str(input).unwrap()).unwrap();
    assert_eq!(
        to_string(owned.answer().unwrap().as_value(), &compact).unwrap(),
        expected
    );
    assert_eq!(to_string(&answer, &compact).unwrap(), expected, "{input}");
    let typed = UsageAnswer::try_from(&answer).unwrap();
    let mut storage = Value::Null;
    let direct = car_codex::usage::usage_answer(&from_str(input).unwrap(), &mut storage).unwrap();
    assert_eq!(to_string(direct.as_value(), &compact).unwrap(), expected);
    assert_eq!(to_string(typed.as_value(), &compact).unwrap(), expected);
    let projected = typed
        .windows()
        .map(|windows| Value::Array(windows.map(|window| window.as_value().clone()).collect()));
    let Value::Object(fields) = &answer else {
        unreachable!()
    };
    assert_eq!(projected.as_ref(), fields.get("windows"));
    match typed.decision() {
        UsageDecision::ProbeUnavailable => panic!("only the transport reports a failed probe"),
        UsageDecision::Unknown => assert_eq!(expected, UNKNOWN),
        UsageDecision::NoExposedWindows => assert_eq!(expected, EMPTY),
        UsageDecision::Available(_) => assert_eq!(expected, OPEN),
        UsageDecision::SpendOrCredits => {
            assert!(expected.contains("account_spend_or_credit_block"))
        }
        UsageDecision::OrdinaryBlocked => {
            assert!(expected.contains("server_reports_ordinary_usage_blocked"))
        }
        UsageDecision::Unattributed => {
            assert!(expected.contains("server_reports_rate_limit_reached"))
        }
        UsageDecision::Exhausted { reset_at } => {
            assert!(expected.contains("exposed_windows_exhausted"));
            assert_eq!(
                reset_at.map_or(Value::Null, Value::from),
                fields["reset_at"]
            );
        }
    }
}

const UNKNOWN: &str = r#"{"available":null,"reset_at":null,"limit_type":"unknown","reason":"usage_snapshot_unknown"}"#;
const EMPTY: &str = r#"{"available":null,"reset_at":null,"limit_type":"unknown","reason":"usage_no_exposed_windows","windows":[]}"#;
const OPEN: &str = r#"{"available":true,"reset_at":null,"limit_type":"exposed_windows","reason":"exposed_windows_available_specific_model_bucket_not_guaranteed","windows":[{"bucket":"codex","window":"primary","used_percent":20,"window_minutes":300,"reset_at":1800000000},{"bucket":"premium","window":"secondary","used_percent":-0.0,"window_minutes":null,"reset_at":null}]}"#;

#[test]
fn ordinary_modern_answer_keeps_order_kinds_and_only_public_fields() {
    check(
        r#"{"rateLimitsByLimitId":{"codex":{"primary":{"usedPercent":20,"windowDurationMins":300,"resetsAt":1800000000},"credits":{"balance":1}},"premium":{"secondary":{"usedPercent":-0.0},"planType":"private"}},"rateLimits":{"spendControlReached":true}}"#,
        OPEN,
    );
}

#[test]
fn omitted_empty_and_partial_answers() {
    for input in [
        "null",
        "{}",
        r#"{"rateLimits":{"primary":null}}"#,
        r#"{"rateLimitsByLimitId":[],"rateLimits":{"primary":{"usedPercent":20}}}"#,
        r#"{"rateLimitsByLimitId":{"codex":{"primary":{"usedPercent":20}},"bad":false}}"#,
        r#"{"rateLimits":{"primary":{"usedPercent":20},"rateLimitReachedType":"new_cap"}}"#,
        r#"{"rateLimits":{"primary":{"usedPercent":20},"daily":{"usedPercent":100}}}"#,
        r#"{"rateLimits":{"primary":{"usedPercent":20},"spendControlReached":"true"}}"#,
        r#"{"rateLimits":{"primary":{"usedPercent":20},"secondary":{"usedPercent":1,"resetsAt":0}}}"#,
        r#"{"rateLimits":{"spendControlReached":true,"secondary":{"usedPercent":true}}}"#,
    ] {
        check(input, UNKNOWN);
    }
    check(r#"{"rateLimits":{"primary":null,"secondary":null}}"#, EMPTY);
}

#[test]
fn proven_blocks_keep_priority_and_exhausted_kinds_are_sorted_distinct() {
    check(
        r#"{"rateLimits":{"spendControlReached":true,"primary":{"usedPercent":100},"rateLimitReachedType":"rate_limit_reached"}}"#,
        r#"{"available":false,"reset_at":null,"limit_type":"spend_or_credits","reason":"account_spend_or_credit_block","windows":[{"bucket":"legacy","window":"primary","used_percent":100,"window_minutes":null,"reset_at":null}]}"#,
    );
    check(
        r#"{"rateLimitsByLimitId":{"premium":{"primary":{"usedPercent":100.0,"windowDurationMins":300,"resetsAt":5},"secondary":{"usedPercent":200,"windowDurationMins":10080,"resetsAt":8},"rateLimitReachedType":"rate_limit_reached"},"private":{"secondary":{"usedPercent":100,"windowDurationMins":300,"resetsAt":1},"daily":{"usedPercent":100}}}}"#,
        r#"{"available":false,"reset_at":8,"limit_type":"10080m,300m","reason":"one_or_more_exposed_windows_exhausted_blocking_bucket_not_attributed","windows":[{"bucket":"premium","window":"primary","used_percent":100.0,"window_minutes":300,"reset_at":5},{"bucket":"premium","window":"secondary","used_percent":200,"window_minutes":10080,"reset_at":8},{"bucket":"other","window":"secondary","used_percent":100,"window_minutes":300,"reset_at":1}]}"#,
    );
    check(
        r#"{"rateLimitsByLimitId":{},"rateLimits":{"primary":{"usedPercent":10001.0,"windowDurationMins":18446744073709551616},"secondary":{"usedPercent":100,"resetsAt":8}}}"#,
        r#"{"available":false,"reset_at":null,"limit_type":"18446744073709551616m,unknownm","reason":"one_or_more_exposed_windows_exhausted_blocking_bucket_not_attributed","windows":[{"bucket":"legacy","window":"primary","used_percent":10001.0,"window_minutes":18446744073709551616,"reset_at":null},{"bucket":"legacy","window":"secondary","used_percent":100,"window_minutes":null,"reset_at":8}]}"#,
    );
    check(
        r#"{"rateLimits":{"rateLimitReachedType":"rate_limit_reached","daily":{"usedPercent":100}}}"#,
        r#"{"available":false,"reset_at":null,"limit_type":"unattributed","reason":"server_reports_rate_limit_reached","windows":[]}"#,
    );
}

#[test]
fn a_denial_keeps_windows_and_has_its_own_reason() {
    check(
        r#"{"ordinaryUsageAllowed":false,"rateLimits":{"primary":{"usedPercent":2}}}"#,
        r#"{"available":false,"reset_at":null,"limit_type":"unattributed","reason":"server_reports_ordinary_usage_blocked","windows":[{"bucket":"legacy","window":"primary","used_percent":2,"window_minutes":null,"reset_at":null}]}"#,
    );
    check(
        r#"{"ordinaryUsageAllowed":false}"#,
        r#"{"available":false,"reset_at":null,"limit_type":"unattributed","reason":"server_reports_ordinary_usage_blocked","windows":[]}"#,
    );
    // Null is no bucket, not one that cannot be read.
    for modern in [
        "",
        r#""rateLimitsByLimitId":null,"#,
        r#""rateLimitsByLimitId":{},"#,
    ] {
        check(
            &format!(r#"{{"ordinaryUsageAllowed":false,{modern}"rateLimits":null}}"#),
            r#"{"available":false,"reset_at":null,"limit_type":"unattributed","reason":"server_reports_ordinary_usage_blocked","windows":[]}"#,
        );
    }
    check(r#"{"rateLimits":null}"#, UNKNOWN);
}

#[test]
fn stronger_limits_keep_their_reason() {
    check(
        r#"{"ordinaryUsageAllowed":false,"rateLimits":{"rateLimitReachedType":"rate_limit_reached"}}"#,
        r#"{"available":false,"reset_at":null,"limit_type":"unattributed","reason":"server_reports_rate_limit_reached","windows":[]}"#,
    );
    check(
        r#"{"ordinaryUsageAllowed":true,"rateLimits":{"spendControlReached":true,"primary":{"usedPercent":100,"windowDurationMins":1}}}"#,
        r#"{"available":false,"reset_at":null,"limit_type":"1m","reason":"one_or_more_exposed_windows_exhausted_blocking_bucket_not_attributed","windows":[{"bucket":"legacy","window":"primary","used_percent":100,"window_minutes":1,"reset_at":null}]}"#,
    );
    check(
        r#"{"ordinaryUsageAllowed":true,"rateLimits":{"spendControlReached":true,"rateLimitReachedType":"workspace_member_usage_limit_reached"}}"#,
        r#"{"available":false,"reset_at":null,"limit_type":"spend_or_credits","reason":"account_spend_or_credit_block","windows":[]}"#,
    );
}

#[test]
fn invalid_permission_stops_before_any_windows() {
    for bad in ["0", "1", "1.0", "[]", "{}", r#""false""#] {
        check(
            &format!(
                r#"{{"ordinaryUsageAllowed":{bad},"rateLimits":{{"primary":{{"usedPercent":{}}}}}}}"#,
                "9".repeat(400)
            ),
            UNKNOWN,
        );
    }
    check(
        r#"{"ordinaryUsageAllowed":true,"rateLimits":{"spendControlReached":1}}"#,
        UNKNOWN,
    );
    check(
        r#"{"ordinaryUsageAllowed":true,"rateLimits":{"spendControlReached":true,"rateLimitReachedType":"new","primary":{"usedPercent":1}}}"#,
        UNKNOWN,
    );
}

/// The windows reset credits, the usage meter and the reset watch read are the answer's own, except where only the
/// permission is unreadable.
#[test]
fn the_exposed_windows_follow_a_readable_permission() {
    let one = r#"[{"bucket":"legacy","window":"primary","used_percent":50,"window_minutes":300,"reset_at":null}]"#;
    let unknown_word = r#""rateLimitReachedType":"new_cap""#;
    let extra = r#""daily":{"usedPercent":"most"}"#;
    let spent = r#""spendControlReached":true"#;
    for (permission, rest, kept) in [
        ("false", unknown_word.to_owned(), true),
        ("false", extra.to_owned(), true),
        ("true", unknown_word.to_owned(), false),
        ("null", extra.to_owned(), false),
        ("true", format!("{spent},{unknown_word}"), false),
        ("null", format!("{spent},{unknown_word}"), true),
        ("\"no\"", spent.to_owned(), true),
    ] {
        let reply = from_str(&format!(
            r#"{{"ordinaryUsageAllowed":{permission},"rateLimits":{{"primary":{{"usedPercent":50,"windowDurationMins":300}},{rest}}}}}"#
        ))
        .unwrap();
        let found = car_codex::usage::credit_windows(&reply)
            .unwrap()
            .map(Value::Array);
        let expected = kept.then(|| from_str(one).unwrap());
        assert_eq!(found, expected, "{permission} {rest}");
        if permission != "\"no\"" {
            let answer = parse_usage(&reply).unwrap();
            assert_eq!(answer.get("windows"), expected.as_ref());
        }
    }
}
