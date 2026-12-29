//! One Cloud failure owns one generic record. The only way to put it in
//! flight is the attached claim below. A committed claim is never reusable.
use super::{
    AdvancedState, Error, Result,
    ask::RegistryAsked,
    cloud_schema,
    schema::ATTACHED,
    spend,
    sql::{float, int, string},
};
use car_adv_policy::cloud::{ID, REVISION, Scope};
use car_machine::{
    domain::ids,
    hash::{hex, sha256},
};
use rusqlite::{Connection, params};

const DAY: i64 = 86400;
const PER_SCOPE: i64 = 256;
const TOTAL: i64 = 4096;

#[derive(Clone, Copy)]
pub struct Occurrence<'a> {
    pub scope: &'a Scope,
    pub thread: &'a str,
    pub turn: &'a str,
    pub failed_at: i64,
    pub blocked_at: i64,
    pub reset_at: Option<i64>,
}

impl Occurrence<'_> {
    pub fn id(&self) -> Option<String> {
        if !(1..=128).contains(&self.turn.len())
            || !self
                .turn
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':'))
            || self.thread.len() != 36
            || !ids::is_uuid(&string(self.thread))
        {
            return None;
        }
        let encoded = [
            b"cloud-occurrence-v1\0".as_slice(),
            self.scope.digest().as_bytes(),
            b"\0",
            self.thread.as_bytes(),
            b"\0",
            self.turn.as_bytes(),
        ]
        .concat();
        Some(hex(&sha256(&encoded)))
    }
}

#[derive(Debug, Eq, PartialEq)]
pub enum Admission {
    Added(String),
    Duplicate,
    CoverageLimited,
    Invalid,
}

#[derive(Debug, Eq, PartialEq)]
pub enum Stage {
    LimitSeen,
    ResetKnown,
    Claimed,
    Cancelled,
    SubmissionUnknown,
}

#[derive(Debug, Eq, PartialEq)]
pub struct Recovery {
    pub id: String,
    pub thread: String,
    pub failed_at: i64,
    pub blocked_at: i64,
    pub reset_at: Option<i64>,
    pub state: Stage,
    pub claimed_at: Option<i64>,
    pub ended_at: Option<i64>,
}

fn exactly_one(changed: usize) -> Result<()> {
    if changed != 1 {
        return Err(Error::state("inconsistent Cloud recovery record"));
    }
    Ok(())
}

// Reserve space for every active row to finish, even at capacity. Keep
// terminal guards for at least twice the one-day admission horizon.
fn room(db: &Connection, scope: &str, now: i64) -> Result<bool> {
    if db
        .prepare(
            "SELECT 1 FROM sqliteCloud_recoveries
         WHERE scope=? AND ended_at IS NULL LIMIT 1 OFFSET ?",
        )?
        .exists(params![scope, PER_SCOPE - 1])?
    {
        return Ok(false);
    }
    let (count,): (i64,) =
        db.query_row("SELECT count(*) FROM sqliteCloud_recoveries", [], |row| {
            row.try_into()
        })?;
    let cutoff = now - if count >= TOTAL { 2 * DAY } else { 30 * DAY };
    db.execute(
        "DELETE FROM records WHERE capability=? AND state IN ('finished','cancelled') AND record_id IN
        (SELECT record_id FROM sqliteCloud_recoveries WHERE ended_at<?)",
        params![ID,cutoff],
    )?;
    let removed = db.execute(
        "DELETE FROM sqliteCloud_recoveries WHERE ended_at<?",
        [cutoff],
    )?;
    Ok(count - (removed as i64) < TOTAL)
}

