//! What Codex's databases answered, one type for each question. `to_map` writes an answer for the callers that read it
//! by its fields' names, and is the one place those names are written.

use super::*;
use crate::turn::{Status, TurnRow};

fn flag(found: Option<bool>) -> Value {
    found.map_or(Value::Null, Value::Bool)
}

fn number(found: Option<i64>) -> Value {
    found.map_or(Value::Null, Value::from)
}

fn words(found: Option<&str>) -> Value {
    found.map_or(Value::Null, Value::from)
}

impl Error {
    /// A database or a file that could not be read, where the question then has no answer instead of an error.
    pub(crate) fn is_unread(&self) -> bool {
        matches!(
            self,
            Error::Source(_) | Error::Sqlite | Error::Os | Error::Python("ValueError")
        )
    }
}

/// `found`, or none where it could not be read. Any other error stays one.
pub(super) fn unless_unread<T>(found: Result<T>) -> Result<Option<T>> {
    match found {
        Err(error) if error.is_unread() => Ok(None),
        other => other.map(Some),
    }
}

/// How far Codex's history tables have followed a conversation's file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CaughtUp {
    /// Whether the history keeps an offset at all. None where that cannot be told.
    pub table: Option<bool>,
    /// None where it cannot be told, which holds a send as false does.
    pub fresh: Option<bool>,
}

impl CaughtUp {
    pub fn to_map(&self) -> Map {
        obj(vec![
            ("table", flag(self.table)),
            ("fresh", flag(self.fresh)),
        ])
    }
}

/// Whether anything may still run in a Codex home. None in each is "cannot be told".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Activity {
    pub history: Option<bool>,
    pub running: Option<i64>,
    pub queued: Option<i64>,
}

impl Activity {
    pub fn to_map(&self) -> Map {
        obj(vec![
            ("history", flag(self.history)),
            ("running", number(self.running)),
            ("queued", number(self.queued)),
        ])
    }
}

/// What happened after a turn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub later_turn: bool,
    pub later_completed: bool,
    pub assistant_reply: bool,
}

impl Progress {
    pub fn to_map(&self) -> Map {
        obj(vec![
            ("later_turn", Value::Bool(self.later_turn)),
            ("later_completed", Value::Bool(self.later_completed)),
            ("assistant_reply", Value::Bool(self.assistant_reply)),
        ])
    }
}

/// What happened in one turn.
#[derive(Clone, Debug, PartialEq)]
pub struct Observation {
    /// As it was stored, at its place in a split conversation.
    pub ordinal: Value,
    pub status: Option<Status>,
    /// None while it runs, and for a value that is no time.
    pub completed: Option<Number>,
    pub progress: bool,
    pub foreign_messages: i64,
    pub branded_messages: bool,
    pub progress_before_foreign: bool,
    pub later_terminal: bool,
    pub later_started: bool,
    pub compaction_only: bool,
}

impl Observation {
    /// None is a turn the history does not hold.
    pub fn to_map(found: Option<&Observation>) -> Map {
        let Some(turn) = found else {
            return obj(vec![("found", Value::Bool(false))]);
        };
        obj(vec![
            ("found", Value::Bool(true)),
            ("ordinal", turn.ordinal.clone()),
            ("status", Status::value(turn.status)),
            (
                "completed_at",
                turn.completed.as_ref().map_or(Value::Null, Number::encode),
            ),
            ("progress", Value::Bool(turn.progress)),
            ("foreign_user_messages", Value::from(turn.foreign_messages)),
            (
                "branded_user_messages",
                Value::from(i64::from(turn.branded_messages)),
            ),
            (
                "progress_before_foreign",
                Value::Bool(turn.progress_before_foreign),
            ),
            ("later_terminal", Value::Bool(turn.later_terminal)),
            ("later_started", Value::Bool(turn.later_started)),
            ("compaction_only", Value::Bool(turn.compaction_only)),
        ])
    }
}

/// A turn that runs on and recorded nothing new for the time asked about.
#[derive(Clone, Debug, PartialEq)]
pub struct Stalled {
    pub thread: String,
    pub turn: String,
    pub moved: Number,
}

impl Stalled {
    pub fn to_map(&self) -> Map {
        obj(vec![
            ("thread_id", Value::from(self.thread.as_str())),
            ("turn_id", Value::from(self.turn.as_str())),
            ("moved_at", self.moved.encode()),
        ])
    }
}

/// How many copies of our proof the history and the queue hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Copies {
    pub history: Option<i64>,
    pub queue: Option<i64>,
}

impl Copies {
    pub fn to_map(&self) -> Map {
        obj(vec![
            ("history", number(self.history)),
            ("queue", number(self.queue)),
        ])
    }
}

/// One of our own queued messages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Queued {
    pub id: String,
    pub client: Option<String>,
    /// Read the second way: it can be followed, and never deletes anything.
    pub read_only: bool,
    /// The digest of its one text, where it was asked for: none for a message that is not one text.
    pub words: Option<Option<String>>,
}

