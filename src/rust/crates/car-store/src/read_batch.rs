//! Short, owned read snapshots. No read transaction or callback escapes the methods here; callers must
//! acquire new facts at later decision boundaries.

use crate::machine::vocab::{STATES, TERMINAL};
use crate::value::Row;
use car_machine::domain::newtypes::{InterruptionId, ThreadId};
use car_machine::domain::record::{ListedRef, PendingRef, Record, RecordRef};

use crate::errors::{Error, Result};
use crate::policy::thread_enabled;
use crate::session::{SettingsFacts, Store, read_settings_facts};
use crate::validate::uuid_text;

#[derive(Debug)]
pub struct ReadFacts {
    /// One validated record or absence per requested record ID, in request order.
    pub records: Vec<Option<Record>>,
    /// One consent flag per requested thread ID, in request order.
    pub thread_enabled: Vec<bool>,
}

impl ReadFacts {
    /// One borrow per requested ID, preserving duplicates and absences.
    pub fn records(&self) -> impl ExactSizeIterator<Item = Option<RecordRef<'_>>> {
        self.records
            .iter()
            .map(|record| record.as_ref().map(Record::as_ref))
    }
}

/// A record's `columns`, in their order; one it does not have is left out.
fn only(mut row: Row, columns: &[&str]) -> Row {
    let mut kept = Row::with_capacity(columns.len());
    for name in columns {
        if let Some((name, value)) = row.swap_remove_entry(*name) {
            kept.insert(name, value);
        }
    }
    kept
}

/// The pending status columns retained after the read transaction.
#[derive(Debug)]
pub struct PendingRow(Row);

impl PendingRow {
    fn project(row: Row) -> Self {
        Self(only(row, &["state", "last_error", "queue_id"]))
    }

    pub fn as_ref(&self) -> PendingRef<'_> {
        PendingRef::from_row(&self.0)
    }
    pub fn into_row(self) -> Row {
        self.0
    }
}

/// The ordered columns common to pending and history listings.
#[derive(Debug)]
pub struct ListedRow(Row);

impl ListedRow {
    fn project(row: Row) -> Self {
        Self(only(
            row,
            &[
                "interruption_id",
                "home_key",
                "thread_id",
                "state",
                "last_error",
                "category",
                "gate_eval",
            ],
        ))
    }

    pub fn as_ref(&self) -> ListedRef<'_> {
        ListedRef::from_row(&self.0)
    }
    pub fn into_row(self) -> Row {
        self.0
    }
}

impl Store {
    pub fn pending(&self) -> Result<Vec<Row>> {
        self.pending_as(Record::into_row)
    }

    pub fn pending_records(&self) -> Result<Vec<Record>> {
        self.pending_as(std::convert::identity)
    }

    pub fn pending_codes(&self) -> Result<Vec<PendingRow>> {
        self.pending_as(|record| PendingRow::project(record.into_row()))
    }

    pub fn pending_listed(&self) -> Result<Vec<ListedRow>> {
        self.pending_as(|record| ListedRow::project(record.into_row()))
    }

    pub fn pending_of(&self, columns: &[&str]) -> Result<Vec<Row>> {
        self.pending_as(|record| only(record.into_row(), columns))
    }

    fn pending_as<T>(&self, keep: impl Fn(Record) -> T) -> Result<Vec<T>> {
        let open: Vec<&str> = STATES
            .iter()
            .copied()
            .filter(|state| !TERMINAL.contains(state))
            .collect();
        self.selected_as(&open, None, None, |record| Some(keep(record)))
    }

    pub fn history_records(&self, include_hidden: bool, limit: i64) -> Result<Vec<Record>> {
        self.history_as(include_hidden, limit, Record::from_row)
    }

    pub fn history_listed(&self, include_hidden: bool, limit: i64) -> Result<Vec<ListedRow>> {
        self.history_as(include_hidden, limit, ListedRow::project)
    }

    /// `history(include_hidden=False, limit=500)`: records for display, newest first.
    pub fn history(&self, include_hidden: bool, limit: i64) -> Result<Vec<Row>> {
        self.history_as(include_hidden, limit, std::convert::identity)
    }

    /// [`Store::history`]'s records, only these columns of each held: for a look that repeats all day and reads a few.
    pub fn history_of(
        &self,
        include_hidden: bool,
        limit: i64,
        columns: &[&str],
    ) -> Result<Vec<Row>> {
        self.history_as(include_hidden, limit, |row| only(row, columns))
    }

    fn history_as<T>(
        &self,
        include_hidden: bool,
        limit: i64,
        keep: impl Fn(Row) -> T,
    ) -> Result<Vec<T>> {
        let limit = limit.clamp(1, 10000);
        let filter = if include_hidden {
            ""
        } else {
            " AND history_hidden_at IS NULL"
        };
        self.read(|connection| {
            self.sorted_as(
                connection,
                filter,
                &format!(" ORDER BY detected_at DESC, interruption_id LIMIT {limit}"),
                &[],
                |row| Some(keep(row)),
            )
        })
    }

    pub fn recent_outcome_records(&self) -> Result<Vec<Record>> {
        self.outcomes_as(Record::from_row)
    }

    pub fn recent_outcomes(&self) -> Result<Vec<Row>> {
        self.outcomes_as(std::convert::identity)
    }

    fn outcomes_as<T>(&self, keep: impl Fn(Row) -> T) -> Result<Vec<T>> {
        self.read(|connection| {
            self.sorted_as(
                connection,
                " AND history_hidden_at IS NULL AND outcome_at > 0",
                " ORDER BY outcome_at DESC, detected_at DESC, interruption_id LIMIT 4",
                &[],
                |row| Some(keep(row)),
            )
        })
    }

    pub fn settings_facts(&self) -> Result<SettingsFacts> {
        self.read(read_settings_facts)
    }

    /// Read only the requested record and thread facts in one SQLite snapshot. A failed batch may be
    /// retried by scalar callers at their ordinary error boundaries. No validation is bypassed.
    pub fn read_facts(
        &self,
        records: &[InterruptionId],
        threads: &[ThreadId],
    ) -> Result<ReadFacts> {
        self.read(|connection| {
            let records = records
                .iter()
                .map(|id| {
                    let id = id
                        .as_text()
                        .as_str()
                        .ok_or_else(|| Error::store("Invalid interruption_id"))?;
                    self.record_row(connection, id)
                })
                .collect::<Result<Vec<_>>>()?;
            let thread_enabled = threads
                .iter()
                .map(|id| {
                    let id = id
                        .as_text()
                        .as_str()
                        .ok_or_else(|| Error::store("Invalid thread_id"))?;
                    uuid_text(id, "thread_id")?;
                    thread_enabled(connection, id)
                })
                .collect::<Result<Vec<_>>>()?;
            Ok(ReadFacts {
                records,
                thread_enabled,
            })
        })
    }
}
