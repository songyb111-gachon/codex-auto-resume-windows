use std::marker::PhantomData;

use super::{Cell, Columns, Float, Int, Null, Object, RecordState, Str, Text, column};
use crate::domain::newtypes::{HomeKey, InterruptionId, ThreadId, TurnId};
use crate::json::{self, NULL};
use crate::lax::Decode;
use crate::vocab_gen::domain_vocabulary::FailureCategory;

/// A column retains its presence and lends any unexpected input unchanged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field<'a, T> {
    Missing,
    Null,
    Present(T),
    Odd(Cell<'a>),
}

impl<'a, T> Field<'a, T> {
    /// Report the offending cell, using the legacy null for an absent key.
    pub fn required(self) -> Result<T, Cell<'a>> {
        match self {
            Self::Present(value) => Ok(value),
            Self::Missing | Self::Null => Err(&NULL),
            Self::Odd(value) => Err(value),
        }
    }

    /// Optional columns accept both absence and null.
    pub fn optional(self) -> Result<Option<T>, Cell<'a>> {
        match self {
            Self::Missing | Self::Null => Ok(None),
            Self::Present(value) => Ok(Some(value)),
            Self::Odd(value) => Err(value),
        }
    }
}

/// An identifier borrows its original text and carries the role of its owned type.
#[derive(Debug, PartialEq, Eq)]
pub struct IdRef<'a, T> {
    text: &'a Str,
    role: PhantomData<T>,
}

impl<'a, T> IdRef<'a, T> {
    pub fn as_text(&self) -> &'a Str {
        self.text
    }
}

/// Integer timestamps borrow even arbitrarily large integers. Floats keep their bits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NumberRef<'a> {
    Int(&'a json::Int),
    Float(f64),
}

/// The clock readings used to follow a record and schedule its next attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timestamp {
    Detected,
    Submitted,
    NextRetry,
    Reset,
    FirstQueued,
    TurnStarted,
    Outcome,
}

fn read<'a, T>(
    row: Columns<'a>,
    name: &str,
    decode: impl FnOnce(Cell<'a>) -> Option<T>,
) -> Field<'a, T> {
    match column(row, name) {
        None => Field::Missing,
        Some(Null) => Field::Null,
        Some(value) => decode(value).map_or(Field::Odd(value), Field::Present),
    }
}

fn text(cell: Cell<'_>) -> Option<&Str> {
    match cell {
        Text(value) => Some(value),
        _ => None,
    }
}

fn id<T>(cell: Cell<'_>) -> Option<IdRef<'_, T>> {
    Some(IdRef {
        text: text(cell)?,
        role: PhantomData,
    })
}

fn category(cell: Cell<'_>) -> Option<FailureCategory> {
    FailureCategory::parse(text(cell)?.as_str()?)
}

/// A borrowed recovery object. Only the requested column is interpreted.
#[derive(Clone, Copy, Debug)]
pub struct RecordRef<'a> {
    object: Cell<'a>,
    row: Columns<'a>,
}

impl<'a> RecordRef<'a> {
    pub fn from_value(object: Cell<'a>) -> Option<Self> {
        let Object(row) = object else { return None };
        Some(Self { object, row })
    }

    pub fn as_value(self) -> Cell<'a> {
        self.object
    }

    pub fn to_row(self) -> Columns<'a> {
        self.row
    }

    pub fn id(self) -> Field<'a, IdRef<'a, InterruptionId>> {
        read(self.row, "interruption_id", id)
    }

    pub fn thread_id(self) -> Field<'a, IdRef<'a, ThreadId>> {
        read(self.row, "thread_id", id)
    }

    pub fn turn_id(self) -> Field<'a, IdRef<'a, TurnId>> {
        read(self.row, "turn_id", id)
    }

    pub fn home_key(self) -> Field<'a, IdRef<'a, HomeKey>> {
        read(self.row, "home_key", id)
    }

    pub fn state(self) -> Field<'a, RecordState> {
        read(self.row, "state", RecordState::decode)
    }

    pub fn attempts(self) -> Field<'a, i64> {
        read(self.row, "attempt_count", i64::decode)
    }

    pub fn timestamp(self, which: Timestamp) -> Field<'a, NumberRef<'a>> {
        let name = match which {
            Timestamp::Detected => "detected_at",
            Timestamp::Submitted => "submitted_at",
            Timestamp::NextRetry => "next_retry_at",
            Timestamp::Reset => "reset_at",
            Timestamp::FirstQueued => "first_queued_at",
            Timestamp::TurnStarted => "turn_started_at",
            Timestamp::Outcome => "outcome_at",
        };
        read(self.row, name, |cell| match cell {
            Int(value) => Some(NumberRef::Int(value)),
            Float(value) => Some(NumberRef::Float(*value)),
            _ => None,
        })
    }

    pub fn category(self) -> Field<'a, FailureCategory> {
        read(self.row, "category", category)
    }

    pub fn queue_id(self) -> Field<'a, &'a Str> {
        read(self.row, "queue_id", text)
    }

    pub fn parent_id(self) -> Field<'a, IdRef<'a, InterruptionId>> {
        read(self.row, "parent_interruption_id", id)
    }

    pub fn recovery_turn_id(self) -> Field<'a, IdRef<'a, TurnId>> {
        read(self.row, "recovery_turn_id", id)
    }

    pub fn recovery_client_id(self) -> Field<'a, &'a Str> {
        read(self.row, "recovery_client_id", text)
    }

    pub fn marker(self) -> Field<'a, &'a Str> {
        read(self.row, "marker", text)
    }
}

/// The three columns selected for a pending status code.
#[derive(Clone, Copy, Debug)]
pub struct PendingRef<'a>(Columns<'a>);

impl<'a> PendingRef<'a> {
    pub fn from_row(row: Columns<'a>) -> Self {
        Self(row)
    }

    pub fn to_row(self) -> Columns<'a> {
        self.0
    }

    pub fn state(self) -> Field<'a, RecordState> {
        read(self.0, "state", RecordState::decode)
    }

    pub fn last_error(self) -> Field<'a, &'a Str> {
        read(self.0, "last_error", text)
    }

    pub fn queue_id(self) -> Field<'a, &'a Str> {
        read(self.0, "queue_id", text)
    }
}

/// The shared projection for pending and history listings.
#[derive(Clone, Copy, Debug)]
pub struct ListedRef<'a>(Columns<'a>);

impl<'a> ListedRef<'a> {
    pub fn from_row(row: Columns<'a>) -> Self {
        Self(row)
    }

    pub fn to_row(self) -> Columns<'a> {
        self.0
    }

    pub fn id(self) -> Field<'a, IdRef<'a, InterruptionId>> {
        read(self.0, "interruption_id", id)
    }

    pub fn home_key(self) -> Field<'a, IdRef<'a, HomeKey>> {
        read(self.0, "home_key", id)
    }

    pub fn thread_id(self) -> Field<'a, IdRef<'a, ThreadId>> {
        read(self.0, "thread_id", id)
    }

    pub fn state(self) -> Field<'a, RecordState> {
        read(self.0, "state", RecordState::decode)
    }

    pub fn last_error(self) -> Field<'a, &'a Str> {
        read(self.0, "last_error", text)
    }

    pub fn category(self) -> Field<'a, FailureCategory> {
        read(self.0, "category", category)
    }

    pub fn gate_eval(self) -> Field<'a, &'a Str> {
        read(self.0, "gate_eval", text)
    }
}
