use car_codex::usage::{parse_usage, usage_reply};
use car_machine::hash::{hex, sha256};
use car_machine::json::{Options, Value, from_str, to_string};

const UNKNOWN: &str = r#"{"available":null,"reset_at":null,"limit_type":"unknown","reason":"usage_snapshot_unknown"}"#;

fn check(raw: &Value, expected: Result<&str, &str>) -> Result<String, &'static str> {
    let options = Options::wire().separators(",", ":");
    let live = parse_usage(raw).map(|m| to_string(&Value::Object(m), &options).unwrap());
    let checked = usage_reply(raw)
        .map(|r| to_string(r.answer().unwrap().as_value(), &options).unwrap())
        .map_err(|e| e.class());
    assert_eq!(live.as_deref().map_err(|e| *e), expected, "{raw:?}");
    assert_eq!(checked.as_deref().map_err(|e| *e), expected, "{raw:?}");
    live
}

#[test]
fn permission_answers() {
    let available = r#"{"available":true,"reset_at":null,"limit_type":"exposed_windows","reason":"exposed_windows_available_specific_model_bucket_not_guaranteed","windows":[{"bucket":"legacy","window":"primary","used_percent":50,"window_minutes":null,"reset_at":null}]}"#;
    let spending = r#"{"available":false,"reset_at":null,"limit_type":"spend_or_credits","reason":"account_spend_or_credit_block","windows":[{"bucket":"legacy","window":"primary","used_percent":50,"window_minutes":null,"reset_at":null}]}"#;
    let blocked = r#"{"available":false,"reset_at":null,"limit_type":"unattributed","reason":"server_reports_ordinary_usage_blocked","windows":[{"bucket":"legacy","window":"primary","used_percent":50,"window_minutes":null,"reset_at":null}]}"#;
    for (permission, reached, expected) in [
        ("true", true, available),
        ("false", false, blocked),
        ("null", true, spending),
        ("null", false, available),
        (r#""yes""#, false, UNKNOWN),
        ("0", true, UNKNOWN),
    ] {
        let raw = format!(
            r#"{{"ordinaryUsageAllowed":{permission},"rateLimits":{{"spendControlReached":{reached},"primary":{{"usedPercent":50}}}}}}"#
        );
        let _ = check(&from_str(&raw).unwrap(), Ok(expected));
    }
    let huge = "9".repeat(400);
    let raw = format!(
        r#"{{"ordinaryUsageAllowed":"yes","rateLimits":{{"primary":{{"usedPercent":{huge}}}}}}}"#
    );
    let _ = check(&from_str(&raw).unwrap(), Ok(UNKNOWN));
}

// Model only the combinations emitted below, using the generated tokens before parsing.
type Case<'a> = (&'a str, &'a str, &'a str, &'a str, &'a str);

fn baseline(shape: usize, cases: &[Case<'_>]) -> Result<String, &'static str> {
    match shape {
        2 => return Ok(r#"{"available":null,"reset_at":null,"limit_type":"unknown","reason":"usage_no_exposed_windows","windows":[]}"#.into()),
        0..=4 => return Ok(UNKNOWN.into()),
        _ => {}
    }
    let mut projected = Vec::new();
    let mut kinds = std::collections::BTreeSet::new();
    let (mut spending, mut reported, mut extra_limit) = (false, false, false);
    let mut latest = "1";
    for &(key, used, minutes, reset, extra) in cases {
        if used.len() == 400 {
            return Err("OverflowError");
        }
        if matches!(used, "null" | "false" | "1e999" | "-1")
            || minutes == "false"
            || reset.ends_with("1.5")
        {
            return Ok(UNKNOWN.into());
        }
        let bucket = match key {
            "private" | "unknown" => "other",
            _ => key,
        };
        let at = if reset.ends_with('1') { "1" } else { "null" };
        projected.push(format!(r#"{{"bucket":"{bucket}","window":"primary","used_percent":{used},"window_minutes":{minutes},"reset_at":{at}}}"#));
        if matches!(used, "100" | "100.0" | "101") {
            kinds.insert(format!(
                "{}m",
                if minutes == "null" {
                    "unknown"
                } else {
                    minutes
                }
            ));
            if at == "null" {
                latest = at;
            }
        }
        spending |= extra.contains("spendControlReached");
        reported |= extra.contains("rateLimitReachedType");
        extra_limit |= extra.contains("daily");
    }
    let (available, reset, limit, reason) = if spending {
        (
            false,
            "null",
            "spend_or_credits".to_owned(),
            "account_spend_or_credit_block",
        )
    } else if !kinds.is_empty() {
        (
            false,
            latest,
            kinds.into_iter().collect::<Vec<_>>().join(","),
            "one_or_more_exposed_windows_exhausted_blocking_bucket_not_attributed",
        )
    } else if reported {
        (
            false,
            "null",
            "unattributed".to_owned(),
            "server_reports_rate_limit_reached",
        )
    } else if extra_limit {
        return Ok(UNKNOWN.into());
    } else {
        (
            true,
            "null",
            "exposed_windows".to_owned(),
            "exposed_windows_available_specific_model_bucket_not_guaranteed",
        )
    };
    let windows = projected.join(",");
    Ok(format!(
        r#"{{"available":{available},"reset_at":{reset},"limit_type":"{limit}","reason":"{reason}","windows":[{windows}]}}"#
    ))
}

#[test]
fn generated_replies_keep_the_joined_readers_bytes() {
    let mut bytes = Vec::new();
    let huge = "9".repeat(400);
    let mut state = 17_u32;
    let mut pick = |n: usize| {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (state as usize >> 8) % n
    };
    for i in 0..4096 {
        let mut rows = Vec::new();
        let mut cases: Vec<Case> = Vec::new();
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
            let case = (key, used, duration, reset, extra);
            if let Some(previous) = cases.iter_mut().find(|row| row.0 == key) {
                *previous = case;
            } else {
                cases.push(case);
            }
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
        let expected = baseline(i % 16, &cases);
        let live = check(&raw, expected.as_deref().map_err(|e| *e));
        bytes.extend_from_slice(live.as_deref().unwrap_or_else(|e| *e).as_bytes());
        bytes.push(b'\n');
    }
    assert_eq!(
        hex(&sha256(&bytes)),
        "ee3079ef53d6492c39d3cec37cfa9ad5ee95dba9862a6dd28d288b1e3e4786bd"
    );
}
