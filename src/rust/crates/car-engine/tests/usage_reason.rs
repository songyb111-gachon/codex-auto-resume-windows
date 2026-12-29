use car_engine::impossible::usage_reason;
use car_machine::domain::usage::UsageReply;
use car_machine::json::from_str;

#[test]
fn a_timeout_and_a_bad_snapshot_supply_different_warning_evidence() {
    let timeout = from_str(r#"{"account/rateLimits/read":["protocol_timeout",20]}"#).unwrap();
    let request = from_str(r#"{"initialize":["protocol_method_unknown",21],"account/rateLimits/read":["protocol_timeout",20]}"#).unwrap();
    let empty = from_str("{}").unwrap();
    for (raw, expected) in [
        (
            r#"{"available":null,"reset_at":null,"limit_type":"unknown","reason":"usage_probe_unavailable"}"#,
            [
                "usage_probe_broken_start",
                "usage_probe_broken_request",
                "usage_unknown",
            ],
        ),
        (
            r#"{"available":null,"reset_at":null,"limit_type":"unknown","reason":"usage_snapshot_unknown"}"#,
            ["usage_probe_broken_answer"; 3],
        ),
    ] {
        let reply = UsageReply(from_str(raw).unwrap());
        let answer = reply.answer().unwrap();
        for (results, reason) in [&timeout, &request, &empty].into_iter().zip(expected) {
            assert_eq!(usage_reason(&reply.0, results), reason);
            assert_eq!(usage_reason(answer.as_value(), results), reason);
        }
    }
}
