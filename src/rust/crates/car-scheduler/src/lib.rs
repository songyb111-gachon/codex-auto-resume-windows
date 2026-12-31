//! car-scheduler: what became of a continuation that was sent (`engine/reconcile.py`, PLAN 1.2 row 9, seat S4.1).
//!
//! The watch loop, the marker that says a message of ours is in Codex's queue, taking one back, and matching a turn
//! that started to the record that asked for it. This is where a send that may have happened is settled one way or the
//! other - never guessed at.
//!
//! In the reference `ReconcileMixin` is one of the engine's mixins: its methods read `self.store`, `self.source`,
//! `self.backend` and the engine's own helpers. Here it is the trait [`Host`]: what the engine gives the watch is its
//! required methods (car-engine's `Engine` implements them), and the watch itself is its provided methods, written as
//! the reference's are ([`watch`]). The store and the reader are reached through the two small traits below, the part
//! of car-engine's seams this crate reads (cargo's graph gives car-scheduler only car-machine and car-policy).
//!
//! Typed readers keep the fault and the complete ordered answer. Older providers supply the class alone.

#![forbid(unsafe_code)]

pub mod watch;

use car_machine::domain::newtypes::{HomeKey, InterruptionId};
use car_machine::domain::record::{Field, NumberRef, Record, RecordRef};
use car_machine::domain::states::RecordState;
use car_machine::json::Map;
use car_machine::json::Value::{self, Bool, Float, Int, Null};
use car_machine::lax::Fault;
use car_machine::pyval::Py;

pub use watch::{Reason, SETTLED, Undetermined, settled};

/// `try: body() except Exception: ...` for a panic as well as an error (D15): where the reference catches every
/// exception - one record's look, one send - a panic is caught too and answers as the exception the reference meets
/// there would (`Err("Exception")`), so it costs that record alone and never the tick. car-machine's one catcher.
pub fn caught<T>(body: impl FnOnce() -> Py<T>) -> Py<T> {
    car_machine::caught::caught(body, |_| "Exception")
}

/// An ordered row at the compatibility boundary.
pub type Row = Map;

// These answers share storage, but a queue item is neither a marker nor a turn.
// Reading the envelope must not require any particular columns.
macro_rules! ordered_answers {
    ($($name:ident),+) => {$(
        #[derive(Clone, Debug, PartialEq)]
        pub struct $name(Record);

        impl $name {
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
        }
    )+};
}

ordered_answers!(MarkerRow, QueueRow, TurnRow, SessionSettings);

/// A scripted session can supply more or fewer switches than a checked store.
impl SessionSettings {
    pub fn as_row(&self) -> &Row {
        self.0.to_row()
    }

    fn read<'a, T>(
        &'a self,
        name: &str,
        decode: impl FnOnce(&'a Value) -> Option<T>,
    ) -> Field<'a, T> {
        match self.0.field(name) {
            Null if !self.as_row().contains_key(name) => Field::Missing,
            Null => Field::Null,
            value => decode(value).map_or(Field::Odd(value), Field::Present),
        }
    }

    fn switch(&self, name: &str) -> Field<'_, bool> {
        self.read(name, |v| match v {
            Bool(b) => Some(*b),
            _ => None,
        })
    }

    pub fn enabled(&self) -> Field<'_, bool> {
        self.switch("enabled")
    }

    pub fn observe_only(&self) -> Field<'_, bool> {
        self.switch("observe_only")
    }

    pub fn armed_at(&self) -> Field<'_, NumberRef<'_>> {
        self.read("armed_at", |v| match v {
            Int(i) => Some(NumberRef::Int(i)),
            Float(n) => Some(NumberRef::Float(*n)),
            _ => None,
        })
    }

    pub fn poll_seconds(&self) -> Field<'_, i64> {
        self.read("poll_seconds", |v| match v {
            Int(i) => i.as_i64(),
            _ => None,
        })
    }
}

/// Ordered persisted columns. Validation belongs to the writer, including
/// the order of its refusals for unknown columns and malformed values.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecordChanges(Row);

impl RecordChanges {
    pub fn from_columns(columns: Row) -> Self {
        Self(columns)
    }

    pub fn as_columns(&self) -> &Row {
        &self.0
    }

