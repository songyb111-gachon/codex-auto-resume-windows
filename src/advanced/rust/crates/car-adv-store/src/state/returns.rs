//! A P14 release is the only refund. Neither an expired claim nor an absent
//! launch stamp is evidence for one. No journal or schema change is involved.
use super::{
    ATTACHED, Result,
    sql::{self, float},
};
use car_machine::json::Value;
use rusqlite::Connection;

// In a waiting row created_at is the start of the wait. Only a complete
// ladder interval ending at finished_at identifies a return. Older writers
// leave finished_at null. Never exempt a positive count or an in-flight row.
const RETURNED: &str = "state='waiting' AND queue_id IS NULL
    AND finished_at-created_at IN (60,120,240,480,900)";

/// Restrict the return test to the occurrence still linked to this message.
pub(super) fn listing(filter: &str) -> String {
    let select = super::prompt_save::SELECT;
    format!("SELECT q.*, (SELECT finished_at FROM records WHERE record_id=q.record_id AND {RETURNED}) AS retry_at
             FROM ({select}{filter}) q ORDER BY q.thread_id, q.position")
}

pub(super) fn listed(mut row: sql::Row) -> sql::Row {
    if super::prompts::retry_at(&row).is_none() {
        row.shift_remove("retry_at");
    }
    super::prompt_save::prompt_row(row)
}

pub(crate) fn totals(among: &str) -> String {
    format!(
        "SELECT coalesce(sum(state=? OR ({RETURNED} AND finished_at>?)),0),
        coalesce(sum(CASE WHEN claimed_at > ? AND {among} THEN max(claims,1) ELSE 0 END),0),
        max(CASE WHEN {among} THEN claimed_at END)
        FROM {ATTACHED}.records WHERE thread_id=?"
    )
}

// Read the previous interval before claiming. A later charged claim on any
// route, including the hook or a standard recovery, starts a new streak.
pub(crate) fn next_delay(db: &Connection, thread: &str) -> Result<f64> {
    let seconds = sql::number(
        db,
        &format!(
            "WITH last_return AS (
                SELECT created_at AS since, finished_at-created_at AS delay FROM {ATTACHED}.records
                WHERE thread_id=?1 AND {RETURNED} ORDER BY created_at DESC LIMIT 1
            )
            SELECT min(900,2*delay) FROM last_return WHERE NOT EXISTS (
                SELECT 1 FROM {ATTACHED}.records WHERE thread_id=?1 AND claimed_at>=since
                UNION ALL SELECT 1 FROM main.interruptions WHERE thread_id=?1 AND coalesce(submitted_at,last_claim_at)>=since
                UNION ALL SELECT 1 FROM {ATTACHED}.spend WHERE thread_id=?1 AND at>=since AND capability=?2
            )"
        ),
        &[sql::string(thread), sql::string(super::seam::hooks::HOOK_CAPABILITY)],
    )?;
    Ok(seconds.max(60) as f64)
}

// Run inside the same transaction that clears the owner's launch stamp.
// No exact, unique debit means no refund, even if the caller says released.
pub(super) fn release(db: &Connection, key: &Value, now: f64, released: bool) -> Result<bool> {
    let args = std::slice::from_ref(key);
    if released
        && let Some(row) = sql::first(
            db,
            "SELECT capability,thread_id,claimed_at
        FROM records WHERE record_id=? AND state='in_flight' AND claims>0 AND queue_id IS NULL
        AND finished_at-claimed_at IN (60,120,240,480,900)",
            args,
        )?
    {
        let spends = sql::tuples(
            db,
            "SELECT spend_id FROM spend WHERE capability=? AND thread_id=? AND at=?
            AND interruption_id IS NULL LIMIT 2",
            &row[..3],
        )?;
        if let [unit] = spends.as_slice() {
            let removed = sql::exec(db, "DELETE FROM spend WHERE spend_id=?", unit)?;
            // Older readers charge max(claims,1) whenever claimed_at is
            // present. Restore the previous debit or clear both together.
            let restored = sql::exec(
                db,
                "UPDATE records SET state='waiting',claims=claims-1,
                claimed_at=CASE WHEN claims>1 THEN created_at END,
                created_at=?,finished_at=?+(finished_at-claimed_at)
                WHERE record_id=? AND state='in_flight'",
                &[float(now), float(now), key.clone()],
            )?;
            if removed != 1 || restored != 1 {
                return Err(super::Error::state("incomplete claim return"));
            }
            return Ok(true);
        }
    }
    Ok(sql::exec(
        db,
        "UPDATE records SET state='waiting',finished_at=NULL WHERE record_id=? AND state='in_flight' AND queue_id IS NULL",
        args,
    )? == 1)
}
