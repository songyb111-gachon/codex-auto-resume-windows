//! What the window waits for before it closes. A command that is dropped with its queue has not happened: the message goes
//! out, the recovery goes on, the list is as it was.
use super::Call;

/// Whether closing waits for the answer of `command`: it stops, delays or takes back something, or writes what a person
/// chose. None for what is no action. Every one of [`super::ACTIONS`] is here, with its own answer.
pub(crate) fn waits(command: &str) -> Option<bool> {
    Some(match command {
        "cancel" | "cancel-all" | "cancel-thread" | "enabled" | "interruption-recovery" => true,
        "postpone" | "power-disarm" | "stop-watcher" | "thread-enabled" | "startup" => true,
        // A conversation's own words taken away, a project or a conversation that is left alone, an offered home put off.
        "once-words" | "project-rule" | "thread-tier" | "home-dismiss" => true,
        // Settings and the list of Codex homes, and all of them put back.
        "update" | "defaults" => true,
        // It starts something, tells something, or tidies what is shown.
        "clear-history" | "compat-import" | "demo" | "diagnostics" | "failure-seen" => false,
        "power-arm" | "release-hold" | "rescan" | "reset-budget" | "retry-now" => false,
        "start-watcher" | "unpostpone" => false,
        // The message dialog holds the window itself (Book::writing_draft).
        "conversation-message" => false,
        _ => return None,
    })
}
impl Call {
    /// `edition` is the edition's own word for its commands (WindowPlug::closing). Without one, each of its actions is waited
    /// for: too long a wait is seen, a lost order is not.
    pub(crate) fn outlasts_close(&self, edition: Option<fn(&str) -> bool>) -> bool {
        let edition = match self.mode {
            super::Mode::Edition { action } => {
                action && edition.is_none_or(|waits| waits(&self.command))
            }
            _ => false,
        };
        waits(&self.command).unwrap_or(edition)
    }
}

#[test]
fn every_action_says_whether_closing_waits_for_it() {
    for command in super::ACTIONS {
        assert!(waits(command).is_some(), "{command}");
    }
    assert_eq!(waits("dashboard"), None);
}