    pub fn into_columns(self) -> Row {
        self.0
    }
}

fn read_records(
    store: &(impl Store + ?Sized),
    states: &[RecordState],
    home_key: Option<&HomeKey>,
    wanted: &mut dyn FnMut(&Row) -> bool,
) -> Result<Vec<Record>, Fault> {
    let states: Vec<&str> = states.iter().map(|state| state.as_str()).collect();
    let home = home_key
        .map(|key| {
            key.as_text()
                .as_str()
                .ok_or_else(|| Fault::from_class("UnicodeEncodeError"))
        })
        .transpose()?;
    store
        .records_where(&states, home, wanted)
        .map(|rows| rows.into_iter().map(Record::from_row).collect())
        .map_err(Fault::from_class)
}

fn text_id(id: &InterruptionId) -> Result<&str, Fault> {
    id.as_text()
        .as_str()
        .ok_or_else(|| Fault::from_class("UnicodeEncodeError"))
}

/// `store.correlate(...)`'s keywords.
#[derive(Clone, Debug)]
pub struct Correlate {
    pub client_id: Value,
    pub status: Value,
    /// Compatibility field for the old row-based store seam.
    pub state: String,
    pub reason: Value,
    pub after_user_work: bool,
    pub user_joined: bool,
    pub extra_event: Option<String>,
}

impl Default for Correlate {
    fn default() -> Self {
        Self::new(RecordState::TurnStarted)
    }
}

impl Correlate {
    pub fn new(state: RecordState) -> Self {
        Correlate {
            client_id: Null,
            status: Null,
            state: state.as_str().into(),
            reason: Null,
            after_user_work: false,
            user_joined: false,
            extra_event: None,
        }
    }
}

/// `store.release_withdrawn(...)`'s proofs.
#[derive(Clone, Debug)]
pub struct Withdrawn {
    pub window: f64,
    pub later_turn: bool,
    pub marker_rows: i64,
    pub row_present: bool,
    pub fresh: bool,
    pub target: String,
    pub next_retry_at: Option<f64>,
}

/// One look over the records in `states` that goes on past a stored record that does not hold up.
pub struct Sweep<'a> {
    pub states: &'a [RecordState],
    pub home: Option<&'a HomeKey>,
    /// Now and the window: only what [`Store::followed_records`] still follows.
    pub time: Option<&'a dyn Fn() -> (f64, f64)>,
    pub wanted: &'a mut dyn FnMut(RecordRef<'_>) -> bool,
    /// Told the id and the conversation of each record left out, as they are written.
    pub left_out: &'a mut dyn FnMut(&str, &str),
}

/// What the watch reads and writes of the engine's store (the reference's `Store` methods, keyword for keyword).
pub trait Store {
    fn get(&self, interruption_id: &str) -> Py<Option<Row>>;
    /// Typed entry point with a compatibility default for every existing store implementation.
    fn record(&self, interruption_id: &InterruptionId) -> Result<Option<Record>, Fault> {
        self.get(text_id(interruption_id)?)
            .map(|row| row.map(Record::from_row))
            .map_err(Fault::from_class)
    }
    /// `update(interruption_id, at=at, actor="engine", event=event, flags=flags, **changes)`.
    fn update(
        &self,
        interruption_id: &str,
        changes: &Row,
        at: Option<f64>,
        event: Option<&str>,
        flags: i64,
    ) -> Py<()>;
    fn thread_enabled(&self, thread_id: &str) -> Py<bool>;
    fn settings(&self) -> Py<Row>;
    fn correlate(
        &self,
        interruption_id: &str,
        recovery_turn_id: &str,
        now: f64,
        options: &Correlate,
    ) -> Py<bool>;
    fn release_withdrawn(&self, interruption_id: &str, now: f64, proofs: &Withdrawn) -> Py<bool>;
    /// `records_in(states, home_key=...)`, keeping only rows that pass `wanted`.
    /// `None` selects every home. The store can discard each unwanted row as it reads it.
    fn records_where(
        &self,
        states: &[&str],
        home_key: Option<&str>,
        wanted: &mut dyn FnMut(&Row) -> bool,
    ) -> Py<Vec<Row>>;
    fn records_with(
        &self,
        states: &[RecordState],
        home_key: Option<&HomeKey>,
    ) -> Result<Vec<Record>, Fault> {
        read_records(self, states, home_key, &mut |_| true)
    }
    /// A store that hands its rows over as they are has none to leave out.
    fn swept_records(&self, sweep: &mut Sweep<'_>) -> Result<Vec<Record>, Fault> {
        let mut rows = match sweep.time {
            Some(time) => self.followed_records(sweep.states, sweep.home, time),
            None => self.records_with(sweep.states, sweep.home),
        }?;
        rows.retain(|record| (sweep.wanted)(record.as_ref()));
        Ok(rows)
    }
    fn update_record(
        &self,
        id: &InterruptionId,
        changes: &RecordChanges,
        at: Option<f64>,
        event: Option<&str>,
        flags: i64,
    ) -> Result<(), Fault> {
        self.update(text_id(id)?, changes.as_columns(), at, event, flags)
            .map_err(Fault::from_class)
    }

