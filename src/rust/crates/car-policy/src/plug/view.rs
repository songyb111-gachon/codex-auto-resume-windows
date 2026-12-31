//! A hook borrows the view, but keeps its own copy of each answer.
use super::questions::{field, number};
use car_machine::domain::record::{Field, NumberRef, Record};
use car_machine::domain::states::RecordState;
use car_machine::domain::usage::LastUsage;
use car_machine::json::Value::{self, Bool, Int};
use car_machine::lax::{Fault, FaultKind, Lax, Number};
use car_machine::pyval;

pub type Read<T> = Result<T, Fault>;

/// The view can also be scripted. Keep the actual columns, including a
/// non-object answer, until the reader decides what a missing switch means.
#[derive(Debug, PartialEq)]
pub struct SessionSettings(Value);

impl SessionSettings {
    pub fn from_value(answer: Value) -> Self {
        Self(answer)
    }
    pub fn as_value(&self) -> &Value {
        &self.0
    }
    /// Recovery is on, and not only observed.
    pub fn recovering(&self) -> bool {
        let watched = match self.observe_only() {
            Field::Present(watched) => watched,
            Field::Odd(odd) => pyval::truthy(odd),
            Field::Missing | Field::Null => false,
        };
        self.enabled() == Field::Present(true) && !watched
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

fn unread() -> Fault {
    Fault::new(FaultKind::MissingAttribute, "")
}

/// The engine's read-only view. While paused P2 may restore records already in flight only.
pub trait View {
    fn watch_only(&self) -> bool {
        false
    }
    fn now(&self) -> f64 {
        0.0
    }
    /// The record of one interruption, whatever home it is of.
    fn read_record(&self, _id: &str) -> Read<Option<Record>> {
        Err(unread())
    }
    fn read_records(&self, _states: &[RecordState]) -> Read<Vec<Record>> {
        Err(unread())
    }
    fn read_settings(&self) -> Read<SessionSettings> {
        Err(unread())
    }
    fn read_thread_enabled(&self, _thread: &str) -> Read<bool> {
        Err(unread())
    }
    fn read_others_in_flight(&self, _thread: &str, _exclude: &str) -> Read<i64> {
        Err(unread())
    }
    fn read_claims(&self, _thread: &str, _since: f64) -> Read<Vec<Lax<Number>>> {
        Err(unread())
    }
    fn read_claim_count(&self, _thread: &str, _since: f64) -> Read<i64> {
        Err(unread())
    }
    /// This home's records that may have put a continuation in that conversation.
    fn read_claimed(&self, _thread: &str) -> Read<Vec<Record>> {
        Err(unread())
    }
    /// When, and the windows, of the engine's own last usage reading.
    fn usage_reading(&self) -> Option<LastUsage> {
        None
    }
}
