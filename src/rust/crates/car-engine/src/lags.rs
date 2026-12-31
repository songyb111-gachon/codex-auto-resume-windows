//! The start of each active lag and the last evidence of lag, even after
//! recovery. They answer different questions about the same conversation.
use std::collections::HashMap;

use car_machine::domain::record::{Record, RecordRef};
use car_machine::json::{
    Map,
    Value::{self, Bool},
};
use car_machine::lax::Fault;
use car_machine::pyval;
use car_scheduler::TurnRow;

use crate::py::{get, truthy};

/// How many conversations seen behind their rollout are remembered.
const LAGS_KEPT: usize = 512;
/// A lag seen within this is still looked at: twice the longest wait between two ticks (car-watcher's MAX_POLL).
const LAG_LOOKED_AT: f64 = 2.0 * 3600.0;

pub(crate) struct Lags {
    since: HashMap<String, f64>,
    seen: HashMap<String, f64>,
    cleared_at: f64,
}

impl Default for Lags {
    fn default() -> Self {
        Self {
            since: HashMap::new(),
            seen: HashMap::new(),
            cleared_at: f64::NEG_INFINITY,
        }
    }
}

impl Lags {
    /// A missing table leaves the clock and memory untouched. A failed
    /// reading is evidence of lag, just like a reading without a fresh flag.
    pub(crate) fn fold<E>(
        &mut self,
        thread_id: &str,
        found: &Result<Map, E>,
        clock: &dyn Fn() -> f64,
    ) -> Option<bool> {
        if matches!(found, Ok(row) if matches!(get(row, "table"), Bool(false))) {
            return None;
        }
        let now = clock();
        if matches!(found, Ok(row) if matches!(get(row, "fresh"), Bool(true))) {
            if self.since.remove(thread_id).is_some() {
                self.forget_lags(now);
            }
            return Some(true);
        }
        self.since.entry(thread_id.to_owned()).or_insert(now);
        self.seen.insert(thread_id.to_owned(), now);
        self.forget_lags(now);
        Some(false)
    }

    pub(crate) fn since(&self, id: &str) -> Option<f64> {
        self.since.get(id).copied()
    }

    pub(crate) fn last_seen(&self, id: &str) -> f64 {
        self.seen.get(id).copied().unwrap_or(self.cleared_at)
    }

    pub(crate) fn cleared_at(&self) -> f64 {
        self.cleared_at
    }

    #[cfg(any(test, feature = "soak-probe"))]
    pub(crate) fn sizes(&self) -> (usize, usize) {
        (self.since.len(), self.seen.len())
    }

    /// Past `LAGS_KEPT` conversations seen behind, those seen so longest ago are forgotten, over or not, and until when
    /// one of them was behind is kept instead (`cleared_at`). A conversation behind now and still looked at is
    /// never one of them: when its lag began decides whether it is short.
    fn forget_lags(&mut self, now: f64) {
        let over = self.seen.len().saturating_sub(LAGS_KEPT);
        if over == 0 {
            return;
        }
        let mut seen: Vec<(f64, String)> = self
            .seen
            .iter()
            .filter(|(thread, seen)| {
                !(self.since.contains_key(*thread)
                    && (0.0..LAG_LOOKED_AT).contains(&(now - **seen)))
            })
            .map(|(thread, seen)| (*seen, thread.clone()))
            .collect();
        seen.sort_by(|one, other| one.0.total_cmp(&other.0));
        for (seen, thread) in seen.into_iter().take(over) {
            self.since.remove(&thread);
            self.seen.remove(&thread);
            self.cleared_at = self.cleared_at.max(seen);
        }
    }
}

/// Whether the reading whose column this is says usage is available: only true and false say it. A missing column, null,
/// zero, "" and any other value are no answer.
pub(crate) fn available(said: &Value) -> Option<bool> {
    match said {
        Value::Bool(said) => Some(*said),
        _ => None,
    }
}

