//! Format 9 readers insist on their exact table set. Their table inventory
//! excludes LIKE 'sqlite_%' (the underscore matches one character). The C in
//! sqliteCloud matches that wildcard without using SQLite's reserved sqlite_
//! prefix. Older readers leave this extension alone. Its records have an
//! unknown capability there and cannot be launched. Install on first use only.
//! No published version ever wrote either table, so their text was still free to change.
use super::{Error, Result};
use car_adv_policy::cloud_time::{History, Owner, Span, Usage};
use rusqlite::{Connection, params};

const CREATE: &str = "CREATE TABLE sqliteCloud_recoveries (
 record_id TEXT PRIMARY KEY NOT NULL CHECK(length(record_id)=64 AND record_id NOT GLOB '*[^0-9a-f]*'),
 scope TEXT NOT NULL CHECK(length(scope)=64 AND scope NOT GLOB '*[^0-9a-f]*'),
 thread_id TEXT NOT NULL CHECK(length(thread_id)=36 AND thread_id NOT GLOB '*[^0-9a-f-]*'),
 turn_id TEXT NOT NULL CHECK(length(turn_id) BETWEEN 1 AND 128 AND turn_id NOT GLOB '*[^a-zA-Z0-9_.:-]*'),
 failed_at INTEGER NOT NULL CHECK(failed_at>0),
 blocked_at INTEGER NOT NULL CHECK(blocked_at>0),
 reset_at INTEGER CHECK(reset_at>0),
 revision INTEGER NOT NULL CHECK(revision>0),
 stage TEXT NOT NULL CHECK(stage IN ('limit_seen','reset_known','cancelled','claimed','sent','answering',
  'finished','end_unseen','not_sent','elsewhere','limit_again','failed','submission_unknown')),
 claimed_at INTEGER,
 ended_at INTEGER,
 CHECK((stage NOT IN ('limit_seen','reset_known','cancelled'))=(claimed_at IS NOT NULL)),
 CHECK((stage NOT IN ('limit_seen','reset_known','claimed','sent','answering'))=(ended_at IS NOT NULL)),
 UNIQUE(scope,thread_id,turn_id)
) STRICT";

/// What usage was, one row for each span of `cloud_time::History`, in its order. A closed time is named by its first
/// closed reading: read again after a restart it would be another one, and give a second permission.
const CREATE_USAGE: &str = "CREATE TABLE sqliteCloud_usage (
 place INTEGER PRIMARY KEY NOT NULL CHECK(place>=0),
 scope TEXT NOT NULL,
 home TEXT NOT NULL,
 usage TEXT NOT NULL CHECK(usage IN ('open','closed','paid')),
 since INTEGER NOT NULL,
 until INTEGER NOT NULL
) STRICT";

/// The first two wait. `Claimed`, `Sent` and `Answering` are in flight. The rest are ends, and none of them is left again.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stage {
    LimitSeen,
    ResetKnown,
    Cancelled,
    Claimed,
    /// The turn began.
    Sent,
    Answering,
    Finished,
    /// The turn began, its end was not seen.
    EndUnseen,
    /// Proved not to have left. The permission is used up all the same.
    NotSent,
    /// Codex opened another conversation.
    Elsewhere,
    LimitAgain,
    Failed,
    SubmissionUnknown,
}

impl Stage {
    pub const ALL: [Self; 13] = [
        Self::LimitSeen,
        Self::ResetKnown,
        Self::Cancelled,
        Self::Claimed,
        Self::Sent,
        Self::Answering,
        Self::Finished,
        Self::EndUnseen,
        Self::NotSent,
        Self::Elsewhere,
        Self::LimitAgain,
        Self::Failed,
        Self::SubmissionUnknown,
    ];
    pub(super) const fn as_str(self) -> &'static str {
        match self {
            Self::LimitSeen => "limit_seen",
            Self::ResetKnown => "reset_known",
            Self::Cancelled => "cancelled",
            Self::Claimed => "claimed",
            Self::Sent => "sent",
            Self::Answering => "answering",
            Self::Finished => "finished",
            Self::EndUnseen => "end_unseen",
            Self::NotSent => "not_sent",
            Self::Elsewhere => "elsewhere",
            Self::LimitAgain => "limit_again",
            Self::Failed => "failed",
            Self::SubmissionUnknown => "submission_unknown",
        }
    }
    /// Its word in the journal, one of the capability's own codes.
    pub const fn word(self) -> &'static str {
        match self {
            Self::LimitSeen => "limit_seen",
            Self::ResetKnown => "reset_known",
            Self::Claimed => "claimed",
            Self::Sent => "sent",
            Self::Answering => "seen_answered",
            Self::Finished => "done",
            Self::Cancelled | Self::NotSent => "given_up",
            Self::EndUnseen | Self::Elsewhere => "outcome_unverified",
            Self::LimitAgain | Self::Failed => "failed_after_send",
            Self::SubmissionUnknown => "submission_unknown",
        }
    }
    pub(super) fn parse(text: &str) -> Result<Self> {
        Self::ALL
            .into_iter()
            .find(|stage| stage.as_str() == text)
            .ok_or_else(|| Error::state("invalid Cloud recovery stage"))
    }
    /// Where a claimed row may go. `NotSent` contradicts a turn that was seen to begin.
    pub(super) const fn follows(self, before: Self) -> bool {
        match self {
            Self::LimitSeen | Self::ResetKnown | Self::Cancelled | Self::Claimed => false,
            Self::Sent | Self::NotSent => matches!(before, Self::Claimed),
            Self::Answering => matches!(before, Self::Sent),
            _ => matches!(before, Self::Claimed | Self::Sent | Self::Answering),
        }
    }
    pub(super) const fn ends(self) -> bool {
        !matches!(
            self,
            Self::LimitSeen | Self::ResetKnown | Self::Claimed | Self::Sent | Self::Answering
        )
    }
}

