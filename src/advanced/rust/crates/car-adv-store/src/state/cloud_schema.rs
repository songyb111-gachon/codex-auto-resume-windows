//! Format 9 readers insist on their exact table set. Their table inventory
//! excludes LIKE 'sqlite_%' (the underscore matches one character). The C in
//! sqliteCloud matches that wildcard without using SQLite's reserved sqlite_
//! prefix. Older readers leave this extension alone. Its records have an
//! unknown capability there and cannot be launched. Install on first use only.
use super::{Error, Result};
use rusqlite::Connection;

const CREATE: &str = "CREATE TABLE sqliteCloud_recoveries (
 record_id TEXT PRIMARY KEY NOT NULL CHECK(length(record_id)=64 AND record_id NOT GLOB '*[^0-9a-f]*'),
 scope TEXT NOT NULL CHECK(length(scope)=64 AND scope NOT GLOB '*[^0-9a-f]*'),
 thread_id TEXT NOT NULL CHECK(length(thread_id)=36 AND thread_id NOT GLOB '*[^0-9a-f-]*'),
 turn_id TEXT NOT NULL CHECK(length(turn_id) BETWEEN 1 AND 128 AND turn_id NOT GLOB '*[^a-zA-Z0-9_.:-]*'),
 failed_at INTEGER NOT NULL CHECK(failed_at>0),
 blocked_at INTEGER NOT NULL CHECK(blocked_at>0),
 reset_at INTEGER CHECK(reset_at>0),
 revision INTEGER NOT NULL CHECK(revision>0),
 stage TEXT NOT NULL CHECK(stage IN ('limit_seen','reset_known','claimed','cancelled','submission_unknown')),
 claimed_at INTEGER,
 ended_at INTEGER,
 CHECK((stage IN ('claimed','submission_unknown'))=(claimed_at IS NOT NULL)),
 CHECK((stage IN ('cancelled','submission_unknown'))=(ended_at IS NOT NULL)),
 UNIQUE(scope,thread_id,turn_id)
) STRICT";

pub(super) fn present(db: &Connection) -> Result<bool> {
    if !db
        .prepare(
            "SELECT 1 FROM main.sqlite_master WHERE name='sqliteCloud_recoveries' COLLATE NOCASE",
        )?
        .exists([])?
    {
        return Ok(false);
    }
    if !db
        .prepare("SELECT 1 FROM main.sqlite_master WHERE type='table' AND sql=?")?
        .exists([CREATE])?
    {
        return Err(Error::state(
            "unsupported or malformed Cloud recovery ledger",
        ));
    }
    Ok(true)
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