/// Each source answer owns its original ordered columns, including unfamiliar ones.
macro_rules! answers {
    ($($name:ident),+) => {$(
        #[derive(Clone, Debug, PartialEq)]
        pub struct $name(Record);
        impl $name {
            pub fn from_row(row: crate::Row) -> Self {
                Self(Record::from_row(row))
            }
            pub fn as_value(&self) -> &Value { self.0.as_value() }
            pub fn as_ref(&self) -> RecordRef<'_> { self.0.as_ref() }
            pub fn into_row(self) -> crate::Row { self.0.into_row() }
        }
    )+};
}
answers!(
    Projection,
    Progress,
    PassedOver,
    ResetHint,
    FailureSnapshot,
    TurnObservation,
    MarkerPresence,
    TaskFacts,
    Activity
);

#[derive(Debug, PartialEq)]
pub enum History<T> {
    NotYetCreated,
    Present(T),
}

impl Projection {
    pub fn fresh_for_launch(&self) -> bool {
        !matches!(self.0.field("table"), Bool(false)) && matches!(self.0.field("fresh"), Bool(true))
    }
}

impl Progress {
    fn reports(&self, field: &str) -> bool {
        truthy(self.0.field(field))
    }
    /// Read as `later_turn` is.
    pub(crate) fn answered(&self) -> bool {
        self.reports("assistant_reply") || self.reports("later_completed")
    }
    /// Missing, null, false, zero, "" and an empty collection all say that no turn came after.
    pub(crate) fn later_turn(&self) -> bool {
        self.reports("later_turn")
    }
}

impl PassedOver {
    /// Only entries that are rows. A list that is missing or no list has none.
    pub(crate) fn passed(&self) -> impl Iterator<Item = RecordRef<'_>> {
        let passed = match self.0.field("passed") {
            Value::Array(passed) => passed.as_slice(),
            _ => &[],
        };
        passed.iter().filter_map(RecordRef::from_value)
    }

    /// How many failed turns the read saw, as it said it: null where it did not.
    pub(crate) fn seen(&self) -> &Value {
        self.0.field("seen")
    }
}

impl ResetHint {
    pub(crate) fn reset_at(&self) -> &Value {
        self.0.field("reset_at")
    }
    pub(crate) fn limit_type(&self) -> &Value {
        self.0.field("limit_type")
    }
}

impl FailureSnapshot {
    pub(crate) fn reset_at(&self) -> &Value {
        self.0.field("reset_at")
    }
}

impl TurnObservation {
    /// Missing, null, false, zero, "" and an empty collection all say the turn was not found.
    pub(crate) fn found(&self) -> bool {
        truthy(self.0.field("found"))
    }

    /// Whether a person wrote into the turn. None is a count that is missing, null or no number: the caller refuses it,
    /// and never takes it for no message.
    pub(crate) fn joined(&self) -> Option<bool> {
        pyval::greater(self.0.field("foreign_user_messages"), &Value::from(0)).ok()
    }

    /// Only a true says that the turn had worked before a person joined it.
    pub(crate) fn worked_before(&self) -> bool {
        matches!(self.0.field("progress_before_foreign"), Bool(true))
    }

    /// Read as `found` is.
    pub(crate) fn progress(&self) -> bool {
        truthy(self.0.field("progress"))
    }

    pub(crate) fn status(&self) -> &Value {
        self.0.field("status")
    }

    /// A later turn that started, as the source says it: a null there is its answer, and only a source with no such
    /// column is asked for one that ended.
    pub(crate) fn followed(&self) -> bool {
        let started = self.0.to_row().get("later_started");
        truthy(started.unwrap_or(self.0.field("later_terminal")))
    }
}

impl TaskFacts {
    pub(crate) fn print(&self) -> &Value {
        self.0.field("print")
    }
    pub(crate) fn tokens(&self) -> &Value {
        self.0.field("tokens")
    }
}

impl MarkerPresence {
    pub fn clear_for_launch(&self) -> bool {
        !truthy(self.0.field("history")) && !truthy(self.0.field("queue"))
    }
}

pub type FailureHistory = History<Vec<TurnRow>>;

impl FailureHistory {
    pub fn from_read(answer: Result<Vec<crate::Row>, Fault>) -> Result<Self, Fault> {
        match answer {
            Err(fault) if fault.class() == "HistoryNotYet" => Ok(Self::NotYetCreated),
            rows => rows.map(|rows| Self::Present(turns(rows))),
        }
    }
}

