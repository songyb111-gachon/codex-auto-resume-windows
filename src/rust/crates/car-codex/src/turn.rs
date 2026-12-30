//! One turn as Codex's history holds it, and what is read out of it.
//!
//! [`TurnRow`] keeps the values as they were stored. Nothing of it is refused before a reader asks for it, so an odd
//! value fails the question it matters to and no other. [`Turn`] is a row that passed every check, [`Failure`] one of a
//! failed turn that is taken up. `to_map` writes each for the callers that read the fields by name.

use std::collections::BTreeSet;

use car_machine::domain::ids;
use car_machine::json::{Int, Map, NULL, Str, Value};
use car_machine::lax::{Decode, Number};
use car_machine::pyval;
use car_policy::classify::failures;

use crate::errors::Result;
use crate::sql::Row;
use crate::values::{KNOWN_STATUSES, epoch, json_of, turn_status};

/// A turn's status: Codex's own four, and any other word it may write one day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Completed,
    Failed,
    InProgress,
    Interrupted,
    Other,
}

impl Status {
    const KNOWN: [Status; 4] = [
        Status::Completed,
        Status::Failed,
        Status::InProgress,
        Status::Interrupted,
    ];

    pub const fn word(self) -> &'static str {
        match self {
            Status::Completed => KNOWN_STATUSES[0],
            Status::Failed => KNOWN_STATUSES[1],
            Status::InProgress => KNOWN_STATUSES[2],
            Status::Interrupted => KNOWN_STATUSES[3],
            Status::Other => "other",
        }
    }

    fn known(value: &Value) -> Option<Status> {
        Status::KNOWN
            .into_iter()
            .find(|status| pyval::is(value, status.word()))
    }

    /// The status a column holds: none for NULL, and [`Status::Other`] for a value that is no status of Codex's (a BLOB
    /// among them).
    pub fn stored(value: &Value) -> Result<Option<Status>> {
        if car_machine::pybytes::blob_bytes(value).is_some() {
            return Ok(Some(Status::Other));
        }
        Ok(turn_status(value)?.map(|_| Status::known(value).unwrap_or(Status::Other)))
    }

    pub(crate) fn value(found: Option<Status>) -> Value {
        found.map_or(Value::Null, |status| Value::lit(status.word()))
    }
}

/// Where a row keeps its error.
#[derive(Clone, Debug)]
enum Recorded {
    /// The text of `error_json`, or whatever else that column holds.
    Json(Value),
    /// The error's two parts beside each other, where a row has no `error_json`.
    Parts { info: Value, message: Value },
}

/// What was decided the first time, where the row was read once already.
#[derive(Clone, Debug)]
struct Decided {
    category: Value,
    retry_after: Value,
}

/// A turn's fields as they were stored.
#[derive(Clone, Debug)]
pub struct TurnRow {
    thread: Value,
    turn: Value,
    status: Value,
    started: Value,
    completed: Value,
    ordinal: Value,
    error: Recorded,
    decided: Option<Decided>,
}

impl TurnRow {
    /// A row handed over by name. Extra fields are ignored and a field that is not there is null.
    pub fn of_map(map: &Map) -> TurnRow {
        let field = |key: &str| map.get(key).cloned().unwrap_or(Value::Null);
        let either = |first: &str, second: &str| match map.get(first) {
            Some(found) => found.clone(),
            None => field(second),
        };
        TurnRow {
            thread: field("thread_id"),
            turn: field("turn_id"),
            status: field("status"),
            started: field("started_at"),
            completed: field("completed_at"),
            ordinal: either("ordinal", "rollout_ordinal"),
            error: match map.get("error_json") {
                Some(raw) => Recorded::Json(raw.clone()),
                None => Recorded::Parts {
                    info: either("error_info", "codexErrorInfo"),
                    message: field("message"),
                },
            },
            decided: map.get("category").map(|category| Decided {
                category: category.clone(),
                retry_after: field("retry_after"),
            }),
        }
    }

    /// A row of `thread_turns`.
    pub(crate) fn of_row(row: &Row) -> TurnRow {
        TurnRow {
            thread: row.value("thread_id"),
            turn: row.value("turn_id"),
            status: row.value("status"),
            started: row.value("started_at"),
            completed: row.value("completed_at"),
            ordinal: row.value("rollout_ordinal"),
            error: Recorded::Json(row.value("error_json")),
            decided: None,
        }
    }

