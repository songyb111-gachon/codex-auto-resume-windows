//! A hook borrows the view, but keeps its own copy of each answer.
use super::{
    ReadFailed,
    questions::{field, number},
};
use car_machine::domain::record::{Field, NumberRef, Record};
use car_machine::domain::states::RecordState;
use car_machine::domain::usage::LastUsage;
use car_machine::json::Value::{self, Bool, Float, Int, Null};
use car_machine::lax::{Fault, FaultKind, Lax, Number};

pub type Read<T> = Result<T, Fault>;

/// The view can also be scripted. Keep the actual columns, including a
/// non-object answer, until the reader decides what a missing switch means.
#[derive(Debug, PartialEq)]
pub struct SessionSettings(Value);

impl SessionSettings {
    pub fn from_value(answer: Value) -> Self {
        Self(answer)
    }
    pub fn into_value(self) -> Value {
        self.0
    }
    fn switch(&self, key: &str) -> Field<'_, bool> {
        field(
            &self.0,
            key,
            |v| {
                if let Bool(b) = v { Some(*b) } else { None }
            },
        )
    }
    pub fn enabled(&self) -> Field<'_, bool> {
        self.switch("enabled")
    }
    pub fn observe_only(&self) -> Field<'_, bool> {
        self.switch("observe_only")
    }
    pub fn armed_at(&self) -> Field<'_, NumberRef<'_>> {
        field(&self.0, "armed_at", number)
    }
    pub fn poll_seconds(&self) -> Field<'_, i64> {
        field(&self.0, "poll_seconds", |v| {
            if let Int(n) = v { n.as_i64() } else { None }
        })
    }
}

fn record(row: Value) -> Read<Record> {
    row.into_object()
        .map(Record::from_row)
        .map_err(|_| Fault::new(FaultKind::WrongKind, ""))
}

/// The engine's read-only view. While paused P2 may restore records already in flight only.
pub trait View {
    fn watch_only(&self) -> bool {
        false
    }
    fn now(&self) -> f64 {
        0.0
    }
    fn get(&self, _interruption_id: &str) -> Result<Value, ReadFailed> {
        Err(ReadFailed(FaultKind::MissingAttribute.class()))
    }
    fn records_in(&self, _states: &[&str]) -> Result<Vec<Value>, ReadFailed> {
        Err(ReadFailed(FaultKind::MissingAttribute.class()))
    }
    fn settings(&self) -> Result<Value, ReadFailed> {
        Err(ReadFailed(FaultKind::MissingAttribute.class()))
    }
    /// `view.thread_enabled(thread_id)`.
    fn thread_enabled(&self, _thread_id: &str) -> Result<bool, ReadFailed> {
        Err(ReadFailed(FaultKind::MissingAttribute.class()))
    }
    /// `view.others_in_flight(thread_id, exclude)`.
    fn others_in_flight(&self, _thread_id: &str, _exclude: &str) -> Result<i64, ReadFailed> {
        Err(ReadFailed(FaultKind::MissingAttribute.class()))
    }
    /// `view.recent_claims(thread_id, since)`.
    fn recent_claims(&self, _thread_id: &str, _since: f64) -> Result<Vec<Value>, ReadFailed> {
        Err(ReadFailed(FaultKind::MissingAttribute.class()))
    }
    /// `view.recent_claim_count(thread_id, since)`.
    fn recent_claim_count(&self, _thread_id: &str, _since: f64) -> Result<i64, ReadFailed> {
        Err(ReadFailed(FaultKind::MissingAttribute.class()))
    }
    /// `view.claimed_on_thread(thread_id)`: this home's records that may have put a continuation there.
    fn claimed_on_thread(&self, _thread_id: &str) -> Result<Vec<Value>, ReadFailed> {
        Err(ReadFailed(FaultKind::MissingAttribute.class()))
    }
    /// `view.last_usage()`: (when, the windows) of the engine's own last usage reading, or None.
    fn last_usage(&self) -> Value {
        Null
    }

    // During the overlap, a scripted provider still answers its original
    // method once. The engine supplies these reads directly.
    fn read_record(&self, id: &str) -> Read<Option<Record>> {
        match self.get(id)? {
            Null => Ok(None),
            row => record(row).map(Some),
        }
    }

    fn read_records(&self, states: &[RecordState]) -> Read<Vec<Record>> {
        let names: Vec<_> = states.iter().map(|s| s.as_str()).collect();
        self.records_in(&names)?.into_iter().map(record).collect()
    }

    fn read_settings(&self) -> Read<SessionSettings> {
        Ok(SessionSettings(self.settings()?))
    }

    fn read_thread_enabled(&self, thread: &str) -> Read<bool> {
        self.thread_enabled(thread).map_err(Into::into)
    }

    fn read_others_in_flight(&self, thread: &str, exclude: &str) -> Read<i64> {
        self.others_in_flight(thread, exclude).map_err(Into::into)
    }

    fn read_claims(&self, thread: &str, since: f64) -> Read<Vec<Lax<Number>>> {
        Ok(self
            .recent_claims(thread, since)?
            .into_iter()
            .map(Lax::decode)
            .collect())
    }

    fn read_claim_count(&self, thread: &str, since: f64) -> Read<i64> {
        self.recent_claim_count(thread, since).map_err(Into::into)
    }

    fn read_claimed(&self, thread: &str) -> Read<Vec<Record>> {
        self.claimed_on_thread(thread)?
            .into_iter()
            .map(record)
            .collect()
    }

    fn usage_reading(&self) -> Option<LastUsage> {
        let mut pair = self.last_usage().into_array().ok()?;
        let windows = pair.pop()?.into_array().ok()?;
        match pair.as_slice() {
            [Float(at)] => Some(LastUsage { at: *at, windows }),
            _ => None,
        }
    }
}