pub(crate) fn turns(rows: Vec<crate::Row>) -> Vec<TurnRow> {
    rows.into_iter().map(TurnRow::from_row).collect()
}

pub type Readings<'a> = Box<dyn Iterator<Item = Result<Projection, Fault>> + 'a>;

// Keep the default call and its panic boundary on the same signature.
macro_rules! readings {
    ($implement:ident) => {
        $implement! {
            projection, try_projection(thread: &str) -> Projection = Projection::from_row;
            latest, try_latest(thread: &str) -> Option<TurnRow> = |r| r.map(TurnRow::from_row);
            progress, try_progress(thread: &str, after: &Value, after_turn: Option<&str>) -> Progress = Progress::from_row;
            passed_over, try_passed_over(since: f64, before: f64, known: &BTreeSet<String>) -> PassedOver =
                PassedOver::from_row;
            passed_over_remembered, try_passed_over_remembered(since: f64, before: f64, known: &BTreeSet<String>) -> PassedOver =
                PassedOver::from_row;
            reset_hint, try_reset_hint(thread: &str, turn: &str) -> ResetHint = ResetHint::from_row;
            failure_snapshot, try_failure_snapshot(thread: &str, turn: &str) -> FailureSnapshot = FailureSnapshot::from_row;
            turn_observation, try_turn_observation(thread: &str, turn: &str, marker: &str) -> TurnObservation =
                TurnObservation::from_row;
            marker_presence, try_marker_presence(thread: &str, marker: &str) -> MarkerPresence = MarkerPresence::from_row;
            task_facts, try_task_facts(thread: &str, fingerprint: bool, tokens: bool) -> TaskFacts = TaskFacts::from_row;
            stalled_turns, try_stalled_turns(since: f64, quiet: f64, now: f64) -> Vec<TurnRow> = $crate::lags::turns;
            activity, try_activity(threads: &[String], now: f64, booted: &Value) -> Activity = Activity::from_row;
            turn_markers, try_turn_markers(thread: &str, turn: &str, markers: &[String]) -> Vec<String> =
                std::convert::identity;
            turn_progress, try_turn_progress(thread: &str, turn: &str) -> Option<bool> = std::convert::identity;
            project_key, try_project_key(thread: &str) -> Option<String> = std::convert::identity;
            newer_than_engine, try_newer_than_engine(thread: &str, kinds: &BTreeSet<String>, version: &Value) -> bool =
                std::convert::identity;
            taken, try_taken(thread: &str, kinds: &BTreeSet<String>, widened: &BTreeSet<String>) -> bool =
                std::convert::identity;
        }
    };
}
pub(crate) use readings;

macro_rules! defaults {
    ($($old:ident,$typed:ident($($arg:ident:$ty:ty),*) -> $out:ty = $convert:expr;)+) => {$(
        fn $typed(&self, $($arg:$ty),*) -> Result<$out, Fault>{
            self.$old($($arg),*).map($convert).map_err(Fault::from_class)
        }
    )+};
}
pub(crate) use defaults;

