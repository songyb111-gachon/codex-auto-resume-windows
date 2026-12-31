//! One Cloud failure owns one generic record. The only way to put it in
//! flight is the attached claim below. A committed claim is never reusable.
//!
//! A failure is either named by its turn (`Occurrence`), which no reader can do today, or known by its time alone
//! (`cloud_time::Stopped`). The second kind has no turn: its record is named by the conversation and the closed time, so
//! that one closed time gives one permission, whatever touches the conversation meanwhile. In its row `failed_at` is the
//! last activity, `blocked_at` the first closed reading, and `reset_at` the first open one that was seen.
use super::{
    AdvancedState, Error, Result,
    ask::RegistryAsked,
    cloud_schema,
    schema::ATTACHED,
    spend,
    sql::{float, int, string},
};
use car_adv_machine::contracts::Membership;
use car_adv_policy::{
    cloud::{ID, REVISION, Scope},
    cloud_time::{Due, HORIZON, History, Reading, Stopped},
};
use car_machine::{
    domain::ids,
    hash::{hex, sha256},
};
use rusqlite::{Connection, params};

pub use cloud_schema::Stage;

const DAY: i64 = 86400;
const PER_SCOPE: i64 = 256;
const TOTAL: i64 = 4096;

#[derive(Clone, Copy, Eq, PartialEq)]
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
            || !thread_shape(self.thread)
        {
            return None;
        }
        Some(named(
            "cloud-occurrence-v1",
            self.scope.digest(),
            self.thread,
            self.turn,
        ))
    }
}

fn named(kind: &str, scope: &str, thread: &str, what: &str) -> String {
    hex(&sha256([kind, scope, thread, what].join("\0").as_bytes()))
}

/// The record a conversation has for one closed time.
pub fn stopped_id(stopped: &Stopped) -> String {
    let closed = closed_time(stopped);
    named(
        "cloud-closed-time-v1",
        stopped.scope(),
        stopped.thread(),
        &closed,
    )
}

/// What stands where a turn's id would.
fn closed_time(stopped: &Stopped) -> String {
    format!("closed-at:{}", stopped.closed_at())
}

#[derive(Debug, Eq, PartialEq)]
pub enum Admission {
    Added(String),
    Duplicate,
    CoverageLimited,
    Invalid,
}

/// The arming a decision was taken under. A claim under another one is refused.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Armed {
    pub generation: i64,
    pub since: f64,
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

/// Bound to the latest structural failure, usage return and arming snapshot.
/// No production constructor until both Cloud measurements are available.
pub struct ClaimAdmission<'a> {
    item: &'a Occurrence<'a>,
    failure: car_adv_policy::cloud_failure::Decision,
    returned_at: Option<i64>,
    generation: i64,
    since: f64,
}

#[cfg(test)]
#[path = "../../tests/cloud_store/claims.rs"]
mod tests;

/// What a record is admitted and claimed by. In `turn` stands the turn's id, or the closed time.
struct Row<'a> {
    id: String,
    scope: &'a str,
    thread: &'a str,
    turn: &'a str,
    failed_at: i64,
    blocked_at: i64,
    reset_at: Option<i64>,
}

fn thread_shape(thread: &str) -> bool {
    thread.len() == 36 && ids::is_uuid(&string(thread))
}

/// Nothing from before the switch was turned on counts.
fn armed_before(db: &Connection, at: i64) -> Result<bool> {
    Ok(db
        .prepare(
            "SELECT 1 FROM arming WHERE capability=? AND state='armed'
             AND statement_revision=? AND since<=?",
        )?
        .exists(params![ID, REVISION, at])?)
}

fn exactly_one(changed: usize) -> Result<()> {
    if changed != 1 {
        return Err(Error::state("inconsistent Cloud recovery record"));
    }
    Ok(())
}

// Reserve space for every active row to finish, even at capacity. Keep
// terminal guards for longer than anything is admitted after its last activity.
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
    let cutoff = now
        - if count >= TOTAL {
            HORIZON + DAY
        } else {
            30 * DAY
        };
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

