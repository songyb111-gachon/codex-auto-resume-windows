use super::*;
#[test]
fn all_wait_is_attention_with_a_reason_even_without_pending_rows() {
    let h = show(
        r#"{"watcher_running":true,"enabled":true,"watcher":{"self_check":{"all_wait":{"cause":"history_unreadable","count":0,"since":40}}}}"#,
        "[]",
        false,
    );
    assert_eq!(h.light, State::Attention);
    assert!(h.headline.contains(&word("en", "activity.attention")));
    assert!(
        h.detail
            .contains(&word("en", "selfcheck.history_unreadable"))
    );
}

#[test]
fn only_the_default_home_is_missing_its_engine() {
    let normal = show(r#"{"watcher_running":true,"enabled":true}"#, "[]", false);
    assert_eq!(normal.headline, word("en", "status.watching"));
    for check in [
        r#"{"blocked":"detection_blocked:engine_missing"}"#,
        r#"{"all_wait":{"cause":"engine_missing","count":0,"since":1}}"#,
    ] {
        let status = format!(
            r#"{{"watcher_running":true,"enabled":true,"watcher":{{"self_check":{check}}}}}"#
        );
        let h = show(&status, "[]", false);
        assert_eq!(h.light, State::Attention);
        assert!(
            h.headline.contains(&word("en", "activity.attention")),
            "default home headline"
        );
        assert!(h.detail.contains(&word("en", "check.home_default")));
        assert!(!h.detail.contains("nothing can be recovered"));
    }
}

#[test]
fn due_message_counts_without_calling_it_a_recovery() {
    for n in [0, 2] {
        let h = show(
            &format!(
                r#"{{"watcher_running":true,"enabled":true,"pending":{n},"advanced":{{"due_prompts":1}}}}"#
            ),
            "[]",
            false,
        );
        assert!(
            h.detail.contains(&format!("{} waiting", n + 1)),
            "{}",
            h.detail
        );
        assert_eq!(h.light, State::Waiting);
    }
}

#[test]
fn a_running_recovery_is_not_among_what_waits() {
    for (codes, waiting) in [
        (r#"{"turn_running":1}"#, 1),
        (r#"{"turn_running":1,"waiting_usage":2,"submitted":1}"#, 3),
        ("{}", 1),
    ] {
        let h = show(
            &format!(
                r#"{{"watcher_running":true,"enabled":true,"pending":4,"codes":{codes},"advanced":{{"due_prompts":1}}}}"#
            ),
            "[]",
            false,
        );
        let said = h.detail.rsplit("   ").next().unwrap();
        assert_eq!(said, format!("{waiting} waiting"), "{codes}");
        let running = codes.contains("running");
        assert_eq!(h.light == State::Recovering, running, "{codes}");
    }
}

#[test]
fn the_taskbar_says_waiting_for_a_due_message_alone() {
    for (enabled, codes, messages, want) in [
        (true, "{}", 0, State::Monitoring),
        (true, "{}", 1, State::Waiting),
        (true, r#"{"turn_running":1}"#, 1, State::Recovering),
        (false, "{}", 1, State::Paused),
    ] {
        let mut d = Data::new();
        let text = format!(
            r#"{{"ok":true,"status":{{"watcher_running":true,"enabled":{enabled},"codes":{codes},"advanced":{{"due_prompts":{messages}}}}},"pending_error":"unavailable","history":[],"week":{{}}}}"#
        );
        d.complete(
            Read::Dashboard,
            Ok(Reply::read(json::from_str(&text).unwrap()).unwrap()),
            0,
        );
        assert_eq!(taskbar(&d, 100.), want, "{codes} {messages}");
    }
}
