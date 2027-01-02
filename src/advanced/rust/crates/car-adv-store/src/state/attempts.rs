//! What this process saw at each claim it made: the identity every later answer about that try is held to.
//!
//! A record's row says that it was claimed, not by whom. Core claims, looks, launches and tells what came of it in
//! one go, in one process, so what is kept here is the try the answer is about: a look that stalled while another
//! process took the record over still names its own claim and finds that the row holds another. Nothing of it is
//! written: a process that ended has no answer to give, and its claim stays paid.
use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use car_machine::json::Value;
use rusqlite::Connection;

use super::errors::{Error, Result};
use super::schema::ATTACHED;
use super::session::AdvancedState;
use super::sql::{self, float};

/// Far more than are ever out at once. The oldest goes first, and one forgotten is refused, never taken for another.
const MOST: usize = 512;

#[derive(Clone)]
struct Attempt {
    claimed_at: f64,
    /// `claimed_at` before this claim: what a refund puts back.
    previous: Value,
    /// `meta.generation` and the capability's `since`, read under the claim's own lock.
    permission: Vec<Value>,
    /// The unit this claim paid, and how long its return waits.
    paid: Option<(i64, f64)>,
}

#[derive(Default)]
pub(super) struct Attempts(Mutex<VecDeque<(Value, Attempt)>>);

impl Attempts {
    fn with<T>(&self, change: impl FnOnce(&mut VecDeque<(Value, Attempt)>) -> T) -> T {
        change(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// What became of a claim handed back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Back {
    /// It was not this try's to hand back: nothing changed.
    No,
    /// It waits again.
    Waiting,
    /// Its permission had been withdrawn: it ended.
    Ended,
}

fn permission(db: &Connection, capability: &Value) -> Result<Vec<Value>> {
    Ok(sql::first(
        db,
        &format!(
            "SELECT m.generation, a.state, a.since FROM {ATTACHED}.meta m
             LEFT JOIN {ATTACHED}.arming a ON a.capability=?"
        ),
        std::slice::from_ref(capability),
    )?
    .unwrap_or_default())
}

impl AdvancedState {
    /// A claim of `key` begun on core's connection, under its lock.
    pub(super) fn attempt_begun(
        &self,
        db: &Connection,
        key: &Value,
        capability: &Value,
        now: f64,
        previous: Value,
    ) -> Result<()> {
        let attempt = Attempt {
            claimed_at: now,
            previous,
            permission: permission(db, capability)?,
            paid: None,
        };
        self.attempts.with(|kept| {
            kept.retain(|(held, _)| held != key);
            if kept.len() >= MOST {
                kept.pop_front();
            }
            kept.push_back((key.clone(), attempt));
        });
        Ok(())
    }

    /// The unit `unit` paid for the claim just begun, and the wait `delay` its return would have.
    pub(crate) fn attempt_paid(&self, key: &Value, unit: i64, delay: f64) {
        self.attempts.with(|kept| {
            if let Some((_, attempt)) = kept.iter_mut().find(|(held, _)| held == key) {
                attempt.paid = Some((unit, delay));
            }
        });
    }

    /// This process's own try of `key`, where the row still holds that very claim. The time alone does not say so: a
    /// clock set back gives two claims one time, and their units differ.
    fn attempt(&self, db: &Connection, schema: &str, key: &Value) -> Result<Option<Attempt>> {
        let Some(attempt) = self.attempts.with(|kept| {
            kept.iter()
                .find(|(held, _)| held == key)
                .map(|(_, attempt)| attempt.clone())
        }) else {
            return Ok(None);
        };
        let row = sql::first(
            db,
            &format!(
                "SELECT (SELECT max(spend_id) FROM {schema}.spend WHERE capability=r.capability
                 AND thread_id=r.thread_id AND at=r.claimed_at AND interruption_id IS NULL)
                 FROM {schema}.records r WHERE record_id=? AND state='in_flight' AND claimed_at=? AND queue_id IS NULL"
            ),
            &[key.clone(), float(attempt.claimed_at)],
        )?;
        Ok(row
            .filter(|row| match attempt.paid {
                Some((unit, _)) => row[0] == Value::from(unit),
                None => true,
            })
            .map(|_| attempt))
    }

    /// Whether `movement` is a word about another's claim. "superseded" is said by the look before a launch alone, so
    /// of a record in flight only the try that claimed it may say it; what was seen of the message itself (delivered,
    /// handed over, unproven, withdrawn) is true whoever tells it, and settles a claim whose process ended.
    pub(super) fn of_another(&self, db: &Connection, key: &Value, movement: &str) -> Result<bool> {
        Ok(movement == "superseded"
            && self.attempt(db, "main", key)?.is_none()
            && sql::exists(
                db,
                "SELECT 1 FROM records WHERE record_id=? AND state='in_flight'",
                std::slice::from_ref(key),
            )?)
    }

    /// Whether the launch of `key` may go on: the row holds this process's own claim, and the choices it was claimed
    /// under have not moved since - not even away and back.
    pub(crate) fn attempt_stands(
        &self,
        db: &Connection,
        key: &Value,
        capability: &Value,
    ) -> Result<bool> {
        Ok(match self.attempt(db, ATTACHED, key)? {
            Some(attempt) => attempt.permission == permission(db, capability)?,
            None => false,
        })
    }

    /// A try core says never left, handed back in the transaction that clears its launch stamp: refunded where
    /// `refund`, else still paid. The start of its wait is left as it was, or, refunded, is this moment.
    pub(super) fn hand_back(
        &self,
        db: &Connection,
        key: &Value,
        now: f64,
        refund: bool,
    ) -> Result<Back> {
        let Some(attempt) = self.attempt(db, "main", key)? else {
            return Ok(Back::No);
        };
        let restored = match attempt.paid.filter(|_| refund) {
            Some((unit, delay)) => {
                let removed = sql::exec(
                    db,
                    "DELETE FROM spend WHERE spend_id=?",
                    &[Value::from(unit)],
                )?;
                sql::exec(
                    db,
                    "INSERT INTO options(capability,choice,value) VALUES (?,'units',1)
                     ON CONFLICT(capability,choice) DO UPDATE SET value=value+1",
                    &[sql::string(super::spend::RETURNED)],
                )?;
                // Older readers charge max(claims,1) whenever claimed_at is present.
                // Restore the previous debit or clear both together.
                removed
                    * sql::exec(
                        db,
                        "UPDATE records SET state='waiting',claims=claims-1,
                        claimed_at=CASE WHEN claims>1 THEN ?3 END,created_at=?1,finished_at=?1+?2
                        WHERE record_id=?4 AND state='in_flight' AND claims>0",
                        &[float(now), float(delay), attempt.previous, key.clone()],
                    )?
            }
            None => super::unlaunched::wait(db, key)?,
        };
        if restored != 1 {
            return Err(Error::state("incomplete claim return"));
        }
        Ok(if super::unlaunched::end_withdrawn(db, key, now)? {
            Back::Ended
        } else {
            Back::Waiting
        })
    }
}
