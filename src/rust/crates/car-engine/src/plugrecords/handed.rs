//! The columns a record of the plug's must have. They were looked at where the record came in, so here one that is missing
//! or of another kind is a fault, and it stops this record alone.
use crate::Row;
use crate::py::WRONG_KIND;
use crate::rec::columns;
use car_machine::domain::record::{ColumnsRef, Field};
use car_machine::json::Str;
use car_machine::lax::{Fault, FaultKind};
use car_policy::plug::RecordPurpose;

/// A column that is not there at all. Null in it is a value of the wrong kind.
pub(crate) const NO_COLUMN: &str = FaultKind::MissingField.class();

#[derive(Clone, Copy)]
pub(crate) struct Handed<'a>(ColumnsRef<'a>);

impl<'a> std::ops::Deref for Handed<'a> {
    type Target = ColumnsRef<'a>;
    fn deref(&self) -> &ColumnsRef<'a> {
        &self.0
    }
}

fn known<T>(found: Field<'_, T>) -> Result<Field<'_, T>, Fault> {
    if found.supplied() {
        Ok(found)
    } else {
        Err(Fault::from_class(NO_COLUMN))
    }
}

fn wrong_kind() -> Fault {
    Fault::from_class(WRONG_KIND)
}

fn text<'a>(found: Field<'a, &'a Str>) -> Result<&'a str, Fault> {
    known(found)?.as_str().ok_or_else(wrong_kind)
}

impl<'a> Handed<'a> {
    pub(crate) fn of(record: &'a Row) -> Self {
        Self(columns(record))
    }

    pub(crate) fn known_id(self) -> Result<&'a str, Fault> {
        text(self.record_id())
    }

    pub(crate) fn known_thread(self) -> Result<&'a str, Fault> {
        known(self.thread_id())?.as_str().ok_or_else(wrong_kind)
    }

    pub(crate) fn known_marker(self) -> Result<&'a str, Fault> {
        text(self.marker())
    }

    pub(crate) fn known_words(self) -> Result<&'a str, Fault> {
        text(self.words())
    }

    /// Null, or a value of another kind, is told apart by whoever compares it.
    pub(crate) fn known_ordinal(self) -> Result<Field<'a, i64>, Fault> {
        known(self.ordinal())
    }

    /// The item Codex holds it as, or none while Codex named none.
    pub(crate) fn known_queue(self) -> Result<Option<&'a str>, Fault> {
        let queue = known(self.queue_id())?;
        if queue.absent() {
            return Ok(None);
        }
        queue.as_str().map(Some).ok_or_else(wrong_kind)
    }

    /// Any value but a purpose's own word is no purpose.
    pub(crate) fn has_purpose(self, purpose: RecordPurpose) -> Result<bool, Fault> {
        Ok(known(self.purpose())?.as_str() == Some(purpose.as_str()))
    }

    /// A record that names no purpose at all is a person's own message.
    pub(crate) fn is_message(self) -> bool {
        self.has_purpose(RecordPurpose::Message).unwrap_or(true)
    }

    /// Whether a person asked for it back.
    pub(crate) fn wanted_back(self) -> Result<bool, Fault> {
        Ok(known(self.withdraw())?.coerced())
    }
}