impl AdvancedState {
    pub fn observe_cloud(&self, item: &Occurrence<'_>, now: i64) -> Result<Admission> {
        let Some(id) = item.id() else {
            return Ok(Admission::Invalid);
        };
        if item.failed_at <= 0
            || !(0..=DAY).contains(&now.saturating_sub(item.failed_at))
            || !(1..=now).contains(&item.blocked_at)
            || item.reset_at.is_some_and(|at| at <= 0)
        {
            return Ok(Admission::Invalid);
        }
        self.writing(|db| {
            cloud_schema::ensure(db)?;
            let mut exists = db.prepare(
                "SELECT 1 FROM records WHERE record_id=?1
                 UNION ALL SELECT 1 FROM sqliteCloud_recoveries WHERE record_id=?1",
            )?;
            if exists.exists([&id])? {
                // A later reset may postpone a check. Never reopen a closed row.
                if let Some(reset) = item.reset_at {
                    db.execute(
                        "UPDATE sqliteCloud_recoveries
                         SET stage='reset_known',reset_at=?,blocked_at=max(blocked_at,?)
                         WHERE record_id=? AND stage IN ('limit_seen','reset_known')
                         AND (reset_at IS NULL OR reset_at<?)",
                        params![reset, item.blocked_at, id, reset],
                    )?;
                }
                return Ok(Admission::Duplicate);
            }
            if !room(db, item.scope.digest(), now)? {
                let empty = &car_machine::json::NULL;
                self.note_in(
                    db,
                    now as f64,
                    &string("cloud.coverage_limited"),
                    &string(ID),
                    empty,
                    empty,
                    empty,
                    empty,
                )?;
                return Ok(Admission::CoverageLimited);
            }
            db.execute(
                "INSERT INTO records(record_id,capability,thread_id,state,created_at,claims)
                 VALUES (?,?,?,'waiting',?,0)",
                params![id, ID, item.thread, now],
            )?;
            let stage = if item.reset_at.is_some() {
                "reset_known"
            } else {
                "limit_seen"
            };
            db.execute(
                "INSERT INTO sqliteCloud_recoveries
                 (record_id,scope,thread_id,turn_id,failed_at,blocked_at,reset_at,revision,stage)
                 VALUES (?,?,?,?,?,?,?,?,?)",
                params![
                    id,
                    item.scope.digest(),
                    item.thread,
                    item.turn,
                    item.failed_at,
                    item.blocked_at,
                    item.reset_at,
                    REVISION,
                    stage
                ],
            )?;
            Ok(Admission::Added(id))
        })
    }

    pub fn cloud_rows(&self, scope: &Scope) -> Result<Vec<Recovery>> {
        self.read(|db| {
            let Some(db) = db else { return Ok(vec![]) };
            if !cloud_schema::present(db)? {
                return Ok(vec![]);
            }
            let mut stmt = db.prepare(
                "SELECT record_id,thread_id,failed_at,blocked_at,reset_at,stage,claimed_at,ended_at
                FROM sqliteCloud_recoveries WHERE scope=? ORDER BY failed_at,thread_id,record_id",
            )?;
            let mut rows = stmt.query([scope.digest()])?;
            let mut result = Vec::new();
            while let Some(row) = rows.next()? {
                let (id, thread, failed_at, blocked_at, reset_at, stage, claimed_at, ended_at): (
                    _,
                    _,
                    _,
                    _,
                    _,
                    String,
                    _,
                    _,
                ) = row.try_into()?;
                let state = match stage.as_str() {
                    "limit_seen" => Stage::LimitSeen,
                    "reset_known" => Stage::ResetKnown,
                    "claimed" => Stage::Claimed,
                    "cancelled" => Stage::Cancelled,
                    "submission_unknown" => Stage::SubmissionUnknown,
                    _ => return Err(Error::state("invalid Cloud recovery stage")),
                };
                result.push(Recovery {
                    id,
                    thread,
                    failed_at,
                    blocked_at,
                    reset_at,
                    state,
                    claimed_at,
                    ended_at,
                });
            }
            Ok(result)
        })
    }