    /// The same turn as its conversation's: under `owner`'s id, at its place in a split one (`rollout::placed`).
    pub(crate) fn placed(mut self, owner: Value, index: usize) -> TurnRow {
        self.ordinal = crate::rollout::place(&self.ordinal, index);
        self.under(owner)
    }

    /// The same turn under its conversation's id, where its place was not moved.
    pub(crate) fn under(mut self, owner: Value) -> TurnRow {
        self.thread = owner;
        self
    }

    /// The same turn with no place of its own: read as the first, for the rest of its fields.
    pub(crate) fn unplaced(mut self) -> TurnRow {
        self.ordinal = Value::from(0);
        self
    }

    /// The turn, or none where the row is not one this product reads. Its error is classified here and then dropped:
    /// no word of it goes further.
    pub fn read(&self) -> Result<Option<Turn>> {
        let (Value::Str(thread), Value::Str(turn)) = (&self.thread, &self.turn) else {
            return Ok(None);
        };
        if !ids::is_uuid(&self.thread) || !ids::is_uuid(&self.turn) {
            return Ok(None);
        }
        let (Some(status), Value::Int(ordinal)) = (Status::known(&self.status), &self.ordinal)
        else {
            return Ok(None);
        };
        if pyval::less(&self.ordinal, &Value::from(0))? {
            return Ok(None);
        }
        let open = matches!(self.completed, Value::Null);
        if !epoch(&self.started)? || (!open && !epoch(&self.completed)?) {
            return Ok(None);
        }
        if !open && pyval::less(&self.completed, &self.started)? {
            return Ok(None);
        }
        let (category, wait) = match &self.decided {
            // Read once already: the decision stands, as the fields it came from are gone.
            Some(held) => {
                pyval::hashable(&held.category)?;
                (
                    category_of(&held.category),
                    failures::wait_seconds(&held.retry_after),
                )
            }
            None if status == Status::Failed => {
                let (info, message) = self.error.parts();
                (
                    Some(failures::classify(&info, &message)),
                    failures::retry_after(&info),
                )
            }
            None => (None, None),
        };
        let (Some(thread), Some(turn), Some(started)) = (
            thread.as_str(),
            turn.as_str(),
            Number::decode(&self.started),
        ) else {
            return Ok(None);
        };
        Ok(Some(Turn {
            thread: thread.to_owned(),
            turn: turn.to_owned(),
            status,
            started,
            completed: Number::decode(&self.completed),
            ordinal: ordinal.clone(),
            category,
            // A named wait is kept for a temporary failure alone.
            retry_after: wait
                .filter(|_| category.is_some_and(|word| failures::TRANSIENT.contains(&word))),
        }))
    }

    /// What the error says of itself: Codex's code, a status, a form, whether there is a message, never the message.
    /// An error that is there and is no JSON object is unrecognised.
    pub fn error_shape(&self) -> Value {
        if let Recorded::Json(raw) = &self.error
            && !matches!(raw, Value::Null)
            && !matches!(json_of(raw), Some(Value::Object(_)))
        {
            return failures::shape(&Value::Bool(false), &NULL);
        }
        let (info, message) = self.error.parts();
        failures::shape(&info, &message)
    }
}

impl Recorded {
    fn parts(&self) -> (Value, Value) {
        match self {
            Recorded::Json(raw) => match json_of(raw).map(Value::into_object) {
                Some(Ok(mut error)) => {
                    let mut take = |key: &str| error.shift_remove(key).unwrap_or(Value::Null);
                    (take("codexErrorInfo"), take("message"))
                }
                _ => (Value::Null, Value::Null),
            },
            Recorded::Parts { info, message } => (info.clone(), message.clone()),
        }
    }
}

/// The category a value names, one of the words this version has.
fn category_of(value: &Value) -> Option<&'static str> {
    failures::CATEGORIES
        .iter()
        .find(|word| pyval::is(value, word))
        .copied()
}

