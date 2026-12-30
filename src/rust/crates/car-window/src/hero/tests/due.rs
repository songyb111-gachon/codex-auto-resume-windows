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
