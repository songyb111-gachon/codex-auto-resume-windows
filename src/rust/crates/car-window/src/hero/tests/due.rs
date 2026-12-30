use super::*;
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