    fn try_thread_enabled(&self, thread: &str) -> Result<bool, Fault> {
        self.thread_enabled(thread).map_err(Fault::from_class)
    }

    fn session_settings(&self) -> Result<SessionSettings, Fault> {
        self.settings()
            .map(SessionSettings::from_row)
            .map_err(Fault::from_class)
    }

    fn try_correlate(
        &self,
        id: &str,
        turn: &str,
        now: f64,
        options: &Correlate,
    ) -> Result<bool, Fault> {
        self.correlate(id, turn, now, options)
            .map_err(Fault::from_class)
    }

    fn try_release_withdrawn(&self, id: &str, now: f64, proofs: &Withdrawn) -> Result<bool, Fault> {
        self.release_withdrawn(id, now, proofs)
            .map_err(Fault::from_class)
    }

    /// Offer each row as it is read, even when a later read fails.
    fn select_records(
        &self,
        states: &[RecordState],
        home: Option<&HomeKey>,
        wanted: &mut dyn FnMut(RecordRef<'_>) -> bool,
    ) -> Result<Vec<Record>, Fault> {
        // The compatibility provider lends only columns. RecordRef also needs
        // the enclosing object. The database provider lends that object directly.
        read_records(self, states, home, &mut |row| {
            wanted(Record::from_row(row.clone()).as_ref())
        })
    }

    /// Live projection and queue work only. A durable store can discard
    /// expired unknowns before decoding their rows.
    fn followed_records(
        &self,
        states: &[RecordState],
        home: Option<&HomeKey>,
        time: &dyn Fn() -> (f64, f64),
    ) -> Result<Vec<Record>, Fault> {
        let mut rows = self.records_with(states, home)?;
        let mut at = None;
        rows.retain(|record| {
            if !matches!(
                record.as_ref().state(),
                Field::Present(RecordState::SubmissionUnknown)
            ) || !matches!(record.field("queue_id"), Null)
            {
                return true;
            }
            let (now, window) = *at.get_or_insert_with(time);
            car_machine::domain::states::still_followed(
                record.as_value(),
                &Float(now),
                &Float(window),
            )
            .unwrap_or(true)
        });
        Ok(rows)
    }
}

/// What the watch reads of Codex (`LocalSource`'s methods).
pub trait Source {
    /// Add the saved turns this look may need, including a watch before the first tick.
    fn recorded_turns(&self, _rows: &mut dyn Iterator<Item = &Map>) {}

    /// A native reader can compare the exact words, including after a restart.
    /// Older read adapters expose only the ids of queued messages.
    fn queue_fingerprints(&self) -> bool {
        false
    }
    fn marker_rows(&self, thread_id: &str, marker: &str) -> Py<Vec<Map>>;
    fn queued_rows(&self, thread_id: &str, marker: &str) -> Py<Vec<Map>>;
    fn queue_row(&self, thread_id: &str, queue_id: &str, marker: &str) -> Py<Map>;
    /// Only the turn that supplied this ordinal can anchor a history read without database ordinals.
    fn later_turns(
        &self,
        thread_id: &str,
        after_ordinal: &Value,
        after_turn: Option<&str>,
        marker: &str,
    ) -> Py<Vec<Map>>;
    fn foreign_queued(&self, thread_id: &str, marker: &str) -> Py<i64>;

