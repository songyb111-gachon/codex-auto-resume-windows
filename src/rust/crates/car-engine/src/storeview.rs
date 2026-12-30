//! The engine's store as a plug is shown it: the reads, and none of the writes (`engine/storeview.py`).
//!
//! car-policy's [`View`] is the trait a hook is handed at P2, P8 and P22 (and an errand of P8's when it runs); NULL
//! reads nothing through it. Each read is the store's own, made when it is used, on this engine's own home alone
//! (`records_in` and `claimed_on_thread` with its home key), and `last_usage` is the engine's own last usage reading.

use car_machine::domain::ids;
use car_machine::domain::record::{Record, RecordRef};
use car_machine::json::Value;
use car_machine::lax::Fault;
use car_policy::plug::{ReadFailed, View};

use crate::py::get;
use crate::seam::{RecordFacts, Row, Session, SessionSettings, Store};

impl<R> RecordFacts<R> {
    pub fn map<T>(self, f: impl FnOnce(R) -> T) -> RecordFacts<T> {
        RecordFacts {
            record: self.record.map(f),
            thread_enabled: self.thread_enabled,
        }
    }
}

/// A detection keeps every original column until registration checks it.
#[derive(Clone, Debug, PartialEq)]
pub struct Detection(Record);

impl Detection {
    pub fn from_row(row: Row) -> Self {
        Self(Record::from_row(row))
    }
    pub fn as_ref(&self) -> RecordRef<'_> {
        self.0.as_ref()
    }
    pub fn as_value(&self) -> &Value {
        self.0.as_value()
    }
    pub fn into_row(self) -> Row {
        self.0.into_row()
    }
    /// The same failure under the id its home gives it. The column keeps its place.
    pub(crate) fn known_as(self, id: &str) -> Self {
        let mut row = self.into_row();
        row.insert("interruption_id".into(), id.into());
        Self::from_row(row)
    }
    /// The same failure as `home` knows it. A home without a name keeps the id it came with. The id is made of the four
    /// columns as they are: a missing one counts as null, and a wrong kind is refused.
    pub(crate) fn in_home(self, home: &str) -> Result<Self, ReadFailed> {
        if home.is_empty() {
            return Ok(self);
        }
        let row = self.as_ref().to_row();
        let key = ids::interruption_id(
            get(row, "thread_id"),
            get(row, "turn_id"),
            get(row, "completed_at"),
            get(row, "ordinal"),
            &Value::from(home),
        )
        .map_err(ReadFailed)?;
        Ok(self.known_as(&key))
    }
}

impl From<Session> for SessionSettings {
    fn from(session: Session) -> Self {
        Self::from_row(Row::from([
            ("enabled".into(), session.enabled.into()),
            ("armed_at".into(), session.armed_at),
            ("poll_seconds".into(), session.poll_seconds),
            ("observe_only".into(), session.observe_only.into()),
        ]))
    }
}

/// Consent and the existing record for this admission alone. A snapshot failure
/// has no error class of its own here. Replay the ordinary reads in order,
/// stopping before the record when the conversation is off.
pub(crate) fn admission(
    store: &dyn Store,
    key: &str,
    thread: &str,
) -> Result<RecordFacts<Record>, Fault> {
    if let Some(Ok(facts)) = store.try_record_facts(key, thread) {
        return Ok(facts);
    }
    let thread_enabled = store.thread_enabled(thread).map_err(Fault::from_class)?;
    let record = if thread_enabled {
        let found = store.get(key).map_err(Fault::from_class)?;
        found.map(Record::from_row)
    } else {
        None
    };
    Ok(RecordFacts {
        thread_enabled,
        record,
    })
}

/// What a plug is shown of the store, at P2, P8 and P22.
pub const VIEW_READS: &[&str] = &[
    "get",
    "records_in",
    "settings",
    "thread_enabled",
    "others_in_flight",
    "recent_claims",
    "recent_claim_count",
    "claimed_on_thread",
    "last_usage",
];

/// The view a hook is handed: `StoreView(store, now, last_usage, home_key=home_key)`.
pub struct StoreView<'a> {
    store: &'a dyn Store,
    now: f64,
    last_usage: Value,
    home_key: &'a str,
}

impl<'a> StoreView<'a> {
    /// The view of `store` at `now`; `last_usage` is the engine's `last_usage()` as the hook would read it.
    pub fn new(
        store: &'a dyn Store,
        now: f64,
        last_usage: Option<(f64, Vec<Value>)>,
        home_key: &'a str,
    ) -> StoreView<'a> {
        let last_usage = match last_usage {
            Some((at, windows)) => Value::Array(vec![Value::Float(at), Value::Array(windows)]),
            None => Value::Null,
        };
        StoreView {
            store,
            now,
            last_usage,
            home_key,
        }
    }
}

fn read<T>(found: car_machine::pyval::Py<T>) -> Result<T, ReadFailed> {
    found.map_err(ReadFailed)
}

impl View for StoreView<'_> {
    fn now(&self) -> f64 {
        self.now
    }

    fn get(&self, interruption_id: &str) -> Result<Value, ReadFailed> {
        Ok(read(self.store.get(interruption_id))?.map_or(Value::Null, Value::Object))
    }

    fn records_in(&self, states: &[&str]) -> Result<Vec<Value>, ReadFailed> {
        Ok(read(
            self.store
                .records_where(states, Some(self.home_key), &mut |_| true),
        )?
        .into_iter()
        .map(Value::Object)
        .collect())
    }

    fn settings(&self) -> Result<Value, ReadFailed> {
        read(self.store.settings()).map(Value::Object)
    }

    fn thread_enabled(&self, thread_id: &str) -> Result<bool, ReadFailed> {
        read(self.store.thread_enabled(thread_id))
    }

    fn others_in_flight(&self, thread_id: &str, exclude: &str) -> Result<i64, ReadFailed> {
        read(self.store.others_in_flight(thread_id, exclude))
    }

    fn recent_claims(&self, thread_id: &str, since: f64) -> Result<Vec<Value>, ReadFailed> {
        read(self.store.recent_claims(thread_id, since))
    }

    fn recent_claim_count(&self, thread_id: &str, since: f64) -> Result<i64, ReadFailed> {
        read(self.store.recent_claim_count(thread_id, since))
    }

    fn claimed_on_thread(&self, thread_id: &str) -> Result<Vec<Value>, ReadFailed> {
        let home = self.home_key;
        Ok(self
            .store
            .try_claimed_on_thread(thread_id)
            .map_err(|fault| ReadFailed(fault.class()))?
            .into_iter()
            .filter(|row| row.as_ref().home_key().as_str() == Some(home))
            .map(|row| Value::Object(row.into_row()))
            .collect())
    }

    fn last_usage(&self) -> Value {
        self.last_usage.clone()
    }
}