    pub fn cancel_cloud(&self, id: &str, now: i64) -> Result<bool> {
        self.transaction(false, |db| {
            let Some(db) = db else { return Ok(false) };
            if !cloud_schema::present(db)? {
                return Ok(false);
            }
            let changed = db.execute(
                "UPDATE sqliteCloud_recoveries SET stage='cancelled',ended_at=?
                 WHERE record_id=? AND stage IN ('limit_seen','reset_known') AND failed_at<=?",
                params![now, id, now],
            )?;
            if changed == 0 {
                return Ok(false);
            }
            exactly_one(db.execute(
                "UPDATE records SET state='cancelled',finished_at=?
                 WHERE record_id=? AND capability=? AND state='waiting' AND claims=0",
                params![now, id, ID],
            )?)?;
            Ok(true)
        })
    }

    /// Called once at exclusive watcher startup before any new claims.
    pub fn recover_cloud(&self, now: i64) -> Result<usize> {
        self.transaction(false, |db| {
            let Some(db) = db else { return Ok(0) };
            if !cloud_schema::present(db)? {
                return Ok(0);
            }
            let records = db.execute(
                "UPDATE records SET state='finished',finished_at=max(?,claimed_at)
                 WHERE capability=? AND state='in_flight' AND record_id IN
                 (SELECT record_id FROM sqliteCloud_recoveries WHERE stage='claimed')",
                params![now, ID],
            )?;
            let changed = db.execute(
                "UPDATE sqliteCloud_recoveries SET stage='submission_unknown',ended_at=max(?,claimed_at)
                 WHERE stage='claimed'",
                [now],
            )?;
            if records != changed {
                return Err(Error::state("inconsistent Cloud recovery record"));
            }
            Ok(changed)
        })
    }

    /// Reservation only. The caller owns the transaction with the core guards
    /// and must roll it back on any error. No operation here starts a child.
    pub fn claim_cloud(&self, db: &Connection, item: &Occurrence<'_>, now: i64) -> Result<bool> {
        let Some(key) = item.id() else {
            return Ok(false);
        };
        if db.is_autocommit() || !self.attach(db)? {
            return Ok(false);
        }
        let capability = string(ID);
        let Some(def) = self.registry.get_value(&capability) else {
            return Ok(false);
        };
        if !cloud_schema::attached(db)? {
            return Ok(false);
        }
        let mut eligible = db.prepare(
            "SELECT 1 FROM advanced.sqliteCloud_recoveries c
            JOIN advanced.records r ON r.record_id=c.record_id AND r.thread_id=c.thread_id
            JOIN advanced.arming a ON a.capability=r.capability
            WHERE c.record_id=? AND c.scope=? AND c.thread_id=? AND c.turn_id=? AND c.failed_at=?
              AND c.stage='reset_known' AND c.reset_at=? AND c.blocked_at=? AND c.reset_at>=c.blocked_at AND c.reset_at<=?
              AND r.capability=? AND r.claims=0 AND a.state='armed' AND a.statement_revision=c.revision AND c.revision=?
              AND NOT EXISTS(SELECT 1 FROM advanced.spend WHERE capability=r.capability AND at>?)"
        )?;
        if !eligible.exists(params![
            key,
            item.scope.digest(),
            item.thread,
            item.turn,
            item.failed_at,
            item.reset_at,
            item.blocked_at,
            now.saturating_sub(15),
            ID,
            REVISION,
            now.saturating_sub(150)
        ])? {
            return Ok(false);
        }
        let (hourly,): (i64,) =
            db.query_row("SELECT global_hourly FROM advanced.meta", [], |row| {
                row.try_into()
            })?;
        let thread = string(item.thread);
        let counts = spend::counts(db, ATTACHED, &capability, &thread, now as f64, &[])?;
        if crate::ledger::ceiling_reached(&counts, def, &int(hourly), false)?.is_some()
            || !self.claim_waiting(db, &string(&key), now as f64, false, true)?
        {
            return Ok(false);
        }
        exactly_one(db.execute(
            "UPDATE advanced.sqliteCloud_recoveries SET stage='claimed',claimed_at=?
             WHERE record_id=? AND stage='reset_known'",
            params![now, key],
        )?)?;
        self.record_spend(
            db,
            ATTACHED,
            &capability,
            &thread,
            &car_machine::json::NULL,
            &float(now as f64),
        )?;
        Ok(true)
    }
}
