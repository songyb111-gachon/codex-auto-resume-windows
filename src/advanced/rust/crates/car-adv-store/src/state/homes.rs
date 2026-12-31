//! Which Codex home a chat message and a message at a reset were written for, kept as a scheduled message's is
//! ([`super::prompt_save`]): one name in `options` that every version since v0.6.26 passes over. A copied home has the
//! same conversation ids, so the id alone does not say where a message goes.

use car_machine::json::Value;
use rusqlite::Connection;

use super::errors::Result;
use super::prompt_save::{digest, note};
use super::session::AdvancedState;
use super::sql::{self, Row};

/// The table of a capability's messages, their id's column, and which are still to go or on their way.
fn table(capability: &str) -> Option<(&'static str, &'static str, &'static str)> {
    match capability {
        super::chat::CAPABILITY => Some((
            "chat_messages",
            "chat_id",
            "state IN ('waiting','in_flight')",
        )),
        super::resets::MESSAGE => Some((
            "reset_rules",
            "rule_id",
            "capability='reset_message' AND state IN ('counting','ready','held')",
        )),
        _ => None,
    }
}

const OWN: &str = "capability=?1 AND choice GLOB 'home:*' AND value";

/// Whether message `id` is not known to be another home's than `path`'s; `schema` names this edition's tables.
pub(crate) fn here(
    db: &Connection,
    schema: &str,
    capability: &Value,
    id: &Value,
    path: Option<String>,
) -> Result<bool> {
    let saved = sql::tuples(
        db,
        &format!("SELECT choice FROM {schema}.options WHERE {OWN}=?2"),
        &[capability.clone(), id.clone()],
    )?;
    let Some(path) = path.filter(|path| !path.is_empty()) else {
        return Ok(saved.is_empty());
    };
    let expected = sql::string(&note(id, &path));
    Ok(saved.iter().all(|row| row[0] == expected))
}

pub(super) fn save(db: &Connection, capability: &str, id: &Value, path: &str) -> Result<()> {
    sql::exec(
        db,
        "INSERT INTO options(capability,choice,value) VALUES (?,?,?)",
        &[
            sql::string(capability),
            sql::string(&note(id, path)),
            id.clone(),
        ],
    )?;
    Ok(())
}

impl AdvancedState {
    /// Every message of `capability` still to go that has no home yet is `path`'s: one just written, or one an earlier
    /// version wrote, which goes where the first look at it is. The notes of rows that are gone go with them.
    pub fn bind_homes(&self, capability: &str, path: &str) -> Result<()> {
        let Some((table, id, pending)) = table(capability).filter(|_| !path.is_empty()) else {
            return Err(super::Error::stale());
        };
        let own = &[sql::string(capability)];
        let unbound = format!(
            "SELECT {id} FROM {table} WHERE {pending} AND {id} NOT IN
             (SELECT value FROM options WHERE capability=?1 AND choice GLOB 'home:*')"
        );
        let some = self.read(|db| db.map_or(Ok(false), |db| sql::exists(db, &unbound, own)))?;
        if !some {
            return Ok(());
        }
        self.transaction(false, |db| {
            let Some(db) = db else { return Ok(()) };
            sql::exec(
                db,
                &format!("DELETE FROM options WHERE {OWN} NOT IN (SELECT {id} FROM {table})"),
                own,
            )?;
            for row in sql::tuples(db, &unbound, own)? {
                save(db, capability, &row[0], path)?;
            }
            Ok(())
        })
    }

    /// The messages of `capability` written for another home than `path`, told by their ids.
    pub fn elsewhere(&self, capability: &str, path: &str) -> Result<Vec<Value>> {
        let ours = digest(path);
        self.read(|db| match db {
            None => Ok(Vec::new()),
            Some(db) => Ok(sql::tuples(
                db,
                &format!("SELECT value FROM options WHERE {OWN}=value AND choice<>'home:'||value||':'||?2"),
                &[sql::string(capability), sql::string(&ours)],
            )?
            .into_iter()
            .map(|mut row| row.remove(0))
            .collect()),
        })
    }

    /// `rows` without the messages written for another home, those with no home yet bound to `path` first.
    pub fn of_home(&self, capability: &str, path: &str, mut rows: Vec<Row>) -> Result<Vec<Row>> {
        let Some((_, id, _)) = table(capability).filter(|_| !rows.is_empty()) else {
            return Ok(rows);
        };
        self.bind_homes(capability, path)?;
        let others = self.elsewhere(capability, path)?;
        rows.retain(|row| !others.contains(sql::get(row, id)));
        Ok(rows)
    }
}
