use car_machine::json::{Map, Str, Value};
use car_policy::classify::{failures, ladder};

#[test]
#[ignore = "bug hunt: PROM-1"]
fn an_http_auth_refusal_is_never_a_retryable_connection_failure() {
    // GUIDE 868-872 and STANDARDS A14. Codex can carry the HTTP status inside its variant.
    let mut retryable = Vec::new();
    for status in [401_i64, 403] {
        let mut payload = Map::new();
        payload.insert(Str::from("httpStatusCode"), Value::from(status));
        let mut info = Map::new();
        info.insert(Str::from("httpConnectionFailed"), Value::Object(payload));
        let category = failures::classify(&Value::Object(info), &Value::Null);
        if failures::is_recoverable(category) {
            retryable.push((status, category));
        }
    }
    assert!(retryable.is_empty(), "{retryable:?}");
}

/// PROM-4: standard A22 as the maintainer amended it on 2026-12-22: Custom's waits may be typed, within a fixed range.
#[test]
fn a_typed_custom_wait_is_taken_only_within_its_range() {
    let wait = |field: &str, attempt: i64, word: &str| {
        let mut settings = Map::new();
        settings.insert(Str::from("retry_timing"), Value::from("custom"));
        settings.insert(Str::from(field), Value::from(word));
        ladder::wait_before(
            &Value::Object(settings),
            &Value::from(attempt),
            &Value::from("timeout"),
        )
        .unwrap()
    };
    for (field, attempt, within, outside) in [
        (
            "retry_wait_1",
            1,
            [("s5", 5), ("s17", 17), ("h2", 7200)],
            [("s4", 4), ("s7201", 7201)],
        ),
        (
            "retry_wait_2",
            2,
            [("m15", 900), ("m17", 1020), ("h6", 21600)],
            [("m14", 840), ("m361", 21660)],
        ),
    ] {
        for (word, seconds) in within {
            assert_eq!(wait(field, attempt, word), seconds, "{field} {word}");
        }
        for (word, seconds) in outside {
            assert_ne!(wait(field, attempt, word), seconds, "{field} {word}");
        }
    }
}

#[test]
#[ignore = "bug hunt: PROM-5"]
fn a_structured_retry_after_longer_than_a_day_still_sets_a_floor() {
    let mut payload = Map::new();
    payload.insert(Str::from("retryAfterSeconds"), Value::from(86401_i64));
    let mut info = Map::new();
    info.insert(Str::from("rateLimitExceeded"), Value::Object(payload));
    let info = Value::Object(info);
    let category = failures::classify(&info, &Value::Null);
    assert_eq!(category, "rate_limit_transient");
    assert_eq!(failures::retry_after(&info), Some(86401));
}

/// PROM-6: v0.6.26 took a number of either width, and docs/GUIDE.md says so now.
#[test]
fn a_policy_number_is_taken_in_either_width() {
    use car_policy::settings::managed;

    let mut place = Map::new();
    for name in ["DisableAutoResume", "MaxRecoveryAttempts"] {
        place.insert(
            Str::from(name),
            Value::Array(vec![Value::from(1_i64), Value::from(managed::REG_QWORD)]),
        );
    }
    let policy = managed::parse(&Value::Array(vec![Value::Object(place)]));
    assert_eq!(
        (policy.disable_auto_resume, policy.max_recovery_attempts),
        (true, Some(1))
    );
}
