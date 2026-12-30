//! The guards and the waits of v0.6.11, as the engine asks them: each reads nothing at the defaults
//! (`engine/guard.py`).
//!
//! When an interruption is detected, `detected_facts` takes what the two guards keep on its record and
//! `detection_wait` says how long it waits before its first look. When the recovery falls due, `guarded` takes the
//! task's digest again: under Hold a change keeps the record for a person (the store's `hold_changed`); under Tell it
//! goes on and its continuation's notice says the task changed. Neither guard sends anything or makes anything sooner.

use car_machine::json::{Map, Value};
use car_machine::lax::FaultKind;
use car_machine::pyval::Py;
use car_policy::classify::gates::{HELD, Vector, WAIT, gate};
use car_policy::classify::{guards, ladder};

use crate::py::{self, get, row};
use crate::rec::columns;
use crate::seam::TaskFacts;
use crate::{Engine, Row};

/// The digest a guard keeps: what the source found where it is one, else the word for a task that could not be read.
fn kept_print(found: Option<&Value>) -> Value {
    found
        .filter(|found| guards::is_print(found))
        .cloned()
        .unwrap_or_else(|| Value::from(guards::UNREADABLE))
}

impl Engine {
    /// `draw()`: a number in [0, 1) for jitter - asked only when jitter is on.
    pub fn draw(&mut self) -> f64 {
        (self.draw_source)()
    }

    /// `_next_attempt(thread_id, turn_id, owner)`: which attempt at its task an interruption is.
    fn next_attempt(&self, thread_id: &str, turn_id: &str, owner: Option<&str>) -> Py<Value> {
        for row in self.claimed(thread_id)? {
            let claimed = columns(&row);
            if claimed.recovery_turn_id().as_str() == Some(turn_id)
                || owner.is_some_and(|owner| claimed.id().as_str() == Some(owner))
            {
                return match claimed.recovery_attempts().required() {
                    Ok(attempts) => attempts
                        .checked_add(1)
                        .map(Value::from)
                        .ok_or(FaultKind::NumberOverflow.class()),
                    Err(odd) => py::plus_one(odd),
                };
            }
        }
        Ok(Value::from(1))
    }

    /// `detection_wait(category, ...)`: how long a temporary failure waits once detected.
    pub fn detection_wait(
        &mut self,
        category: &str,
        thread_id: &str,
        turn_id: &str,
        owner: Option<&str>,
        retry_after: &Value,
    ) -> Py<f64> {
        let values = self.policy();
        let mut delay = if ladder::walks(&values) {
            let attempt = self.next_attempt(thread_id, turn_id, owner)?;
            Value::from(ladder::wait_before(
                &values,
                &attempt,
                &Value::from(category),
            )?)
        } else {
            self.first_delay(category)
        };
        if let Value::Int(after) = retry_after
            && car_machine::pyval::greater(retry_after, &delay)?
        {
            delay = Value::Int(after.clone());
        }
        if self.jitters() {
            let draw = self.draw();
            delay = ladder::jittered(&delay, &self.policy(), &Value::Float(draw))?;
        }
        py::num(&delay)
    }

    /// `detected_facts(thread_id)`: what the guards keep on a new record - each None while its guard is off.
    pub fn detected_facts(&self, thread_id: &str) -> Map {
        let values = self.policy();
        let (watch, count) = (
            guards::watches_task(&values),
            guards::counts_tokens(&values),
        );
        if !(watch || count) {
            return row(vec![
                ("task_print", Value::Null),
                ("context_tokens", Value::Null),
            ]);
        }
        // A read that failed is kept as unreadable, as one that names no digest is. Neither is a task unchanged.
        let facts = self.source.try_task_facts(thread_id, watch, count).ok();
        let task_print = if watch {
            kept_print(facts.as_ref().map(TaskFacts::print))
        } else {
            Value::Null
        };
        let context_tokens = facts
            .filter(|_| count)
            .and_then(|facts| guards::tokens(facts.tokens()))
            .map_or(Value::Null, Value::from);
        row(vec![
            ("task_print", task_print),
            ("context_tokens", context_tokens),
        ])
    }

    /// `_told_of(row)`: what the notice of a continuation just sent adds - that its task changed, under Tell.
    pub(crate) fn told_of(&mut self, row: &Row) -> Map {
        if !self.told.remove(columns(row).id().or_empty()) {
            return Map::new();
        }
        py::row(vec![("task_changed", Value::Bool(true))])
    }

    /// `_guarded(row, vector, now)`: at the moment of sending, True if the task-changed guard held this record.
    pub(crate) fn guarded(&mut self, row: &Row, vector: &mut Vector, now: f64) -> Py<bool> {
        let values = self.policy();
        let record = columns(row);
        // Only a record that kept no digest is let by. Any other value, an empty text too, is compared.
        if !guards::watches_task(&values) || record.task_print().absent() {
            return Ok(false);
        }
        let thread = record.thread_id().or_empty();
        let facts = self.source.try_task_facts(thread, true, false).ok();
        let found = facts.as_ref().map(TaskFacts::print);
        if !guards::changed(get(row, "task_print"), found.unwrap_or(&Value::Null)) {
            return Ok(false);
        }
        let key = record.id().or_empty();
        if guards::task_mode(&values) == "tell" {
            if !self.told.contains(key) {
                if self.told.len() > 1024 {
                    self.told.clear();
                }
                self.told.insert(key.to_owned());
                self.log(Some(thread), "task_changed_told", Value::Null);
            }
            return Ok(false);
        }
        if self.store.hold_changed(key, &kept_print(found), now)? {
            vector.set("consent", gate(WAIT, HELD));
            self.store.record_gates(key, vector, now)?;
            self.log(
                Some(thread),
                &format!("held_by_guard_{}", guards::TASK_HOLD),
                Value::Null,
            );
            let detail = py::row(vec![
                ("hold", Value::from(guards::TASK_HOLD)),
                ("state", Value::from("held")),
            ]);
            self.announce("interruption", row, detail);
        }
        // A record that could not be held has moved, and sends nothing on this tick either.
        Ok(true)
    }
}
