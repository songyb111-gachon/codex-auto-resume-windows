//! Messages in flight that have not left: handed back where their launch never began, and ended where the permission
//! they were claimed under was withdrawn meanwhile. `records.withdraw` keeps that withdrawal on the row until core
//! says what came of the launch, so turning the choice on again, or a restart, does not give it back.
use car_machine::json::Value;
use rusqlite::Connection;

use super::errors::Result;
use super::py;
use super::resets::UNLAUNCHED_AFTER;
use super::session::AdvancedState;
use super::sql::{self, float, string};

/// The four kinds of message, and what says one of them is in flight and has not left.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Reset,
    Continuation,
    Prompt,
    Chat,
}

impl Kind {
    const ALL: [Kind; 4] = [Kind::Reset, Kind::Continuation, Kind::Prompt, Kind::Chat];

    fn table(self) -> &'static str {
        match self {
            Kind::Reset => "reset_rules",
            Kind::Continuation => "continuations",
            Kind::Prompt => "prompts",
            Kind::Chat => "chat_messages",
        }
    }

    fn unsent(self) -> &'static str {
        match self {
            Kind::Reset => "m.state='ready' AND m.sent_at IS NULL AND m.words IS NOT NULL",
            Kind::Continuation => "m.finished_at IS NULL AND m.words IS NOT NULL",
            Kind::Prompt => "m.state='ready' AND m.sent_at IS NULL",
            // Its sent_at is the launch's own stamp; its state says the receipt came.
            Kind::Chat => "m.state='waiting'",
        }
    }

    fn unlaunched(self) -> &'static str {
        match self {
            Kind::Chat => "m.sent_at IS NULL",
            _ => "m.launching_at IS NULL",
        }
    }
}

/// Every message of `kind` in flight and not known to have left, where `filter` (over `m`) holds: withdrawn for
/// `reason`. It stays core's; the launch refuses it, and what comes back unsent ends.
pub(super) fn withdraw(
    db: &Connection,
    kind: Kind,
    filter: &str,
    values: &[Value],
    reason: &str,
) -> Result<()> {
    let (table, unsent) = (kind.table(), kind.unsent());
    for row in sql::tuples(
        db,
        &format!(
            "SELECT m.record_id FROM {table} m JOIN records c ON c.record_id=m.record_id
             WHERE c.state='in_flight' AND c.withdraw=0 AND {unsent} AND {filter}"
        ),
        values,
    )? {
        sql::exec(db, "UPDATE records SET withdraw=1 WHERE record_id=?", &row)?;
        sql::exec(
            db,
            &format!("UPDATE {table} SET reason=? WHERE record_id=?"),
            &[string(reason), row[0].clone()],
        )?;
    }
    Ok(())
}

/// A message that left after all is watched as any other that did: the withdrawal [`withdraw`] wrote is over. One a
/// person asked for has another reason, or none, and stands.
pub(super) fn left(db: &Connection, kind: Kind, key: &Value) -> Result<()> {
    let key = std::slice::from_ref(key);
    if sql::exec(
        db,
        &format!(
            "UPDATE {} SET reason=NULL WHERE record_id=? AND reason IN ('turned_off','conversation_off')",
            kind.table()
        ),
        key,
    )? > 0
    {
        sql::exec(db, "UPDATE records SET withdraw=0 WHERE record_id=?", key)?;
    }
    Ok(())
}

/// The claim's row waiting again, its charge and the start of its wait as they were.
pub(super) fn wait(db: &Connection, key: &Value) -> Result<u64> {
    sql::exec(
        db,
        "UPDATE records SET state='waiting',finished_at=NULL WHERE record_id=? AND state='in_flight' AND queue_id IS NULL",
        std::slice::from_ref(key),
    )
}

