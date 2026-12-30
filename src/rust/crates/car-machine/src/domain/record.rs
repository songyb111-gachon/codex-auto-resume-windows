//! Recovery records preserve the order and contents of incoming rows.
//! Store validation still decides whether a persisted row is admissible.

mod borrowed;
mod patch;

pub use borrowed::{
    ColumnsRef, Field, IdRef, ListedRef, NumberRef, PendingRef, RecordKind, RecordRef, Timestamp,
};
pub use patch::{
    OutgoingClientId, OutgoingMut, OutgoingPatch, RecordPatch, RecoveryClientId, RecoveryMut,
};

use super::newtypes::{InterruptionId, ThreadId, TurnId};
use super::states::RecordState;
use crate::json::Value::{self, Array, Float, Int, Null, Object, Str as Text};
use crate::json::{Map, NULL, Str};
use crate::lax::{Decode, Lax, Number};

type Cell<'a> = &'a Value;
type Columns<'a> = &'a Map;

/// One ordered object, owned until the row is handed back to storage.
#[derive(Clone, PartialEq)]
pub struct Record {
    object: Value,
}

impl std::fmt::Debug for Record {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Record")
            .field("row", self.to_row())
            .finish()
    }
}

fn column<'a>(row: Columns<'a>, name: &str) -> Option<Cell<'a>> {
    row.get(name)
}

impl Record {
    pub fn from_row(row: Map) -> Self {
        Self {
            object: Object(row),
        }
    }

    pub fn as_ref(&self) -> RecordRef<'_> {
        RecordRef::from_value(&self.object).expect("Record holds an object")
    }

    /// Lend the same object to adapters that still take a whole JSON answer.
    pub fn as_value(&self) -> &Value {
        &self.object
    }

    pub fn to_row(&self) -> &Map {
        self.as_ref().to_row()
    }

    pub fn into_row(self) -> Map {
        self.object.into_object().expect("Record holds an object")
    }

    /// Compatibility reads treat a missing column as null.
    pub fn field(&self, name: &str) -> Cell<'_> {
        column(self.to_row(), name).unwrap_or(&NULL)
    }

    fn view<T: Decode>(&self, name: &str) -> Lax<T> {
        let value = self.field(name);
        match T::decode(value) {
            Some(typed) => Lax::Typed(typed),
            None => Lax::Odd(value.clone()),
        }
    }

    // Even mandatory IDs can have the wrong kind in an unvalidated row.
    pub fn id(&self) -> Lax<InterruptionId> {
        self.view("interruption_id")
    }

    pub fn thread_id(&self) -> Lax<ThreadId> {
        self.view("thread_id")
    }

    pub fn state(&self) -> Lax<RecordState> {
        self.view("state")
    }

    pub fn turn_id(&self) -> Lax<Option<TurnId>> {
        self.view("turn_id")
    }

    pub fn attempts(&self) -> Lax<i64> {
        self.view("attempt_count")
    }

    pub fn number(&self, name: &str) -> Lax<Number> {
        self.view(name)
    }

    pub fn text(&self, name: &str) -> Lax<Option<Str>> {
        self.view(name)
    }
}

impl<T: Decode> Decode for Option<T> {
    fn decode(value: &Value) -> Option<Self> {
        match value {
            Null => Some(None),
            other => T::decode(other).map(Some),
        }
    }

    fn encode(&self) -> Value {
        self.as_ref().map_or(Null, Decode::encode)
    }
}
