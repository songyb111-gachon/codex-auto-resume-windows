//! What becomes of a Cloud row after it was admitted, the row as the course of steps reads it, and the journal line of each
//! change. A line has the capability, the time and one closed word: no conversation, no title, no account.
use super::cloud::{Recovery, exactly_one};
use super::cloud_schema::{self, Stage};
use super::{AdvancedState, Error, Result, sql::string};
use car_adv_policy::cloud::ID;
use car_adv_policy::cloud_course::{Place, Row, over};
use car_adv_policy::cloud_time::{History, Owner};
use rusqlite::{Connection, params};

impl Recovery {
    pub fn row(&self) -> Row<'_> {
        Row {
            id: &self.id,
            thread: &self.thread,
            updated_at: self.failed_at,
            closed_at: self.blocked_at,
            claimed_at: self.claimed_at,
            place: match self.state {
                Stage::LimitSeen | Stage::ResetKnown => Place::Waiting,
                Stage::Claimed => Place::Claimed,
                Stage::Sent | Stage::Answering => Place::Following,
                _ => Place::Ended,
            },
        }
    }
}

impl AdvancedState {
    pub(super) fn note_cloud(&self, db: &Connection, word: &str, now: i64) -> Result<()> {
        let empty = &car_machine::json::NULL;
        self.note_in(
            db,
            now as f64,
            &string(&format!("cloud.{word}")),
            &string(ID),
            empty,
            empty,
            empty,
            empty,
        )
    }

    pub fn cancel_cloud(&self, id: &str, now: i64) -> Result<bool> {
        self.transaction(false, |db| {
            let Some(db) = db else { return Ok(false) };
            if !cloud_schema::present(db)? {
                return Ok(false);
            }
            self.cancel_in(db, id, now)
        })
    }

    fn cancel_in(&self, db: &Connection, id: &str, now: i64) -> Result<bool> {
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
        self.note_cloud(db, Stage::Cancelled.word(), now)?;
        Ok(true)
    }

    /// A waiting row known by its time ends when the readings no longer hold it, or a day after the opening. Else such rows
    /// would fill the places of those to come.
    pub(super) fn end_lost(
        &self,
        db: &Connection,
        history: &History,
        owner: &Owner,
        now: i64,
    ) -> Result<()> {
        if !cloud_schema::present(db)? {
            return Ok(());
        }
        let mut stmt = db.prepare(
            "SELECT record_id,thread_id,failed_at,blocked_at FROM sqliteCloud_recoveries
             WHERE scope=? AND stage IN ('limit_seen','reset_known') AND turn_id GLOB 'closed-at:*'",
        )?;
        let mut rows = stmt.query([owner.scope()])?;
        let mut lost = Vec::new();
        while let Some(row) = rows.next()? {
            let (id, thread, updated_at, closed_at): (String, String, i64, i64) = row.try_into()?;
            let row = Row {
                id: &id,
                thread: &thread,
                updated_at,
                closed_at,
                claimed_at: None,
                place: Place::Waiting,
            };
            if over(history, owner, &row, now) {
                lost.push(id);
            }
        }
        for id in lost {
            self.cancel_in(db, &id, now)?;
        }
        Ok(())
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
            self.note_cloud(db, stage.word(), now)?;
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
            let (unsent,): (i64,) = db.query_row(
                "SELECT count(*) FROM sqliteCloud_recoveries WHERE stage='claimed'",
                [],
                |row| row.try_into(),
            )?;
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
            for n in 0..changed {
                let unsent = (n as i64) < unsent;
                let end = if unsent { Stage::SubmissionUnknown } else { Stage::EndUnseen };
                self.note_cloud(db, end.word(), now)?;
            }
            Ok(changed)
        })
    }
}
