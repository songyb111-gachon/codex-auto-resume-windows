//! A P14 release is the only refund. Neither an expired claim nor an absent
//! launch stamp is evidence for one. No journal or schema change is involved.
use super::{
    ATTACHED, Result,
    records::{DAY, not_among},
    resets::PACED,
    sql::{self, float, string},
};
use crate::vocabulary::RecordState;
use car_machine::json::Value;
use rusqlite::Connection;

// In a waiting row created_at is the start of the wait. Only a complete
// ladder interval ending at finished_at identifies a return: each is the sum
// the return itself wrote, so no clock's fraction reads as something else.
// Older writers leave finished_at null. Never exempt a positive count or an
// in-flight row.
const RETURNED: &str = "state='waiting' AND queue_id IS NULL AND finished_at IN
    (created_at+60.0,created_at+120.0,created_at+240.0,created_at+480.0,created_at+900.0)";

/// A return that began more than the longest wait after now was written before the clock was set back, and says nothing
/// of now.
const AHEAD: f64 = 900.0;

/// Restrict the return test to the occurrence still linked to this message. Its first value is the clock.
pub(super) fn listing(filter: &str) -> String {
    let select = super::prompt_save::SELECT;
    format!(
        "SELECT q.*, (SELECT finished_at FROM records WHERE record_id=q.record_id AND {RETURNED}
             AND created_at<=?+{AHEAD}) AS retry_at
             FROM ({select}{filter}) q ORDER BY q.thread_id, q.position"
    )
}

/// The keys [`listing`] adds that no table stores. A new one belongs here: whoever compares a listed row with the
/// stored one asks for it without them ([`stored`]).
const DERIVED: &[&str] = &["retry_at"];

pub(super) fn stored(row: &sql::Row) -> sql::Row {
    let mut row = row.clone();
    for name in DERIVED {
        row.shift_remove(*name);
    }
    row
}

pub(super) fn listed(mut row: sql::Row) -> sql::Row {
    if super::prompts::retry_at(&row).is_none() {
        row.shift_remove("retry_at");
    }
    super::prompt_save::prompt_row(row)
}

/// Of the edition's own records in the conversation: how many are out or wait for their return's time, the claims of
/// a day and the last of them, both without the capabilities `own` that keep a pace of their own.
pub(crate) fn totals(
    db: &Connection,
    own: &[&str],
    now: f64,
    thread: &Value,
    home: Option<&str>,
) -> Result<Vec<Value>> {
    let among = not_among(own);
    let mut values = vec![
        string(RecordState::InFlight.as_str()),
        float(now),
        float(now + AHEAD),
        float(now - DAY),
    ];
    values.extend(own.iter().chain(own).map(|id| string(id)));
    values.push(thread.clone());
    // Keep the original launch intact for its own watcher. An unassigned
    // continuation is still counted until a home has been established.
    let local = if let Some(path) = home {
        values.push(string(&super::prompt_save::digest(path)));
        format!(
            " AND NOT EXISTS (
            SELECT 1 FROM {ATTACHED}.continuations c JOIN {ATTACHED}.options o
            ON o.capability=c.capability AND o.choice >= 'home:'||c.answer_id||':'
            AND o.choice < 'home:'||c.answer_id||';'
            WHERE c.answer_id=r.record_id AND c.record_id=r.record_id
            AND o.choice NOT GLOB 'home:'||c.answer_id||':'||?||'*')"
        )
    } else {
        String::new()
    };
    let query = format!(
        "SELECT coalesce(sum(state=? OR ({RETURNED} AND finished_at>? AND created_at<=?)),0),
        coalesce(sum(CASE WHEN claimed_at > ? AND {among} THEN max(claims,1) ELSE 0 END),0),
        max(CASE WHEN {among} THEN claimed_at END)
        FROM {ATTACHED}.records r WHERE thread_id=?{local}"
    );
    Ok(sql::first(db, &query, &values)?.unwrap_or_default())
}

// Read the previous interval before claiming. A later charged claim on any
// route, including the hook or a standard recovery, starts a new streak.
pub(crate) fn next_delay(db: &Connection, thread: &str, now: f64) -> Result<f64> {
    let seconds = sql::number(
        db,
        &format!(
            "WITH last_return AS (
                SELECT created_at AS since, CAST(round(finished_at-created_at) AS INTEGER) AS delay
                FROM {ATTACHED}.records
                WHERE thread_id=?1 AND {RETURNED} AND created_at<=?3 ORDER BY created_at DESC LIMIT 1
            )
            SELECT min(900,2*delay) FROM last_return WHERE NOT EXISTS (
                SELECT 1 FROM {ATTACHED}.records WHERE thread_id=?1 AND claimed_at>=since
                UNION ALL SELECT 1 FROM main.interruptions WHERE thread_id=?1 AND coalesce(submitted_at,last_claim_at)>=since
                UNION ALL SELECT 1 FROM {ATTACHED}.spend WHERE thread_id=?1 AND at>=since AND capability=?2
            )"
        ),
        &[
            string(thread),
            string(super::seam::hooks::HOOK_CAPABILITY),
            float(now + AHEAD),
        ],
    )?;
    Ok(seconds.max(60) as f64)
}

/// `paced_wait(connection, record_id, gate, reason, now)`: a waiting record the pace held has its `created_at`
/// moved to now. A return whose own wait is over waits for the pace like any other, and stops being marked as one.
pub fn paced_wait(
    db: &Connection,
    record_id: &Value,
    gate: &Value,
    reason: &Value,
    now: f64,
) -> Result<()> {
    if sql::py_eq(gate, &string(PACED.0)) && sql::py_eq(reason, &string(PACED.1)) {
        sql::exec(
            db,
            &format!(
                "UPDATE records SET created_at=?1,finished_at=NULL WHERE record_id=?2 AND state='waiting'
                 AND (finished_at IS NULL OR NOT ({RETURNED} AND finished_at>?1 AND created_at<=?3))"
            ),
            &[float(now), record_id.clone(), float(now + AHEAD)],
        )?;
    }
    Ok(())
}
