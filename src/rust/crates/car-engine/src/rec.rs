//! A stored record for one look. Policy reads its columns, plug questions
//! borrow the same object, and a launch can take ownership without a copy.
use crate::Row;
use car_machine::domain::{
    record::{ColumnsRef, Field, NumberRef, Record},
    states::RecordState,
};
use car_machine::json::Value;
use car_machine::pyval::Py;

/// The machine's record, with the reads the sending side still asks by these names.
pub(crate) struct Rec(Record);

impl std::ops::Deref for Rec {
    type Target = Record;
    fn deref(&self) -> &Record {
        &self.0
    }
}

/// The columns of a row the engine is handed without its record.
pub(crate) fn columns(row: &Row) -> ColumnsRef<'_> {
    ColumnsRef::of(row)
}

pub(crate) fn state_of(row: &Row) -> Option<RecordState> {
    columns(row).state().present()
}

/// A time or an amount that is needed. No column, null, text and lists are refused. A boolean counts as zero or one.
pub(crate) fn number(kept: Field<'_, NumberRef<'_>>) -> Py<f64> {
    kept.arithmetic().ok_or("TypeError")
}

/// A time that is kept, or `default` where none is: no column, null, false, zero, "" and an empty list keep none. Text
/// and other values that say something and are no number are refused.
pub(crate) fn number_or(kept: Field<'_, NumberRef<'_>>, default: f64) -> Py<f64> {
    kept.or(default).ok_or("TypeError")
}

/// One more than a count, a kept fraction and all: no column, null, text and lists are refused.
pub(crate) fn one_more(kept: Field<'_, i64>) -> Py<Value> {
    match kept.required() {
        Ok(count) => count.checked_add(1).map(Value::from).ok_or("OverflowError"),
        Err(odd) => crate::py::plus_one(odd),
    }
}

/// A count that is needed: no column and null are no count, a boolean is zero or one.
pub(crate) fn count(kept: Field<'_, i64>) -> Py<i64> {
    match kept.required() {
        Ok(count) => Ok(count),
        Err(odd) => crate::py::int_of(odd),
    }
}

impl Rec {
    pub(crate) fn of(record: Record) -> Self {
        Self(record)
    }

    pub(crate) fn state(&self) -> Option<RecordState> {
        state_of(self.row())
    }

    /// The stored word, also one that names no known state.
    pub(crate) fn state_text(&self) -> &str {
        self.as_ref().state_text().or_empty()
    }

    pub(crate) fn from_row(row: Row) -> Self {
        Self(Record::from_row(row))
    }

    pub(crate) fn row(&self) -> &Row {
        self.0.to_row()
    }

    pub(crate) fn set(&mut self, name: &str, value: Value) {
        let mut row = std::mem::replace(&mut self.0, Record::from_row(Row::new())).into_row();
        row.insert(name.into(), value);
        self.0 = Record::from_row(row);
    }

    pub(crate) fn into_row(self) -> Row {
        self.0.into_row()
    }

    pub(crate) fn whole(&self) -> &Value {
        self.0.as_value()
    }

    pub(crate) fn key(&self) -> &str {
        self.as_ref().id().or_empty()
    }

    pub(crate) fn thread(&self) -> &str {
        self.as_ref().thread_id().or_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::py;

    #[test]
    fn set_replaces_in_place_and_appends_only_new_keys() {
        let mut rec = Rec::from_row(py::row(vec![
            ("state", Value::from("ready")),
            ("words", Value::Null),
        ]));
        rec.set("state", Value::from("in_flight"));
        rec.set("withdraw", Value::Bool(false));
        let row = rec.into_row();
        let keys: Vec<_> = row.keys().filter_map(|key| key.as_str()).collect();
        assert_eq!(keys, ["state", "words", "withdraw"]);
        assert_eq!(py::text_of(&row, "state"), Some("in_flight"));
    }
}