    fn try_marker_rows(&self, thread: &str, marker: &str) -> Result<Vec<MarkerRow>, Fault> {
        self.marker_rows(thread, marker)
            .map(|rows| rows.into_iter().map(MarkerRow::from_row).collect())
            .map_err(Fault::from_class)
    }

    fn try_queued_rows(&self, thread: &str, marker: &str) -> Result<Vec<QueueRow>, Fault> {
        self.queued_rows(thread, marker)
            .map(|rows| rows.into_iter().map(QueueRow::from_row).collect())
            .map_err(Fault::from_class)
    }

    fn try_queue_row(&self, thread: &str, id: &str, marker: &str) -> Result<QueueRow, Fault> {
        self.queue_row(thread, id, marker)
            .map(QueueRow::from_row)
            .map_err(Fault::from_class)
    }

    fn try_later_turns(
        &self,
        thread: &str,
        after: &Value,
        after_turn: Option<&str>,
        marker: &str,
    ) -> Result<Vec<TurnRow>, Fault> {
        self.later_turns(thread, after, after_turn, marker)
            .map(|rows| rows.into_iter().map(TurnRow::from_row).collect())
            .map_err(Fault::from_class)
    }

    fn try_foreign_queued(&self, thread: &str, marker: &str) -> Result<i64, Fault> {
        self.foreign_queued(thread, marker)
            .map_err(Fault::from_class)
    }
}

/// The engine as the watch sees it: its collaborators, its options, and the helpers of its other mixins.
pub trait Host {
    fn clock(&self) -> f64;
    fn watch_store(&self) -> &dyn Store;
    fn watch_source(&self) -> &dyn Source;
    /// `self.backend.delete_queue(thread, queue_id)`: what it returned (only `True` is a delete).
    fn delete_queue(&self, thread_id: &str, queue_id: &str) -> Py<Value>;
    /// `self.options[name]` for the watch's numbers.
    fn option(&self, name: &str) -> f64;
    /// `with self.dispatch_lock():` - the lock the watcher hands its engines, or none.
    fn dispatch_lock(&self) -> Option<std::sync::Arc<std::sync::Mutex<()>>>;
    /// `_watch_offset`, which each pass moves one record on.
    fn watch_offset(&mut self) -> &mut u64;
    /// Only the ordinary tick retries a prolonged outage of this record.
    fn ordinary_only(&self, _row: &Row) -> bool {
        false
    }
    fn evidence(&mut self, _row: &Row, _failed: bool) {}
    fn retain_outages(&mut self, _rows: &[Record]) {}
    fn watch_failures(&mut self) -> Option<&mut std::collections::HashSet<String>> {
        None
    }

    // Keep only outages for records this home still watches.
    fn retain_watch_failures(&mut self, rows: &[Record]) {
        if let Some(failed) = self.watch_failures()
            && !failed.is_empty()
        {
            let active: std::collections::HashSet<_> =
                rows.iter().map(|r| watch::key_of(r.to_row())).collect();
            failed.retain(|key| active.contains(key));
        }
    }
    fn reconciliation(&mut self, row: &Row, failed: bool, read_history: Option<bool>) {
        let code = if failed {
            if read_history == Some(false)
                && self
                    .watch_failures()
                    .is_some_and(|set| set.contains(&watch::key_of(row)))
            {
                return;
            }
            "reconciliation_unavailable"
        } else if read_history == Some(true)
            && self
                .watch_failures()
                .is_some_and(|set| set.remove(&watch::key_of(row)))
        {
            "reconciliation_available"
        } else {
            return;
        };
        if self.log_reconciliation(&watch::thread_of(row), code)
            && read_history == Some(false)
            && let Some(set) = self.watch_failures()
        {
            set.insert(watch::key_of(row));
        }
    }
    fn log_reconciliation(&mut self, thread: &str, code: &str) -> bool {
        self.log(Some(thread), code, Null);
        true
    }