// Arming changes and cancellations commit together, including when a
// second activation has the same timestamp and statement revision.
pub(super) fn end_pending(db: &Connection, now: f64) -> Result<()> {
    cloud_schema::forget(db)?;
    if !cloud_schema::present(db)? {
        return Ok(());
    }
    let closed = db.execute(
        "UPDATE records SET state='cancelled',finished_at=max(?,created_at)
         WHERE capability=? AND state='waiting' AND claims=0 AND record_id IN
         (SELECT record_id FROM sqliteCloud_recoveries WHERE stage IN ('limit_seen','reset_known'))",
        params![now, ID],
    )?;
    let ended = db.execute(
        "UPDATE sqliteCloud_recoveries SET stage='cancelled', ended_at=max(?,failed_at)
         WHERE stage IN ('limit_seen','reset_known')",
        [now as i64],
    )?;
    if closed != ended {
        return Err(Error::state("inconsistent Cloud recovery record"));
    }
    Ok(())
}

impl AdvancedState {
    pub fn observe_cloud(&self, item: &Occurrence<'_>, now: i64) -> Result<Admission> {
        let Some(id) = item.id() else {
            return Ok(Admission::Invalid);
        };
        if !self.registry.contains_capability(ID)
            || item.failed_at <= 0
            || !(0..=DAY).contains(&now.saturating_sub(item.failed_at))
            || !(1..=now).contains(&item.blocked_at)
            || item.reset_at.is_some_and(|at| at <= 0)
        {
            return Ok(Admission::Invalid);
        }
        self.transaction(false, |db| {
            let Some(db) = db else {
                return Ok(Admission::Invalid);
            };
            if !armed_before(db, item.failed_at)? {
                return Ok(Admission::Invalid);
            }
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
            self.admit_cloud(
                db,
                &Row {
                    id,
                    scope: item.scope.digest(),
                    thread: item.thread,
                    turn: item.turn,
                    failed_at: item.failed_at,
                    blocked_at: item.blocked_at,
                    reset_at: item.reset_at,
                },
                now,
            )
        })
    }

    fn admit_cloud(&self, db: &Connection, row: &Row<'_>, now: i64) -> Result<Admission> {
        if !room(db, row.scope, now)? {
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
            params![row.id, ID, row.thread, now],
        )?;
        let stage = if row.reset_at.is_some() {
            Stage::ResetKnown
        } else {
            Stage::LimitSeen
        };
        db.execute(
            "INSERT INTO sqliteCloud_recoveries
             (record_id,scope,thread_id,turn_id,failed_at,blocked_at,reset_at,revision,stage)
             VALUES (?,?,?,?,?,?,?,?,?)",
            params![
                row.id,
                row.scope,
                row.thread,
                row.turn,
                row.failed_at,
                row.blocked_at,
                row.reset_at,
                REVISION,
                stage.as_str()
            ],
        )?;
        Ok(Admission::Added(row.id.clone()))
    }

    /// Keep one more usage reading. Nothing is kept while the switch is off, and turning it off forgets them all.
    pub fn note_cloud_usage(&self, reading: Reading) -> Result<History> {
        if !self.registry.contains_capability(ID) {
            return Ok(History::default());
        }
        self.transaction(false, |db| {
            let Some(db) = db else {
                return Ok(History::default());
            };
            if !armed_before(db, reading.at)? {
                return Ok(History::default());
            }
            let mut history = cloud_schema::history(db)?;
            history.read(reading);
            cloud_schema::keep(db, &history)?;
            Ok(history)
        })
    }

    pub fn cloud_usage(&self) -> Result<History> {
        self.read(|db| db.map_or_else(|| Ok(History::default()), cloud_schema::history))
    }

    /// The arming in force, for a decision that ends in a claim.
    pub fn cloud_armed(&self) -> Result<Option<Armed>> {
        self.read(|db| {
            let Some(db) = db else { return Ok(None) };
            let mut stmt = db.prepare(
                "SELECT generation,since FROM meta,arming
                 WHERE capability=? AND state='armed' AND statement_revision=?",
            )?;
            let mut rows = stmt.query(params![ID, REVISION])?;
            Ok(match rows.next()? {
                Some(row) => {
                    let (generation, since) = row.try_into()?;
                    Some(Armed { generation, since })
                }
                None => None,
            })
        })
    }

