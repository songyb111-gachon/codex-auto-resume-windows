//! Which of the edition's commands the window waits for before it closes. One that is dropped with its queue has not happened:
//! the message goes out, the capability stays on.

/// Whether closing waits for the answer of the action `command`; None for what the edition does not know as one.
fn known(command: &str) -> Option<bool> {
    Some(match command {
        // It stops, delays or takes back something, or changes what the edition may do on its own.
        "advanced-account-restart"
        | "advanced-accounts-delete"
        | "advanced-api-token-new"
        | "advanced-ceiling"
        | "advanced-chat-cancel"
        | "advanced-courier-forget"
        | "advanced-disarm"
        | "advanced-disarm-all"
        | "advanced-fleet-save"
        | "advanced-headless-stop"
        | "advanced-keep-going-stop"
        | "advanced-keep-on"
        | "advanced-option"
        | "advanced-prompt-cancel"
        | "advanced-prompt-edit"
        | "advanced-python-back"
        | "advanced-reset-cancel"
        | "advanced-rule-add"
        | "advanced-rule-remove" => true,
        // It starts or tells something, or tidies what is shown.
        "advanced-account-switch"
        | "advanced-accounts-add"
        | "advanced-accounts-read"
        | "advanced-accounts-save"
        | "advanced-accounts-switch"
        | "advanced-analytics-csv"
        | "advanced-api"
        | "advanced-arm"
        | "advanced-chat-send"
        | "advanced-courier-save"
        | "advanced-courier-test"
        | "advanced-credit-now"
        | "advanced-keep-going-set"
        | "advanced-power-tasks-arm"
        | "advanced-prompt-add"
        | "advanced-prompt-go-on"
        | "advanced-prompts-clear-done"
        | "advanced-python-check"
        | "advanced-python-use"
        | "advanced-remote-pair-start"
        | "advanced-report-build"
        | "advanced-report-check"
        | "advanced-report-save"
        | "advanced-report-send"
        | "advanced-reset-add"
        | "advanced-reset-go-on"
        | "advanced-send-now"
        | "advanced-steer"
        | "advanced-wording"
        | "measure"
        | "measure-verdict" => false,
        _ => return None,
    })
}
/// For an action alone. One nobody has put in the list is waited for: too long a wait is seen, a lost order is not.
pub fn waits(command: &str) -> bool {
    known(command).unwrap_or(true)
}

#[test]
fn every_command_of_the_edition_is_a_read_or_says_whether_closing_waits() {
    const READS: &[&str] = &[
        "advanced-account",
        "advanced-accounts",
        "advanced-analytics",
        "advanced-chat-read",
        "advanced-conversations",
        "advanced-courier",
        "advanced-early-check",
        "advanced-feed-refresh",
        "advanced-fleet",
        "advanced-keep-going",
        "advanced-list",
        "advanced-power-tasks",
        "advanced-prompt-follow",
        "advanced-prompts",
        "advanced-python",
        "advanced-remote-pair-state",
        "advanced-report-job",
        "advanced-resets",
        "advanced-rules",
        "advanced-samples",
        "advanced-statement",
        "advanced-watch-log",
        "advanced-wordings",
        "advanced-words",
    ];
    let source = include_str!("../../car-adv-machine/src/vocabulary_gen.rs");
    let line = source
        .lines()
        .find(|line| line.trim_start().starts_with("(\"BridgeCommand\""))
        .unwrap();
    let commands: Vec<_> = line.split('"').skip(3).step_by(2).collect();
    assert!(commands.len() > 60, "{commands:?}");
    for command in &commands {
        assert_ne!(
            known(command).is_some(),
            READS.contains(command),
            "{command}"
        );
    }
    assert!(READS.iter().all(|command| commands.contains(command)));
}
