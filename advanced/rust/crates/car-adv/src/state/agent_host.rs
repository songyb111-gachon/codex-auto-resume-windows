//! #83. Private stamps beside the other internal options. A queued item's
//! stamp survives a watcher restart, without storing a path or a thread id.
use super::{AdvancedState, Result, sql};
use car_machine::json::Value;
use rusqlite::Connection;

pub(crate) fn clear(db: &Connection) -> Result<()> {
    sql::exec(
        db,
        "DELETE FROM options WHERE capability='other_sessions' AND choice GLOB 'host:*'",
        &[],
    )?;
    Ok(())
}

fn version(db: &Connection, choice: &str) -> Result<i64> {
    sql::number(
        db,
        "SELECT value FROM options WHERE capability='other_sessions' AND choice=?",
        &[Value::from(choice)],
    )
}

fn put(db: &Connection, choice: &str, value: i64) -> Result<()> {
    sql::exec(
        db,
        "INSERT OR REPLACE INTO options(capability,choice,value) VALUES ('other_sessions',?,?)",
        &[Value::from(choice), Value::from(value)],
    )?;
    Ok(())
}

const MISS: &str = "host:miss";

impl AdvancedState {
    pub(crate) fn host_waiting(&self) -> Result<bool> {
        self.read(|db| match db {
            Some(db) => Ok(version(db, MISS)? != 0),
            None => Ok(false),
        })
    }

    pub(crate) fn host_attempt(&self, choice: &str, sdk: i64) -> Result<bool> {
        self.writing(|db| {
            let missed = version(db, MISS)?;
            if missed != 0 {
                // 1 denotes an unknown build. Never infer an update from missing evidence.
                if missed == sdk || missed == 1 || sdk == 1 {
                    return Ok(false);
                }
                sql::exec(
                    db,
                    "DELETE FROM options WHERE capability='other_sessions' AND choice='host:miss'",
                    &[],
                )?;
            }
            put(db, choice, sdk)?;
            Ok(true)
        })
    }

    pub(crate) fn host_end(&self, choice: &str, missed: bool) -> Result<bool> {
        self.transaction(false, |db| {
            let Some(db) = db else { return Ok(false) };
            let sdk = version(db, choice)?;
            if sdk == 0 {
                return Ok(false);
            }
            if missed {
                put(db, MISS, sdk)?;
            }
            sql::exec(
                db,
                "DELETE FROM options WHERE capability='other_sessions' AND choice=?",
                &[Value::from(choice)],
            )?;
            Ok(true)
        })
    }
}
