use car_codex::usage::{parse_usage, usage_reply};
use car_machine::hash::{hex, sha256};
use car_machine::json::{Options, Value, from_str, to_string};

#[test]
fn generated_replies_keep_the_joined_readers_bytes() {
    let mut bytes = Vec::new();
    let options = Options::wire().separators(",", ":");
    let huge = "9".repeat(400);
    let mut state = 17_u32;
    let mut pick = |n: usize| {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (state as usize >> 8) % n
    };
    for i in 0..4096 {
        let mut rows = Vec::new();
        for _ in 0..=pick(5) {
            let key = ["codex", "premium", "private", "unknown", "legacy"][pick(5)];
            let used = [
                "1", "100", "100.0", "-0.0", "12.5", "null", "false", "1e999", &huge, "-1", "101",
            ][pick(11)];
            let duration = ["1", "300", "10080", "null", "false", "18446744073709551616"][pick(6)];
            let reset = [
                "",
                r#","resetsAt":null"#,
                r#","resetsAt":1"#,
                r#","resetsAt":1.5"#,
            ][pick(4)];
            let extra = [
                "",
                r#","secondary":null"#,
                r#","spendControlReached":true"#,
                r#","rateLimitReachedType":"rate_limit_reached""#,
                r#","daily":{"usedPercent":100}"#,
            ][pick(5)];
            rows.push(format!(r#""{key}":{{"primary":{{"usedPercent":0,"usedPercent":{used},"windowDurationMins":{duration}{reset}}}{extra}}}"#));
        }
        let rows = rows.join(",");
        let input = match i % 16 {
            0 => "null".into(),
            1 => "{}".into(),
            2 => r#"{"rateLimitsByLimitId":null,"rateLimits":{"primary":null,"secondary":null}}"#
                .into(),
            3 => r#"{"rateLimitsByLimitId":[],"rateLimits":{"primary":{"usedPercent":1}}}"#.into(),
            4 => format!(r#"{{"rateLimits":{{{rows}}}}}"#),
            _ => format!(r#"{{"rateLimitsByLimitId":{{{rows}}}}}"#),
        };
        let raw = from_str(&input).unwrap();
        let live = parse_usage(&raw).map(|m| to_string(&Value::Object(m), &options).unwrap());
        let checked = usage_reply(&raw)
            .map(|r| to_string(r.answer().unwrap().as_value(), &options).unwrap())
            .map_err(|e| e.class());
        assert_eq!(live, checked, "{input}");
        bytes.extend_from_slice(live.as_deref().unwrap_or_else(|e| *e).as_bytes());
        bytes.push(b'\n');
    }
    assert_eq!(
        hex(&sha256(&bytes)),
        "ee3079ef53d6492c39d3cec37cfa9ad5ee95dba9862a6dd28d288b1e3e4786bd"
    );
}
