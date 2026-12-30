use car_adv_codex::codex::cloud_usage::{Hold, Reading};
use car_adv_policy::cloud::Scope;
use car_machine::json::{Value, from_slice_bounded};
const AT: i64 = 1_800_000_000;
fn reply(permission: &str, used: u32, spend: bool) -> Value {
    let text = format!(
        r#"{{"ordinaryUsageAllowed":{permission},"rateLimits":{{"spendControlReached":{spend},"rateLimitReachedType":null,"credits":{{"hasCredits":false}},"primary":{{"usedPercent":{used},"windowDurationMins":300,"resetsAt":1800000100}},"secondary":null}}}}"#
    );
    from_slice_bounded(text.as_bytes(), 16).unwrap()
}
#[test]
fn independent_identity_and_explicit_permission() {
    let a = Scope::new("viewer", "workspace").unwrap();
    let b = Scope::new("viewer", "another").unwrap();
    for bad in ["", "kind:apikey", "name@example.com", "two words"] {
        assert!(Scope::new(bad, "workspace").is_none());
    }
    let allowed = reply("true", 20, false);
    for (account, usage) in [
        (None, Some(&a)),
        (Some(&a), None),
        (Some(&b), Some(&a)),
        (Some(&a), Some(&b)),
    ] {
        assert_eq!(
            Reading::read(&a, account, usage, &allowed, AT),
            Err(Hold::Identity)
        );
    }
    let parse = |reply: &Value| Reading::read(&a, Some(&a), Some(&a), reply, AT);
    assert_eq!(parse(&reply("null", 20, false)), Err(Hold::Permission));
    assert_eq!(parse(&reply("true", 20, true)), Err(Hold::Spending));
}
#[test]
fn fresh_return_after_latest_reset_only() {
    let a = Scope::new("viewer", "workspace").unwrap();
    let parse = |reply: &Value, at| Reading::read(&a, Some(&a), Some(&a), reply, at).unwrap();
    let full = from_slice_bounded(
        br#"{"ordinaryUsageAllowed":true,"rateLimits":{"spendControlReached":false,
              "primary":{"usedPercent":100,"resetsAt":1800000100},
              "secondary":{"usedPercent":100,"resetsAt":1800000200}}}"#,
        16,
    )
    .unwrap();
    let blocked = parse(&full, AT);
    let clear = reply("true", 30, false);
    let returned = parse(&clear, AT + 215);
    assert_eq!(returned.returned(&blocked, AT + 245), Err(Hold::Unmeasured));
    assert_eq!(returned.returned(&blocked, AT + 246), Err(Hold::Stale));
    assert_eq!(returned.returned(&blocked, AT + 214), Err(Hold::Stale));
    assert_eq!(
        parse(&clear, AT + 214).returned(&blocked, AT + 215),
        Err(Hold::Reset)
    );
    assert_eq!(
        returned.returned(&parse(&clear, AT), AT + 215),
        Err(Hold::Block)
    );
    assert_eq!(
        parse(&full, AT + 215).returned(&blocked, AT + 215),
        Err(Hold::Permission)
    );
    assert_eq!(
        returned.returned(&parse(&reply("false", 10, false), AT), AT + 215),
        Err(Hold::Reset)
    );
}

#[test]
fn permission_lag_and_code_without_cloud_return_evidence() {
    let a = Scope::new("viewer", "workspace").unwrap();
    let b = Scope::new("viewer", "another").unwrap();
    let before = reply("true", 100, false);
    let after = from_slice_bounded(
        br#"{"ordinaryUsageAllowed":false,"rateLimits":{"spendControlReached":false,
              "rateLimitReachedType":"rate_limit_reached",
              "primary":{"usedPercent":100,"windowDurationMins":10080,"resetsAt":1800000100},
              "secondary":null}}"#,
        16,
    )
    .unwrap();
    let clear = reply("true", 1, false);
    let returned = Reading::read(&a, Some(&a), Some(&a), &clear, AT + 115).unwrap();
    let switched = Reading::read(&b, Some(&b), Some(&b), &clear, AT + 115).unwrap();
    for sample in [before, after] {
        let blocked = Reading::read(&a, Some(&a), Some(&a), &sample, AT).unwrap();
        assert_eq!(switched.returned(&blocked, AT + 115), Err(Hold::Identity));
        assert_eq!(returned.returned(&blocked, AT + 115), Err(Hold::Unmeasured));
    }
}