/// A turn whose fields were all found good.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    pub thread: String,
    pub turn: String,
    pub status: Status,
    pub started: Number,
    /// None while it runs.
    pub completed: Option<Number>,
    pub ordinal: Int,
    /// What the failure is, for a failed turn.
    pub category: Option<&'static str>,
    /// The seconds the error asks to wait, for a temporary failure that names them.
    pub retry_after: Option<i64>,
}

impl Turn {
    /// The failure this turn is, where it is one of `taken` and has an end.
    fn failure(self, taken: impl FnOnce(&'static str) -> bool) -> Result<Option<Failure>> {
        let Some(completed) = &self.completed else {
            return Ok(None);
        };
        if self.status != Status::Failed || !self.category.is_some_and(taken) {
            return Ok(None);
        }
        let interruption = ids::interruption_id(
            &Value::from(self.thread.as_str()),
            &Value::from(self.turn.as_str()),
            &completed.encode(),
            &Value::Int(self.ordinal.clone()),
            &Value::from(""),
        )?;
        Ok(Some(Failure {
            turn: self,
            interruption,
            admissible: false,
            shape: None,
        }))
    }

    /// The turn by its fields' names.
    pub fn to_map(&self) -> Map {
        let mut found = Map::new();
        found.insert(Str::lit("thread_id"), Value::from(self.thread.as_str()));
        found.insert(Str::lit("turn_id"), Value::from(self.turn.as_str()));
        found.insert(Str::lit("status"), Value::lit(self.status.word()));
        found.insert(Str::lit("started_at"), self.started.encode());
        found.insert(
            Str::lit("completed_at"),
            self.completed.as_ref().map_or(Value::Null, Number::encode),
        );
        found.insert(Str::lit("ordinal"), Value::Int(self.ordinal.clone()));
        found.insert(
            Str::lit("category"),
            self.category.map_or(Value::Null, Value::from),
        );
        if let Some(seconds) = self.retry_after {
            found.insert(Str::lit("retry_after"), Value::from(seconds));
        }
        found
    }
}

/// A failed turn that is taken up, under the id its recovery has.
#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    pub turn: Turn,
    pub interruption: String,
    /// Of a kind only the edition's plug may take up.
    pub admissible: bool,
    /// Its error's shape, where it was asked for.
    pub shape: Option<Value>,
}

impl Failure {
    /// `detect`: a failure this product recovers by itself. An unknown one and every terminal one stop here.
    pub fn recoverable(row: &TurnRow) -> Result<Option<Failure>> {
        match row.read()? {
            Some(turn) => turn.failure(failures::is_recoverable),
            None => Ok(None),
        }
    }

    /// `needing`: a failure of one of `kinds`, recovered by itself or not.
    pub fn of_kinds(row: &TurnRow, kinds: &[&str]) -> Result<Option<Failure>> {
        match row.read()? {
            Some(turn) => turn.failure(|category| kinds.contains(&category)),
            None => Ok(None),
        }
    }

    /// `judge`: a latest turn that failed, as the engine is told of it: one recovered by itself, else one of the
    /// `needs_you` kinds, else - with `admissible` - one the plug may take up, which is then marked so.
    pub fn judge(
        row: &TurnRow,
        needs_you: &BTreeSet<String>,
        admissible: bool,
        shapes: bool,
    ) -> Result<Option<Failure>> {
        let offered = |category| admissible && failures::ADMISSIBLE.contains(&category);
        let Some(turn) = row.read()? else {
            return Ok(None);
        };
        let found = turn.failure(|category| {
            failures::is_recoverable(category) || needs_you.contains(category) || offered(category)
        })?;
        Ok(found.map(|mut found| {
            found.admissible = found.turn.category.is_some_and(offered);
            found.shape = shapes.then(|| row.error_shape());
            found
        }))
    }

    /// The failure by its fields' names, after the turn's own.
    pub fn to_map(&self) -> Map {
        let mut found = self.turn.to_map();
        found.insert(
            Str::lit("interruption_id"),
            Value::from(self.interruption.as_str()),
        );
        if self.admissible {
            found.insert(Str::lit("admissible"), Value::Bool(true));
        }
        if let Some(shape) = &self.shape {
            found.insert(Str::lit("shape"), shape.clone());
        }
        found
    }
}
