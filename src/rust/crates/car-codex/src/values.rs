//! `codex/values.py`: Codex's words and numbers, read the same way everywhere.
//!
//! A status Codex gives, a time it writes, the JSON in a row: each is read through one function here, so two readers
//! cannot disagree about what a value means.

use std::collections::BTreeSet;

use car_machine::compat::loads;
use car_machine::domain::states;
use car_machine::json::{Map, Str, Value};
use car_machine::pyval::{self, Py};

use crate::turn::TurnRow;

pub const MAX_SCAN_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_META_BYTES: usize = 256 * 1024;
pub const MAX_ITEM_BYTES: usize = 1024 * 1024;

/// A person's own conversations in the Codex desktop app (A15), by what Codex records of them (`None` is in it).
pub const OWN_THREAD_SOURCES: [Option<&str>; 3] = [Some("user"), Some("chatgpt_handoff"), None];
/// Codex's own kinds, excluded by P19. Agent-created conversations have a separate opt-in.
pub const INTERNAL_THREAD_SOURCES: [&str; 4] = [
    "subagent",
    "guardian_review",
    "memory_consolidation",
    "agent_created_thread",
];

/// Issue #54: a conversation an agent made becomes the person's own in the turns they start from the input box.
pub const AGENT_CREATED_THREAD: &str = "agent_created_thread";
pub const COMPOSER: &str = "composer";

pub const DESKTOP_ORIGINATORS: [&str; 2] = ["Codex Desktop", "codex_work_desktop"];
/// Issue #37: a conversation started in the Codex CLI's TUI and continued in the Desktop app is the app's.
pub const ADOPTED_ORIGINATORS: [&str; 1] = ["codex-tui"];
/// Issue #66: a conversation a person forked from a `codex exec` run into the Desktop app.
pub const EXEC_FORK_ORIGINATORS: [&str; 1] = ["codex_exec"];
/// The originators confirmed not to be the app's desktop conversations (the closed deny-list of P19).
pub const NOT_DESKTOP_ORIGINATORS: [&str; 2] = ["codex_vscode", AGENT_HOST];
pub const AGENT_HOST: &str = "vscode_agent_host";

/// Codex's own four statuses (`"other"` is ours).
pub const KNOWN_STATUSES: [&str; 4] = ["completed", "failed", "inProgress", "interrupted"];

/// Item types that count as a turn having produced something. Anything Codex adds later does not count until it is
/// added here on purpose. In one order, for a query's parameters (`PROGRESS_KINDS`).
pub const PROGRESS_ITEM_TYPES: [&str; 4] = [
    "agentMessage",
    "commandExecution",
    "fileChange",
    "mcpToolCall",
];

/// `taken_thread_source(value, widened, composed)`: whether a conversation labelled `value` is one this product
/// takes up: a person's own, or - while the plug widens to every desktop conversation (P19) - any label but the
/// internal ones; an agent-made conversation where `composed` or explicitly enabled.
pub fn taken_thread_source(value: &Value, widened: &BTreeSet<String>, composed: bool) -> Py<bool> {
    if pyval::is(value, AGENT_CREATED_THREAD) {
        return Ok(composed || widened.contains("agent_created_threads"));
    }
    // `value in OWN_THREAD_SOURCES` hashes the value: a list or a dict raises.
    pyval::hashable(value)?;
    if matches!(value, Value::Null) || pyval::in_tuple(value, &["user", "chatgpt_handoff"]) {
        return Ok(true);
    }
    Ok(widened.contains("every_desktop")
        && match value {
            Value::Str(text) => {
                let length = text.len();
                0 < length
                    && length <= 64
                    && !text
                        .as_str()
                        .is_some_and(|word| INTERNAL_THREAD_SOURCES.contains(&word))
            }
            _ => false,
        })
}

/// `_turn_status(value)`: None, one of Codex's four, or `"other"`.
pub fn turn_status(value: &Value) -> Py<Option<&'static str>> {
    if matches!(value, Value::Null) {
        return Ok(None);
    }
    pyval::hashable(value)?;
    Ok(Some(
        KNOWN_STATUSES
            .iter()
            .find(|word| pyval::is(value, word))
            .copied()
            .unwrap_or("other"),
    ))
}

/// `epoch(value)`: a plausible time in Codex's window (2000 to 2100), a number and no subclass.
pub fn epoch(value: &Value) -> Py<bool> {
    let (low, high) = states::EPOCH_CODEX;
    states::epoch(value, low, high, false, true)
}

/// `_json(value)`: the JSON a row holds, or None for anything that is not text, is too long (in characters) or is
/// not JSON (or nested too deep to be read).
pub fn json_of(value: &Value) -> Option<Value> {
    let Value::Str(text) = value else {
        return None;
    };
    if text.len() > MAX_ITEM_BYTES {
        return None;
    }
    loads(text.as_str()?).ok()
}

/// `_json(text)` of a text that is plain UTF-8.
pub fn json_text(text: &str) -> Option<Value> {
    if text.len() > MAX_ITEM_BYTES && text.chars().count() > MAX_ITEM_BYTES {
        return None;
    }
    loads(text).ok()
}

pub fn text_value(text: &str) -> Value {
    Value::Str(Str::from(text))
}

/// `normalize(row)`: just the required scalar fields of a turn's row, its raw error text discarded: None for a row
/// that is not one of a turn this product reads. [`crate::turn::TurnRow::read`] by its fields' names.
pub fn normalize(row: &Value) -> Py<Option<Map>> {
    let Value::Object(map) = row else {
        return Ok(None);
    };
    match TurnRow::of_map(map).read() {
        Ok(turn) => Ok(turn.map(|turn| turn.to_map())),
        Err(error) => Err(error.class()),
    }
}

/// `error_shape(row)`: what a failed turn's error says of itself (`failures.shape`), read from its row as
/// `normalize` reads it.
pub fn error_shape(row: &Map) -> Value {
    TurnRow::of_map(row).error_shape()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_created_threads_require_composer_or_explicit_opt_in() {
        let agent = Value::from(AGENT_CREATED_THREAD);
        let default = BTreeSet::new();
        let wide = BTreeSet::from(["every_desktop".to_owned()]);
        let enabled = BTreeSet::from(["agent_created_threads".to_owned()]);
        assert!(!taken_thread_source(&agent, &default, false).unwrap());
        assert!(!taken_thread_source(&agent, &wide, false).unwrap());
        assert!(taken_thread_source(&agent, &default, true).unwrap());
        assert!(taken_thread_source(&agent, &enabled, false).unwrap());
        let both = wide.union(&enabled).cloned().collect();
        assert!(taken_thread_source(&agent, &both, false).unwrap());
        for policy in [&enabled, &both] {
            for label in ["subagent", "guardian_review", "memory_consolidation"] {
                assert!(!taken_thread_source(&Value::from(label), policy, true).unwrap());
            }
        }
    }
}