    /// `_records(states)`: this engine's own home's records in `states`.
    fn records(&self, states: &[&str]) -> Py<Vec<Row>>;
    fn records_with(&self, states: &[RecordState]) -> Result<Vec<Record>, Fault> {
        let states: Vec<&str> = states.iter().map(|state| state.as_str()).collect();
        self.records(&states)
            .map(|rows| rows.into_iter().map(Record::from_row).collect())
            .map_err(Fault::from_class)
    }
    /// `proof(row)`: the client id a marker-free continuation was queued under, or its marker.
    fn proof(&self, row: &Row) -> String;
    /// `transition(row, state, reason, delay=..., event=..., **extra)`.
    fn transition(
        &mut self,
        row: &Row,
        state: &str,
        reason: Option<&str>,
        delay: Option<f64>,
        event: Option<&str>,
        extra: Row,
    ) -> Py<()>;
    /// `moved(row, state)` (P14).
    fn moved(&mut self, row: &Row, state: &str);
    /// `log(thread_id, event, detail)`.
    fn log(&mut self, thread_id: Option<&str>, event: &str, detail: Value);
    /// `announce(event, row, **detail)`.
    fn announce(&mut self, event: &str, row: &Row, detail: Row);
    /// `_sighted(key)` (engine/resend.py).
    fn sighted(&mut self, interruption_id: &str);
    /// `self._no_trace.pop(key, None)` (engine/resend.py): a look is being made again.
    fn untraced(&mut self, interruption_id: &str);
    /// `_traceless(row, now)` (engine/resend.py).
    fn traceless(&mut self, row: &Row, now: f64);
    /// `persons_turns(thread, turns)` (engine/plugrecords.py).
    fn persons_turns(&mut self, thread_id: &str, turns: Vec<Map>) -> Vec<Map>;
    /// `foreign(row, turn)` (engine/compaction.py).
    fn foreign(&mut self, row: &Row, turn: &Map) -> bool;
    /// `valid_interruption(row)` (engine/detect.py).
    fn valid_interruption(&mut self, row: &Row) -> Py<bool>;
    fn superseded(&mut self, row: &Row) -> Result<bool, Fault> {
        Ok(!self.valid_interruption(row).map_err(Fault::from_class)?)
    }
    /// `loaded(thread_id)` (engine/freshness.py).
    fn loaded(&mut self, thread_id: &str) -> Py<Value>;
    /// `for_open(row)` (engine/foropen.py).
    fn for_open(&self, row: &Row) -> Py<bool>;
    /// `to_session(row)` (engine/tosession.py).
    fn to_session(&self, row: &Row) -> bool;
    /// `_open_reason(row, loaded, now)` (engine/foropen.py).
    fn open_reason(&mut self, row: &Row, loaded: &Value, now: f64) -> Py<Option<String>>;
    /// `_session_reason(row, loaded, now)` (engine/tosession.py).
    fn session_reason(&self, row: &Row, loaded: &Value, now: f64) -> Option<String>;
    /// `projection_fresh(thread_id)` (engine/freshness.py).
    fn projection_fresh(&mut self, thread_id: &str) -> Option<bool>;
    /// `_projection_now(thread_id)` (engine/freshness.py).
    fn projection_now(&mut self, thread_id: &str) -> Option<bool>;
    /// `fresh_throughout(thread_id, since)` (engine/freshness.py).
    fn fresh_throughout(&mut self, thread_id: &str, since: f64) -> bool;
    /// `observing(settings)` (engine/options.py).
    fn observing(&self, settings: &Row) -> bool;
    /// `waiting_state(row)` (engine/detect.py).
    fn waiting_state(&self, row: &Row) -> Py<String>;
    /// `_for_open_rests(row)` (engine/foropen.py).
    fn for_open_rests(&mut self, row: &Row) -> Py<bool>;
    /// `channel_reason(row, now)` (v0.6.27 beta, P23; no reference): why a continuation an edition's channel queued is
    /// taken back now - [`watch::CHANNEL_NOT_TAKEN`] where the plug says Codex did not take it in time - or None. Asked
    /// only of a row neither `for_open` nor `to_session`; car-engine answers it with [`watch::channel_reason_of`], so
    /// the standard edition's NULL plug is never asked and the watch moves as v0.6.26's.
    fn channel_reason(&self, row: &Row, now: f64) -> Py<Option<String>>;
}
