//! A continuation queued for when its conversation is opened (v0.6.15-beta, P16's QUEUE_FOR_OPEN)
//! (`engine/foropen.py`).
//!
//! Core keeps it in Codex's queue only while the plug still says so, and 30 days and an hour at most; opened, it has
//! the delivery window like any queued item, and then is taken back as not delivered on open.

use car_machine::domain::record::{Record, Timestamp};
use car_machine::domain::states::may_be_queued;
use car_machine::json::Value;
use car_machine::pyval::{self, Py};
use car_policy::classify::gates::{PASS, PLUGGED, Vector, WAIT, decode_gates, gate};
use car_policy::plug::{Alternative, QueuedRoute, answers::UnloadedAnswer};

use crate::dispatch::Route;
use crate::py::{self, get, with};
use crate::rec::{columns, state_of};
use crate::{Engine, RecordState, Row};

/// The longest a continuation is kept in Codex's queue for when its conversation is opened: 30 days and an hour.
pub const DEFERRED_LONGEST: f64 = 30.0 * 86400.0 + 3600.0;

impl Engine {
    /// `_not_for_open(current, route, sender, client, vector)`: True if a QUEUE_FOR_OPEN or TO_SESSION send waits for
    /// its conversation to be opened, as A11 says.
    pub(crate) fn not_for_open(
        &mut self,
        current: &Row,
        route: Option<&Route>,
        channel: bool,
        client: Option<&str>,
        vector: &mut Vector,
    ) -> Py<bool> {
        let open = route.is_some_and(|route| route.is(Alternative::QueueForOpen));
        let session = route.is_some_and(|route| route.is(Alternative::ToSession));
        if !(open || session) || (!channel && client.is_none()) {
            return Ok(false);
        }
        if open && channel && client.is_some() {
            return Ok(false);
        }
        let reason = if open {
            "notLoaded"
        } else {
            "held_by_other_session"
        };
        vector.set("thread_available", gate(WAIT, reason));
        let poll = self.options.state_poll_seconds;
        self.wait(
            current,
            "waiting_for_loaded_thread",
            Some(reason),
            poll,
            vector,
        )?;
        Ok(true)
    }

    /// `for_open(row)`: whether `row` was sent for its conversation to be opened.
    pub fn for_open(row: &Row) -> Py<bool> {
        let queued = may_be_queued(get(row, "state"), get(row, "queue_id"))?
            || state_of(row) == Some(RecordState::Submitting);
        Ok(queued
            && decode_gates(get(row, "gate_eval")).get("thread_available")
                == Some(&(PASS.to_string(), PLUGGED.to_string())))
    }

    /// `_open_reason(row, loaded, now)`: why a continuation queued for opening is taken back now, or None.
    pub fn open_reason(&mut self, row: &Row, loaded: &Value, now: f64) -> Py<Option<String>> {
        let record = columns(row);
        let key = record.id().or_empty();
        if pyval::is(loaded, "loaded") {
            let first = *self.loaded_since.entry(key.to_owned()).or_insert(now);
            return Ok((now - first >= self.options.delivery_timeout_seconds)
                .then(|| "not_delivered_on_open".to_owned()));
        }
        self.loaded_since.remove(key);
        // The plug is told the time as it is kept. Null, zero and "" are none: the send counts then, and now after it.
        let kept = |which, name| {
            let set = record
                .timestamp(which)
                .arithmetic()
                .is_some_and(py::kept_time);
            set.then(|| get(row, name).clone())
        };
        let since = kept(Timestamp::FirstQueued, "first_queued_at")
            .or_else(|| kept(Timestamp::Submitted, "submitted_at"))
            .unwrap_or(Value::Float(now));
        if now - py::num(&since)? >= DEFERRED_LONGEST || self.plug.is_null() {
            return Ok(Some("window_ended".into()));
        }
        let told = with(
            row,
            vec![("loaded", loaded.clone()), ("queued_since", since)],
        );
        let answer = self
            .plug
            .unloaded_question(Record::from_row(told).as_ref().into());
        if !matches!(answer, UnloadedAnswer::Queued(QueuedRoute::QueueForOpen)) {
            return Ok(Some("window_ended".into()));
        }
        // Kept: the one-second watch looks again only once a poll has passed on the engine's clock.
        self.for_open_seen.insert(key.to_owned(), now);
        Ok(None)
    }

    /// The times kept of continuations queued for opening, `rows` being every recovery waiting or watched: those of one
    /// that cannot be in Codex's queue any more go. A window that ended keeps its own until then, for its item may not
    /// be deleted at the first try.
    pub(crate) fn for_open_kept(&mut self, rows: &[crate::Rec]) {
        if self.loaded_since.is_empty() && self.for_open_seen.is_empty() {
            return;
        }
        // A record whose state cannot be read keeps its times: nothing says that its item has left the queue.
        let queued: std::collections::HashSet<&str> = rows
            .iter()
            .filter(|rec| may_be_queued(rec.field("state"), rec.field("queue_id")).unwrap_or(true))
            .map(crate::Rec::key)
            .collect();
        self.loaded_since
            .retain(|key, _| queued.contains(key.as_str()));
        self.for_open_seen
            .retain(|key, _| queued.contains(key.as_str()));
    }

    /// `_for_open_rests(row)`: whether the one-second watch leaves a continuation queued for opening alone this pass.
    pub fn for_open_rests(&mut self, row: &Row) -> Py<bool> {
        let record = columns(row);
        let Some(seen) = self.for_open_seen.get(record.id().or_empty()).copied() else {
            return Ok(false);
        };
        let age = self.now() - seen;
        if !(0.0..self.options.state_poll_seconds).contains(&age) || !Engine::for_open(row)? {
            return Ok(false);
        }
        let settings = self.store.try_session().map_err(|error| error.class())?;
        Ok(settings.enabled().coerced()
            && !self.observing_now(&settings)
            && !record.cancel_requested().coerced()
            && self.store.thread_enabled(record.thread_id().or_empty())?)
    }
}