    /// A conversation that stands still by the time alone. `Duplicate`: this closed time or this last activity has its
    /// record. While that one still waits it takes the newer activity and the opening, and an ended one stays ended.
    pub fn observe_stopped(&self, stopped: &Stopped, now: i64) -> Result<Admission> {
        let (updated, closed) = (stopped.updated_at(), stopped.closed_at());
        if !self.registry.contains_capability(ID)
            || !thread_shape(stopped.thread())
            || updated <= 0
            || !(0..=HORIZON).contains(&now.saturating_sub(updated))
            || !(1..=now).contains(&closed)
            || stopped
                .opened_at()
                .is_some_and(|at| !(closed..=now).contains(&at))
        {
            return Ok(Admission::Invalid);
        }
        self.transaction(false, |db| {
            let Some(db) = db else {
                return Ok(Admission::Invalid);
            };
            if !armed_before(db, updated)? {
                return Ok(Admission::Invalid);
            }
            cloud_schema::ensure(db)?;
            let id = stopped_id(stopped);
            db.execute(
                "UPDATE sqliteCloud_recoveries SET failed_at=max(failed_at,?1),reset_at=coalesce(reset_at,?2),
                 stage=CASE WHEN reset_at IS NULL AND ?2 IS NULL THEN stage ELSE 'reset_known' END
                 WHERE record_id=?3 AND stage IN ('limit_seen','reset_known')",
                params![updated, stopped.opened_at(), id],
            )?;
            if db
                .prepare(
                    "SELECT 1 FROM records WHERE record_id=?1 UNION ALL
                     SELECT 1 FROM sqliteCloud_recoveries
                     WHERE record_id=?1 OR (scope=?2 AND thread_id=?3 AND failed_at=?4)",
                )?
                .exists(params![id, stopped.scope(), stopped.thread(), updated])?
            {
                return Ok(Admission::Duplicate);
            }
            self.admit_cloud(
                db,
                &Row {
                    id,
                    scope: stopped.scope(),
                    thread: stopped.thread(),
                    turn: &closed_time(stopped),
                    failed_at: updated,
                    blocked_at: closed,
                    reset_at: stopped.opened_at(),
                },
                now,
            )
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
                let state = Stage::parse(&stage)?;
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

    /// What was seen of a claimed row, or how it ended. False where its stage does not allow it. An end is never left
    /// again, so no answer of the sender is a permission to send once more.
    pub fn move_cloud(&self, id: &str, stage: Stage, now: i64) -> Result<bool> {
        self.transaction(false, |db| {
            let Some(db) = db else { return Ok(false) };
            if !cloud_schema::present(db)? {
                return Ok(false);
            }
            let mut stmt =
                db.prepare("SELECT stage FROM sqliteCloud_recoveries WHERE record_id=?")?;
            let mut rows = stmt.query([id])?;
            let Some(row) = rows.next()? else {
                return Ok(false);
            };
            if !stage.follows(Stage::parse(&row.get::<_, String>(0)?)?) {
                return Ok(false);
            }
            let ends = stage.ends();
            exactly_one(db.execute(
                "UPDATE sqliteCloud_recoveries SET stage=?,
                 ended_at=CASE WHEN ? THEN max(?,claimed_at) END WHERE record_id=?",
                params![stage.as_str(), ends, now, id],
            )?)?;
            if ends {
                exactly_one(db.execute(
                    "UPDATE records SET state='finished',finished_at=max(?,claimed_at)
                     WHERE record_id=? AND capability=? AND state='in_flight'",
                    params![now, id, ID],
                )?)?;
            }
            Ok(true)
        })
    }

    /// Settle a committed reservation under the watcher mutex before handover.
    pub fn recover_cloud(&self, now: i64) -> Result<usize> {
        // Handover also runs on older stores. Never open those for migration.
        if !self.exists() {
            return Ok(0);
        }
        self.checked()?;
        {
            let probe = Connection::open_with_flags(
                car_machine::pyfile::extended(&self.path),
                rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
            )?;
            probe.busy_timeout(std::time::Duration::ZERO)?;
            probe.execute_batch("PRAGMA trusted_schema=OFF")?;
            if !cloud_schema::present(&probe)?
                || !probe
                    .prepare("SELECT 1 FROM sqliteCloud_recoveries WHERE claimed_at IS NOT NULL AND ended_at IS NULL")?
                    .exists([])?
            {
                return Ok(0);
            }
        }
        self.transaction(false, |db| {
            let Some(db) = db else { return Ok(0) };
            if !cloud_schema::present(db)? {
                return Ok(0);
            }
            let records = db.execute(
                "UPDATE records SET state='finished',finished_at=max(?,claimed_at)
                 WHERE capability=? AND state='in_flight' AND record_id IN
                 (SELECT record_id FROM sqliteCloud_recoveries WHERE claimed_at IS NOT NULL AND ended_at IS NULL)",
                params![now, ID],
            )?;
            let changed = db.execute(
                "UPDATE sqliteCloud_recoveries SET ended_at=max(?,claimed_at),
                 stage=CASE stage WHEN 'claimed' THEN 'submission_unknown' ELSE 'end_unseen' END
                 WHERE claimed_at IS NOT NULL AND ended_at IS NULL",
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
    pub fn claim_cloud(
        &self,
        db: &Connection,
        item: &Occurrence<'_>,
        admission: &ClaimAdmission<'_>,
        now: i64,
    ) -> Result<bool> {
        let Some(returned) = admission.returned_at else {
            return Ok(false);
        };
        if admission.item != item
            || admission.failure != car_adv_policy::cloud_failure::Decision::OrdinaryLimit
            || !(0..=30).contains(&now.saturating_sub(returned))
            || item
                .reset_at
                .is_none_or(|reset| returned.saturating_sub(reset) < 15)
        {
            return Ok(false);
        }
        let Some(id) = item.id() else {
            return Ok(false);
        };
        self.reserve_cloud(
            db,
            &Row {
                id,
                scope: item.scope.digest(),
                thread: item.thread,
                turn: item.turn,
                failed_at: item.failed_at,
                blocked_at: item.blocked_at,
                reset_at: item.reset_at,
            },
            &Armed {
                generation: admission.generation,
                since: admission.since,
            },
            now.saturating_sub(15),
            now,
        )
    }

    /// The same reservation for a conversation known by its time. The opening was seen, so nothing is added to it. The
    /// row has to be the one that was judged: with another last activity in it there is no claim.
    pub fn claim_stopped(
        &self,
        db: &Connection,
        due: &Due,
        armed: &Armed,
        now: i64,
    ) -> Result<bool> {
        if !due.fresh(now) {
            return Ok(false);
        }
        let stopped = due.stopped();
        self.reserve_cloud(
            db,
            &Row {
                id: stopped_id(stopped),
                scope: stopped.scope(),
                thread: stopped.thread(),
                turn: &closed_time(stopped),
                failed_at: stopped.updated_at(),
                blocked_at: stopped.closed_at(),
                reset_at: Some(due.opened_at()),
            },
            armed,
            now,
            now,
        )
    }

    fn reserve_cloud(
        &self,
        db: &Connection,
        row: &Row<'_>,
        armed: &Armed,
        latest_reset: i64,
        now: i64,
    ) -> Result<bool> {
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
              AND a.since=? AND a.since<=c.failed_at AND (SELECT generation FROM advanced.meta)=?
              AND NOT EXISTS(SELECT 1 FROM advanced.spend WHERE capability=r.capability AND at>?)"
        )?;
        if !eligible.exists(params![
            row.id,
            row.scope,
            row.thread,
            row.turn,
            row.failed_at,
            row.reset_at,
            row.blocked_at,
            latest_reset,
            ID,
            REVISION,
            armed.since,
            armed.generation,
            now.saturating_sub(150)
        ])? {
            return Ok(false);
        }
        let (hourly,): (i64,) =
            db.query_row("SELECT global_hourly FROM advanced.meta", [], |row| {
                row.try_into()
            })?;
        let thread = string(row.thread);
        let counts = spend::counts(db, ATTACHED, &capability, &thread, now as f64, &[])?;
        if crate::ledger::ceiling_reached(&counts, def, &int(hourly), false)?.is_some()
            || !self.claim_waiting(db, &string(&row.id), now as f64, false, true)?
        {
            return Ok(false);
        }
        exactly_one(db.execute(
            "UPDATE advanced.sqliteCloud_recoveries SET stage='claimed',claimed_at=?
             WHERE record_id=? AND stage='reset_known'",
            params![now, row.id],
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