macro_rules! source_methods {
    () => {
        crate::lags::readings!(defaults);
        fn try_projections<'a>(&'a self, ids: &'a [String]) -> Readings<'a> {
            Box::new(
                self.projections(ids)
                    .map(|r| r.map(Projection::from_row).map_err(Fault::from_class)),
            )
        }
        fn try_latest_failures(
            &self,
            since: f64,
            needs: &[&str],
            admissible: bool,
            shapes: bool,
        ) -> Result<FailureHistory, Fault> {
            FailureHistory::from_read(
                self.latest_failures(since, needs, admissible, shapes)
                    .map_err(Fault::from_class),
            )
        }
        fn try_detect(&self, row: &TurnRow) -> Result<Option<Detection>, Fault> {
            self.detect(row.as_value())
                .map(|r| r.map(Detection::from_row))
                .map_err(Fault::from_class)
        }
        fn try_admissible(&self, row: &TurnRow) -> Result<Option<Detection>, Fault> {
            self.admissible(row.as_value())
                .map(|r| r.map(Detection::from_row))
                .map_err(Fault::from_class)
        }
        fn try_needing(&self, row: &TurnRow, kinds: &[&str]) -> Result<Option<Detection>, Fault> {
            self.needing(row.as_value(), kinds)
                .map(|r| r.map(Detection::from_row))
                .map_err(Fault::from_class)
        }
    };
}
pub(crate) use source_methods;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::py::row;
    use std::cell::{Cell, RefCell};

    #[test]
    fn only_false_means_no_table_and_only_true_means_fresh() {
        let mut lags = Lags::default();
        let calls = Cell::new(0);
        let now = || {
            calls.set(calls.get() + 1);
            f64::from(calls.get())
        };
        let missing = Ok::<_, Fault>(row(vec![
            ("table", Value::Bool(false)),
            ("fresh", Value::Bool(true)),
        ]));
        assert_eq!(lags.fold("a", &missing, &now), None);
        assert_eq!(calls.get(), 0);
        assert_eq!(lags.sizes(), (0, 0));
        for (index, found) in [
            Err("Exception"),
            Ok(Map::new()),
            Ok(row(vec![
                ("table", Value::Null),
                ("fresh", Value::from(1_i64)),
            ])),
            Ok(row(vec![
                ("table", Value::from(0_i64)),
                ("fresh", Value::from("true")),
            ])),
            Ok(row(vec![("fresh", Value::Bool(false))])),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(lags.fold("a", &found, &now), Some(false));
            assert_eq!(calls.get(), index as i32 + 1);
            assert_eq!(lags.since("a"), Some(1.0));
            assert_eq!(lags.last_seen("a"), (index + 1) as f64);
        }
        assert_eq!(lags.fold("a", &missing, &now), None);
        assert_eq!(lags.since("a"), Some(1.0));
        let fresh = Ok::<_, Fault>(row(vec![("fresh", Value::Bool(true))]));
        assert_eq!(lags.fold("a", &fresh, &now), Some(true));
        assert_eq!(calls.get(), 6);
        assert_eq!(lags.since("a"), None);
        assert_eq!(lags.last_seen("a"), 5.0);
        assert_eq!(lags.sizes(), (0, 1));
    }

    #[test]
    fn each_reading_precedes_its_own_clock_read() {
        let mut lags = Lags::default();
        let log = RefCell::new(Vec::new());
        let read = |id| {
            log.borrow_mut().push(id);
            Err("SourceError")
        };
        let now = || {
            log.borrow_mut().push("clock");
            12.0
        };
        for id in ["a", "b"] {
            assert_eq!(lags.fold(id, &read(id), &now), Some(false));
        }
        assert_eq!(log.into_inner(), ["a", "clock", "b", "clock"]);
    }

    #[test]
    fn active_lags_can_exceed_512_until_the_two_hour_boundary() {
        let mut lags = Lags::default();
        assert_eq!(lags.last_seen("unknown"), f64::NEG_INFINITY);
        for i in 0..=512 {
            lags.fold(&i.to_string(), &Err("Exception"), &|| i as f64);
        }
        assert_eq!(lags.sizes(), (513, 513));
        lags.fold("512", &Err("Exception"), &|| 7199.0);
        assert_eq!(lags.since("0"), Some(0.0));
        lags.fold("512", &Err("Exception"), &|| 7200.0);
        assert_eq!(lags.sizes(), (512, 512));
        assert_eq!(lags.since("0"), None);
        assert_eq!(lags.since("1"), Some(1.0));
        assert_eq!(lags.since("512"), Some(512.0));
        assert_eq!(lags.cleared_at(), 0.0);
        assert_eq!(lags.last_seen("unknown"), 0.0);
    }

    #[test]
    fn a_finished_lag_can_be_forgotten_while_older_active_ones_stay() {
        let mut lags = Lags::default();
        let fresh = Ok::<_, Fault>(row(vec![("fresh", Value::Bool(true))]));
        for i in 0..=512 {
            lags.fold(&i.to_string(), &Err("Exception"), &|| i as f64);
        }
        lags.fold("511", &fresh, &|| 513.0);
        assert_eq!(lags.sizes(), (512, 512));
        assert_eq!(lags.since("0"), Some(0.0));
        assert_eq!(lags.last_seen("0"), 0.0);
        assert_eq!(lags.cleared_at(), 511.0);
        assert_eq!(lags.last_seen("unknown"), 511.0);
    }
}
