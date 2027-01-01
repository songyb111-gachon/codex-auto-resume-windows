//! Which Codex home a chat message and a message at a reset were written for, kept as a scheduled message's is
//! ([`super::prompt_save`]): one name in `options` that every version since v0.6.26 passes over. A copied home has the
//! same conversation ids, so the id alone does not say where a message goes.

use rusqlite::Connection;

use super::chat::CAPABILITY as CHAT;
use super::errors::Result;
use super::prompt_save::digest;
use super::py::small;
use super::session::AdvancedState;
use super::sql::{self, Row};

/// The table of a capability's messages, their id's column, and which are still to go or on their way.
fn table(capability: &str) -> Option<(&'static str, &'static str, &'static str)> {
    match capability {
        CHAT => Some((
            "chat_messages",
            "chat_id",
            "state IN ('waiting','in_flight')",
        )),
        super::resets::CREDIT => Some((
            "reset_rules",
            "rule_id",
            "capability='reset_credit' AND state IN ('counting','ready','held')",
        )),
        super::resets::MESSAGE => Some((
            "reset_rules",
            "rule_id",
            "capability='reset_message' AND state IN ('counting','ready','held')",
        )),
        _ => None,
    }
}

/// Messages another Codex home's than the one asked about.
#[derive(Default)]
pub struct Elsewhere {
    id: &'static str,
    ids: Vec<i64>,
}

impl Elsewhere {
    pub fn has(&self, row: &Row) -> bool {
        small(sql::get(row, self.id)).is_some_and(|id| self.ids.contains(&id))
    }
}

/// The first column of each row, a message's id.
fn ids(db: &Connection, query: &str, texts: &[&str]) -> Result<Vec<i64>> {
    let texts: Vec<_> = texts.iter().map(|text| sql::string(text)).collect();
    let rows = sql::tuples(db, query, &texts)?;
    Ok(rows.iter().filter_map(|row| small(&row[0])).collect())
}

const OWN: &str = "capability=?1 AND choice GLOB 'home:*' AND value";

/// Whether message `id` is not known to be another home's than `path`'s; `schema` names this edition's tables.
pub(crate) fn here(
    db: &Connection,
    schema: &str,
    capability: &str,
    id: i64,
    path: Option<String>,
) -> Result<bool> {
    let saved = sql::tuples(
        db,
        &format!("SELECT choice FROM {schema}.options WHERE {OWN}=?2"),
        &[sql::string(capability), sql::int(id)],
    )?;
    let Some(path) = path.filter(|path| !path.is_empty()) else {
        return Ok(saved.is_empty());
    };
    let expected = sql::string(&name(id, &path));
    Ok(saved.iter().all(|row| row[0] == expected))
}

/// The name an id's home is kept under.
fn name(id: i64, path: &str) -> String {
    format!("home:{id}:{}", digest(path))
}

/// Whether a chat message of `home` waits in this conversation, or is on its way there; of any home where none is named.
pub(super) fn waiting_here(db: &Connection, thread: &str, home: Option<&str>) -> Result<bool> {
    let pending =
        "SELECT chat_id FROM chat_messages WHERE thread_id=?1 AND state IN ('waiting','in_flight')";
    for id in ids(db, pending, &[thread])? {
        if home.map_or(Ok(true), |home| {
            here(db, "main", CHAT, id, Some(home.into()))
        })? {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) fn save(db: &Connection, capability: &str, id: i64, path: &str) -> Result<()> {
    sql::exec(
        db,
        "INSERT INTO options(capability,choice,value) VALUES (?,?,?)",
        &[
            sql::string(capability),
            sql::string(&name(id, path)),
            sql::int(id),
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
        let retained = if capability == super::resets::CREDIT {
            " UNION SELECT rule_id FROM credit_spends"
        } else {
            ""
        };
        let unbound = format!(
            "SELECT {id} FROM (SELECT {id} FROM {table} WHERE {pending}{retained}) WHERE {id} NOT IN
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
                &format!(
                    "DELETE FROM options WHERE {OWN} NOT IN (SELECT {id} FROM {table}{retained})"
                ),
                own,
            )?;
            for id in ids(db, &unbound, &[capability])? {
                save(db, capability, id, path)?;
            }
            Ok(())
        })
    }

    /// The messages of `capability` written for another home than `path`.
    pub fn elsewhere(&self, capability: &str, path: &str) -> Result<Elsewhere> {
        let Some((_, id, _)) = table(capability) else {
            return Ok(Elsewhere::default());
        };
        let ours = digest(path);
        let ids = self.read(|db| match db {
            None => Ok(Vec::new()),
            Some(db) => ids(
                db,
                &format!("SELECT value FROM options WHERE {OWN}=value AND choice<>'home:'||value||':'||?2"),
                &[capability, &ours],
            ),
        })?;
        Ok(Elsewhere { id, ids })
    }

    /// `rows` without the messages written for another home, those with no home yet bound to `path` first.
    pub fn of_home(&self, capability: &str, path: &str, mut rows: Vec<Row>) -> Result<Vec<Row>> {
        if rows.is_empty() {
            return Ok(rows);
        }
        self.bind_homes(capability, path)?;
        let others = self.elsewhere(capability, path)?;
        rows.retain(|row| !others.has(row));
        Ok(rows)
    }
}
