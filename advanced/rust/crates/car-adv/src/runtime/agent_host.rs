//! VS Code's Agent Host has its own Codex engine and its own permission profiles.
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::SystemTime;

use car_codex::source::LocalSource;
use car_machine::json::Value;
use car_policy::plug::Alternative;

use super::{Runtime, field, key_of};
use crate::capabilities::Said;
use crate::control::resets::codex_os;

fn text(value: &Value) -> Option<&str> {
    if let Value::Str(s) = value {
        s.as_str()
    } else {
        None
    }
}

pub(super) fn choice(record: &Value) -> String {
    format!("host:{}", crate::engine::goaltry::key_of(&key_of(record)))
}

fn stamp(version: &str) -> i64 {
    if version.is_empty() {
        return 1;
    }
    let bytes = car_machine::hash::sha256(version.as_bytes());
    (i64::from_le_bytes(bytes[..8].try_into().expect("eight bytes")) & (i64::MAX >> 1)) + 2
}

/// What each file said, kept while its size and time stay as they were: a waiting conversation is asked about at every
/// look and at every refresh of the page, and one here is over a gigabyte. A file that could not be read said nothing,
/// and nothing about it is kept: another program letting go of it moves neither its size nor its time (bug hunt ADVE-5).
type Read = HashMap<String, (u64, SystemTime, bool)>;
const READ_FILES: usize = 256;

pub(crate) fn requires_vscode(home: &str, thread: &Value) -> Option<bool> {
    static READ: OnceLock<Mutex<Read>> = OnceLock::new();
    let source = LocalSource::new(codex_os(), home, None).ok()?;
    let path = source.rollout_path(text(thread)?).ok()??;
    let found = std::fs::metadata(&path).ok()?;
    let (size, written) = (found.len(), found.modified().ok()?);
    let read = READ.get_or_init(Mutex::default);
    if let Some((held, at, said)) = read
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&path)
        && (*held, *at) == (size, written)
    {
        return Some(*said);
    }
    let said = car_codex::rollout::requires_vscode(&path)?;
    let mut kept = read.lock().unwrap_or_else(PoisonError::into_inner);
    if kept.len() >= READ_FILES {
        kept.clear();
    }
    kept.insert(path, (size, written, said));
    Some(said)
}

impl Runtime {
    fn host_origin(&self, record: &Value) -> bool {
        let Some(thread) = text(field(record, "thread_id")) else {
            return false;
        };
        let Ok(home) = crate::control::resets::codex_home(self) else {
            return false;
        };
        LocalSource::new(codex_os(), &home, None)
            .ok()
            .and_then(|source| source.rollout_path(thread).ok().flatten())
            .and_then(|path| car_codex::rollout::session_meta(&path).ok().flatten())
            .is_some_and(|meta| {
                meta.get("originator").and_then(text) == Some(car_codex::values::AGENT_HOST)
            })
    }

    pub(super) fn route_allowed(&self, record: &Value, answer: &Said) -> bool {
        if matches!(answer, Said::Route(_)) {
            let restricted = crate::control::resets::codex_home(self)
                .ok()
                .and_then(|home| requires_vscode(&home, field(record, "thread_id")));
            return restricted != Some(true);
        }
        if !answer.is(Alternative::ToSession) {
            return true;
        }
        let sdk = text(field(record, "agent_host_version"));
        if sdk.is_none() && !self.host_origin(record) {
            return true;
        }
        self.state
            .host_attempt(&choice(record), stamp(sdk.unwrap_or_default()))
            .unwrap_or(false)
    }

    pub(super) fn agent_host_missed(&self, record: &Value) -> bool {
        self.state.host_end(&choice(record), true).unwrap_or(false) || self.host_origin(record)
    }
}
