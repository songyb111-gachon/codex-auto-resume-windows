use car_machine::json::{Value, from_str};
use car_policy::classify::failures::{CodexFailure, classify, classify_typed};

fn category(raw: &str, expected: &str) {
    let info = from_str(raw).unwrap();
    assert_eq!(classify(&info, &Value::Null), expected, "{raw}");
    assert_eq!(
        classify_typed(&CodexFailure::decode(&info, &Value::Null)).as_str(),
        expected,
        "{raw}"
    );
}

#[test]
fn connection_errors_obey_the_rate_limit_switch_and_delay() {
    category(
        r#"{"httpConnectionFailed":{"httpStatusCode":429}}"#,
        "rate_limit_transient",
    );
}

#[test]
fn a_retryable_tag_cannot_override_a_refusal() {
    for status in [400, 401, 403, 422] {
        for tag in ["httpConnectionFailed", "serverOverloaded"] {
            let expected = if [401, 403].contains(&status) {
                "terminal_auth"
            } else {
                "terminal_invalid"
            };
            category(
                &format!(r#"{{"type":"{tag}","httpStatusCode":{status}}}"#),
                expected,
            );
        }
    }
}

#[test]
fn a_usage_limit_waits_for_its_reset_whatever_number_came_with_it() {
    for status in [400, 401, 403, 422, 429, 503] {
        category(
            &format!(r#"{{"usageLimitExceeded":{{"httpStatusCode":{status}}}}}"#),
            "usage_limit",
        );
    }
}

#[test]
fn an_unrelated_count_or_duration_is_not_a_status() {
    for name in ["retryAfterMs", "attempts", "tokensUsed"] {
        category(&format!(r#"{{"{name}":503}}"#), "unknown");
    }
}
