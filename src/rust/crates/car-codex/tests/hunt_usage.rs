use car_codex::usage::parse_usage;
use car_machine::json::{Value, from_str};

fn unknown(raw: &str) {
    let reply = from_str(raw).unwrap();
    let usage = parse_usage(&reply).unwrap();
    assert_eq!(usage.get("available"), Some(&Value::Null), "{raw}");
}

#[test]
fn an_unreadable_modern_map_cannot_authorize_the_legacy_window() {
    unknown(r#"{"rateLimitsByLimitId":[],"rateLimits":{"primary":{"usedPercent":20}}}"#);
}

#[test]
fn an_unreadable_limit_flag_cannot_authorize_a_send() {
    unknown(r#"{"rateLimits":{"primary":{"usedPercent":20},"spendControlReached":"true"}}"#);
    unknown(r#"{"rateLimits":{"primary":{"usedPercent":20},"rateLimitReachedType":true}}"#);
}