impl Queued {
    pub fn to_map(&self) -> Map {
        let mut found = obj(vec![
            ("id", Value::from(self.id.as_str())),
            ("client_id", words(self.client.as_deref())),
        ]);
        if self.read_only {
            found.insert(Str::lit("read_only"), Value::Bool(true));
        }
        if let Some(digest) = &self.words {
            found.insert(Str::lit("words_hash"), words(digest.as_deref()));
        }
        found
    }
}

/// Whether a queued message is there still, and still ours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QueuePlace {
    pub exists: bool,
    pub has_marker: bool,
    pub read_only: bool,
}

impl QueuePlace {
    pub fn to_map(&self) -> Map {
        let mut found = obj(vec![
            ("exists", Value::Bool(self.exists)),
            ("has_marker", Value::Bool(self.has_marker)),
        ]);
        if self.read_only {
            found.insert(Str::lit("read_only"), Value::Bool(true));
        }
        found
    }
}

/// The labels a person knows a conversation by.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Labels {
    pub name: Option<String>,
    pub project: Option<String>,
    pub folder: Option<String>,
}

impl Labels {
    pub fn to_map(&self) -> Map {
        obj(vec![
            ("name", words(self.name.as_deref())),
            ("project", words(self.project.as_deref())),
            ("cwd_basename", words(self.folder.as_deref())),
        ])
    }
}

/// What the two guards of a recovery read of a conversation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TaskFacts {
    pub print: Option<String>,
    pub tokens: Option<i64>,
}

impl TaskFacts {
    pub fn to_map(&self) -> Map {
        obj(vec![
            ("print", words(self.print.as_deref())),
            ("tokens", number(self.tokens)),
        ])
    }
}

/// What the minute check found beside the reason a turn was passed over for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Changed {
    /// The change is known to be one. Not known still needs proof from this home's own records.
    pub known: bool,
    /// Other conversations moved on since.
    pub outdated: bool,
}

/// One turn that is not brought, and why. Its ids stay as they were stored.
#[derive(Clone, Debug, PartialEq)]
pub struct Passed {
    /// The conversation it belongs to, else the id it is recorded under.
    pub thread: Value,
    pub turn: Value,
    /// The id it is recorded under, where that is another.
    pub turns: Option<Value>,
    pub status: Option<Status>,
    pub category: Option<&'static str>,
    pub completed: Option<Number>,
    /// None where it would be brought, or is no failure.
    pub why: Option<Why>,
    pub(crate) changed: Option<Changed>,
}

impl Passed {
    pub fn to_map(&self) -> Map {
        let why = self.why.as_ref();
        let mut found = obj(vec![
            ("thread_id", self.thread.clone()),
            ("turn_id", self.turn.clone()),
            ("turns_id", self.turns.clone().unwrap_or(Value::Null)),
            ("status", Status::value(self.status)),
            ("category", words(self.category)),
            (
                "completed_at",
                self.completed.as_ref().map_or(Value::Null, Number::encode),
            ),
            ("reason", words(why.map(|each| each.reason))),
            ("kind", words(why.and_then(|each| each.kind.as_deref()))),
        ]);
        if let Some(changed) = self.changed {
            found.insert(Str::lit("changed_history"), Value::Bool(changed.known));
            if changed.outdated {
                found.insert(Str::lit("history_outdated"), Value::Bool(true));
            }
        }
        found
    }
}

/// What a look over a home's turns did not bring.
#[derive(Clone, Debug, PartialEq)]
pub struct PassedOver {
    /// How many failed latest turns the window held.
    pub seen: i64,
    pub passed: Vec<Passed>,
    /// How many conversations past the newest asked for were left out.
    pub more: usize,
    /// How many the time did not reach.
    pub unchecked: i64,
}

impl PassedOver {
    pub fn to_map(&self) -> Map {
        let passed = self.passed.iter().map(|each| Value::Object(each.to_map()));
        obj(vec![
            ("seen", Value::from(self.seen)),
            ("passed", Value::Array(passed.collect())),
            ("more", Value::from(self.more as i64)),
            ("unchecked", Value::from(self.unchecked)),
        ])
    }
}

/// A conversation's latest turn. Read the second way, its place is not Codex's own and is not told.
#[derive(Clone, Debug, PartialEq)]
pub struct Latest {
    pub turn: Turn,
    pub provisional: bool,
}

impl Latest {
    /// Read the status and the times whether or not the place is a number of Codex's.
    pub(super) fn of(row: TurnRow, provisional: bool) -> Result<Option<Latest>> {
        let row = if provisional { row.unplaced() } else { row };
        Ok(row.read()?.map(|turn| Latest { turn, provisional }))
    }

    pub fn to_map(&self) -> Map {
        let mut found = self.turn.to_map();
        if self.provisional {
            found.insert(Str::lit("ordinal"), Value::Null);
        }
        found
    }
}