/// A row that waits again: one withdrawn while it was out ends now. Whether it did. One that goes on waiting no longer
/// says that a turn is running: that turn ended before the claim.
pub(super) fn end_withdrawn(db: &Connection, key: &Value, now: f64) -> Result<bool> {
    let args = [float(now), key.clone()];
    if sql::exec(
        db,
        "UPDATE records SET state='cancelled',finished_at=?,withdraw=0 WHERE record_id=? AND state='waiting' AND withdraw=1",
        &args,
    )? == 0
    {
        sql::exec(
            db,
            "UPDATE prompts SET reason=NULL WHERE record_id=? AND reason='turn_running'",
            std::slice::from_ref(key),
        )?;
        return Ok(false);
    }
    for kind in Kind::ALL {
        let (state, otherwise) = match kind {
            Kind::Continuation => ("", "turned_off"),
            Kind::Prompt => ("state='cancelled',", "by_person"),
            _ => ("state='cancelled',", "turned_off"),
        };
        sql::exec(
            db,
            &format!(
                "UPDATE {} SET {state} words=NULL,finished_at=?,
                 reason=CASE WHEN reason IN ('turned_off','conversation_off') THEN reason ELSE '{otherwise}' END
                 WHERE record_id=?",
                kind.table()
            ),
            &args,
        )?;
    }
    Ok(true)
}

impl AdvancedState {
    /// The messages at a reset a watcher that ended left between their launch and Codex's answer went when they were
    /// launched, whatever has been switched off since. For a look's beginning, when nothing is being sent.
    pub fn settle_launched_messages(&self) -> Result<()> {
        self.transaction(false, |db| match db {
            None => Ok(()),
            Some(db) => sql::exec(
                db,
                "UPDATE reset_rules SET sent_at=launching_at WHERE capability='reset_message' AND state='ready' AND \
                 launching_at IS NOT NULL AND sent_at IS NULL AND record_id IN \
                 (SELECT record_id FROM records WHERE state='in_flight')",
                &[],
            )
            .map(|_| ()),
        })
    }

    /// Every claim of `kind` made `after` seconds ago or more whose launch never began, handed back and still paid;
    /// how many.
    fn unlaunched(&self, kind: Kind, after: &Value, at: &Value) -> Result<i64> {
        let now = self.now(at)?;
        self.transaction(false, |connection| {
            let Some(db) = connection else {
                return Ok(0);
            };
            let after = py::minus_operand(after)?;
            let keys = sql::tuples(
                db,
                &format!(
                    "SELECT m.record_id FROM {} m JOIN records c ON c.record_id=m.record_id WHERE {} AND {}
                     AND c.state='in_flight' AND c.claimed_at IS NOT NULL AND c.claimed_at<=?",
                    kind.table(),
                    kind.unsent(),
                    kind.unlaunched()
                ),
                &[float(now - after)],
            )?;
            for key in &keys {
                sql::exec(
                    db,
                    "UPDATE records SET state='waiting',finished_at=NULL WHERE record_id=? AND state='in_flight'",
                    key,
                )?;
                end_withdrawn(db, &key[0], now)?;
            }
            Ok(keys.len() as i64)
        })
    }

    /// `release_unlaunched(at=None)`: the messages at a reset ([`super::resets::MESSAGE`]).
    pub fn release_unlaunched(&self, at: &Value) -> Result<i64> {
        self.unlaunched(Kind::Reset, &Value::Float(UNLAUNCHED_AFTER), at)
    }

    /// `release_unlaunched_continuations(after, at=None)`.
    pub fn release_unlaunched_continuations(&self, after: &Value, at: &Value) -> Result<i64> {
        self.unlaunched(Kind::Continuation, after, at)
    }

    /// `release_unlaunched_prompts(after, at=None)`.
    pub fn release_unlaunched_prompts(&self, after: &Value, at: &Value) -> Result<i64> {
        self.unlaunched(Kind::Prompt, after, at)
    }

    /// `release_unlaunched_chats(after, at=None)`.
    pub fn release_unlaunched_chats(&self, after: &Value, at: &Value) -> Result<i64> {
        self.unlaunched(Kind::Chat, after, at)
    }
}