fn malformed() -> Error {
    Error::state("unsupported or malformed Cloud recovery ledger")
}

fn there(db: &Connection, name: &str, create: &str) -> Result<bool> {
    if !db
        .prepare("SELECT 1 FROM main.sqlite_master WHERE name=? COLLATE NOCASE")?
        .exists([name])?
    {
        return Ok(false);
    }
    if !db
        .prepare("SELECT 1 FROM main.sqlite_master WHERE type='table' AND sql=?")?
        .exists([create])?
    {
        return Err(malformed());
    }
    Ok(true)
}

pub(super) fn present(db: &Connection) -> Result<bool> {
    there(db, "sqliteCloud_recoveries", CREATE)
}

pub(super) fn ensure(db: &Connection) -> Result<()> {
    if !present(db)? {
        db.execute(CREATE, [])?;
    }
    Ok(())
}

pub(super) fn attached(db: &Connection) -> Result<bool> {
    Ok(db
        .prepare("SELECT 1 FROM advanced.sqlite_master WHERE type='table' AND sql=?")?
        .exists([CREATE])?)
}

pub(super) fn history(db: &Connection) -> Result<History> {
    if !there(db, "sqliteCloud_usage", CREATE_USAGE)? {
        return Ok(History::default());
    }
    let mut stmt =
        db.prepare("SELECT scope,home,usage,since,until FROM sqliteCloud_usage ORDER BY place")?;
    let mut rows = stmt.query([])?;
    let mut spans = Vec::new();
    while let Some(row) = rows.next()? {
        let (scope, home, usage, from, until): (String, String, String, _, _) = row.try_into()?;
        let usage = match usage.as_str() {
            "open" => Usage::Open,
            "closed" => Usage::Closed,
            "paid" => Usage::Paid,
            _ => return Err(malformed()),
        };
        let owner = Owner::stored(&scope, &home).ok_or_else(malformed)?;
        spans.push(Span {
            owner,
            usage,
            from,
            until,
        });
    }
    let held = db.query_row(
        "SELECT coalesce(max(value),0) FROM options WHERE capability=? AND choice='held_until'",
        [car_adv_policy::cloud::ID],
        |row| row.get(0),
    )?;
    Ok(History::stored(spans)
        .ok_or_else(malformed)?
        .held_until(held))
}

pub(super) fn keep(db: &Connection, history: &History) -> Result<()> {
    if !there(db, "sqliteCloud_usage", CREATE_USAGE)? {
        db.execute(CREATE_USAGE, [])?;
    }
    if history.held_through() > 0 {
        db.execute(
            "INSERT OR REPLACE INTO options(capability,choice,value) VALUES(?,'held_until',?)",
            params![car_adv_policy::cloud::ID, history.held_through()],
        )?;
    }
    db.execute("DELETE FROM sqliteCloud_usage", [])?;
    let mut insert = db.prepare("INSERT INTO sqliteCloud_usage VALUES (?,?,?,?,?,?)")?;
    for (place, span) in history.spans().iter().enumerate() {
        let usage = match span.usage {
            Usage::Open => "open",
            Usage::Closed => "closed",
            Usage::Paid => "paid",
        };
        insert.execute(params![
            place as i64,
            span.owner.scope(),
            span.owner.home(),
            usage,
            span.from,
            span.until
        ])?;
    }
    Ok(())
}

pub(super) fn forget(db: &Connection) -> Result<()> {
    db.execute(
        "DELETE FROM options WHERE capability=? AND choice='held_until'",
        [car_adv_policy::cloud::ID],
    )?;
    if there(db, "sqliteCloud_usage", CREATE_USAGE)? {
        db.execute("DELETE FROM sqliteCloud_usage", [])?;
    }
    Ok(())
}
