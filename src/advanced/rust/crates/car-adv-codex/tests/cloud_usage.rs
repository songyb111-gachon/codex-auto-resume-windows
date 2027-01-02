use car_adv_codex::codex::cloud_usage::{Hold, Reading, observe, scopes};
use car_adv_codex::codex::protocol::methods_for_capability;
use car_adv_policy::cloud::{ID, Scope};
use car_adv_policy::cloud_time::{Owner, Usage};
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

#[test]
fn one_reply_is_open_closed_or_paid_without_any_announced_reset() {
    use Usage::{Closed, Open, Paid};
    let a = Scope::new("viewer", "workspace").unwrap();
    let owner = Owner::new(&a, "home").unwrap();
    let parse = |text: &str| {
        let reply = from_slice_bounded(text.as_bytes(), 16).unwrap();
        observe(&owner, Some(&a), Some(&a), &reply, AT)
    };
    let bucket = |used: &str, more: &str| {
        format!(
            r#"{{"spendControlReached":false,"rateLimitReachedType":null,"credits":{{"hasCredits":false}},"primary":{{"usedPercent":{used}}},"secondary":null{more}}}"#
        )
    };
    let one = |allowed: &str, bucket: &str| {
        format!(r#"{{"ordinaryUsageAllowed":{allowed},"rateLimits":{bucket}}}"#)
    };
    let many = |codex: &str, other: &str, older: &str| {
        format!(
            r#"{{"ordinaryUsageAllowed":true,"rateLimitsByLimitId":{{"codex":{codex},"model":{other}}},"rateLimits":{older}}}"#
        )
    };
    let second =
        bucket("3", "").replace(r#""secondary":null"#, r#""secondary":{"usedPercent":96.5}"#);
    let with = |from: &str, to: &str| bucket("20", "").replace(from, to);
    for (reply, usage, percent) in [
        (one("true", &bucket("20", "")), Open, Some(20.0)),
        (one("true", &second), Open, Some(96.5)),
        // The permission came late: 100 was seen beside a yes.
        (one("true", &bucket("100", "")), Closed, Some(100.0)),
        (one("null", &bucket("100", "")), Closed, Some(100.0)),
        (one("false", &bucket("20", "")), Closed, Some(20.0)),
        (
            one("false", &with(r#"{"usedPercent":20}"#, "null")),
            Closed,
            None,
        ),
        // Another bucket neither closes nor counts.
        (
            many(&bucket("20", ""), &bucket("100", ""), "null"),
            Open,
            Some(20.0),
        ),
        (
            many(&bucket("20", ""), &bucket("1", ""), &bucket("100", "")),
            Closed,
            Some(100.0),
        ),
        // Credits or a spending limit do, in any.
        (one("true", &with("false}", "true}")), Paid, Some(20.0)),
        (
            one("true", &with("false}", r#"false,"unlimited":true}"#)),
            Paid,
            Some(20.0),
        ),
        (
            many(&bucket("100", ""), &with("false}", "true}"), "null"),
            Paid,
            Some(100.0),
        ),
        (
            one("false", &with("Reached\":false", "Reached\":true")),
            Paid,
            Some(20.0),
        ),
        (
            one(
                "true",
                &with(
                    "Type\":null",
                    "Type\":\"workspace_member_usage_limit_reached\"",
                ),
            ),
            Paid,
            Some(20.0),
        ),
    ] {
        let seen = parse(&reply).unwrap();
        assert_eq!(
            (seen.reading.usage, seen.percent),
            (usage, percent),
            "{reply}"
        );
        assert_eq!((seen.reading.at, &seen.reading.owner), (AT, &owner));
    }
    let reached = with("Type\":null", "Type\":\"rate_limit_reached\"");
    for (reply, hold) in [
        ("{}".to_owned(), Hold::Credits),
        (
            one("true", &with(r#"{"hasCredits":false}"#, "null")),
            Hold::Credits,
        ),
        (one("null", &bucket("20", "")), Hold::Permission),
        (one("true", &reached), Hold::Permission),
        (one("1", &bucket("20", "")), Hold::Malformed),
        (one("true", &bucket("-1", "")), Hold::Malformed),
        (one("true", &bucket("\"20\"", "")), Hold::Malformed),
        (
            one("true", &with("Type\":null", "Type\":\"new\"")),
            Hold::Malformed,
        ),
        (one("true", "{}"), Hold::Malformed),
    ] {
        assert_eq!(parse(&reply), Err(hold), "{reply}");
    }
    assert_eq!(
        parse(&many(&reached, &bucket("1", ""), "null")),
        Err(Hold::Permission)
    );
    assert!(parse(&many(&bucket("20", ""), &reached, "null")).is_ok());
    let b = Scope::new("viewer", "another").unwrap();
    let clear = reply("true", 20, false);
    for (account, usage) in [(None, Some(&a)), (Some(&a), None), (Some(&b), Some(&b))] {
        assert_eq!(
            observe(&owner, account, usage, &clear, AT),
            Err(Hold::Identity)
        );
    }
    assert_eq!(
        observe(&owner, Some(&a), Some(&a), &clear, 0),
        Err(Hold::Stale)
    );
}

#[test]
fn an_owner_is_only_who_both_replies_name() {
    let read = |text: &str| car_machine::compat::loads(text).unwrap();
    let account = r#"{"account":{"email":"a@b.c"},"userId":"viewer","workspaceRouting":{"chatgptAccountId":"workspace"}}"#;
    let usage = r#"{"accountId":"workspace"}"#;
    let whole = || Scope::new("viewer", "workspace");
    assert_eq!(scopes(&read(account), &read(usage)), (whole(), whole()));
    let named = |account: &str, usage: &str| {
        let (signed_in, metered) = scopes(&read(account), &read(usage));
        (signed_in.is_some(), metered.is_some())
    };
    assert_eq!(named(account, "{}"), (true, false));
    assert_eq!(named(account, r#"{"accountId":null}"#), (true, false));
    assert_eq!(
        named(r#"{"userId":"viewer","workspaceRouting":null}"#, usage),
        (false, true)
    );
    let nobody =
        r#"{"account":{"email":"a@b.c"},"workspaceRouting":{"chatgptAccountId":"workspace"}}"#;
    assert_eq!(named(nobody, usage), (false, false));
    let (one, other) = scopes(&read(account), &read(r#"{"accountId":"another"}"#));
    assert!(one != other);
}

#[test]
fn it_asks_who_is_signed_in_and_what_is_left_and_nothing_else() {
    let asked: Vec<_> = methods_for_capability(ID).into_iter().collect();
    let two = ["account/rateLimits/read", "account/read"];
    assert_eq!(asked, [&two[..], &["initialize", "initialized"]].concat());
}
