//! A continuation answers one turn in one home. Only digests are kept.
use super::{
    AdvancedState, Result,
    prompt_save::{digest, note},
    sql::{self, Row},
};
use car_machine::{json::Value, scalar::scalar_text};
use rusqlite::Connection;

pub struct Origin<'a> {
    pub ordinal: &'a Value,
    pub home: String,
    pub turn: String,
}

impl<'a> From<&'a Value> for Origin<'a> {
    // Older callers only have an ordinal. Assign their rows on first observation.
    fn from(ordinal: &'a Value) -> Self {
        Self {
            ordinal,
            home: String::new(),
            turn: String::new(),
        }
    }
}

fn fingerprint(turn: &str) -> String {
    crate::profiles::digest(turn.as_bytes())
}

impl Origin<'_> {
    pub(super) fn save(&self, db: &Connection, capability: &str, key: &str) -> Result<()> {
        if !self.home.is_empty() {
            let choice = format!(
                "home:{key}:{}:{}",
                digest(&self.home),
                fingerprint(&self.turn)
            );
            sql::exec(
                db,
                "INSERT INTO options(capability,choice,value) VALUES(?,?,1)",
                &[capability.into(), choice.into()],
            )?;
        }
        Ok(())
    }
}

pub(crate) fn matches(
    db: &Connection,
    schema: &str,
    capability: &str,
    key: &str,
    home: Option<&str>,
    turn: Option<&str>,
) -> Result<bool> {
    let rows = sql::tuples(
        db,
        &format!(
            "SELECT choice FROM {schema}.options WHERE capability=?1 AND choice >= 'home:'||?2||':' AND choice < 'home:'||?2||';'"
        ),
        &[capability.into(), key.into()],
    )?;
    if rows.is_empty() {
        return Ok(true);
    }
    let Some(home) = home else { return Ok(false) };
    let expected = format!("home:{key}:{}", digest(home));
    Ok(rows.len() == 1
        && rows.iter().all(|row| {
            let choice = scalar_text(&row[0]);
            choice == expected
                || choice
                    .strip_prefix(&expected)
                    .and_then(|suffix| suffix.strip_prefix(':'))
                    .is_some_and(|saved| {
                        turn.is_none_or(|id| !id.is_empty() && fingerprint(id) == saved)
                    })
        }))
}

impl AdvancedState {
    pub fn answers_turn(&self, row: &Row, home: &str, turn: &str) -> Result<bool> {
        self.read(|db| {
            db.map_or(Ok(false), |db| {
                matches(
                    db,
                    "main",
                    &scalar_text(sql::get(row, "capability")),
                    &scalar_text(sql::get(row, "answer_id")),
                    Some(home),
                    Some(turn),
                )
            })
        })
    }

    pub fn local_answers(&self, home: &str, rows: Vec<Row>) -> Result<Vec<Row>> {
        if rows.is_empty() {
            return Ok(rows);
        }
        // A delivered wrap-up can still create its answer after the window resets.
        let missing = "SELECT answer_id,capability FROM continuations c
            WHERE (finished_at IS NULL OR (kind='wrap_up' AND reason IN ('delivered','sent')))
            AND NOT EXISTS (SELECT 1 FROM options o WHERE o.capability=c.capability
                AND choice >= 'home:'||answer_id||':' AND choice < 'home:'||answer_id||';')";
        if self.read(|db| db.map_or(Ok(false), |db| sql::exists(db, missing, &[])))? {
            self.writing(|db| {
                for row in sql::tuples(db, missing, &[])? {
                    sql::exec(
                        db,
                        "INSERT INTO options(capability,choice,value) VALUES(?,?,1)",
                        &[row[1].clone(), note(&row[0], home).into()],
                    )?;
                }
                Ok(())
            })?;
        }
        self.read(|db| {
            let Some(db) = db else { return Ok(Vec::new()) };
            let mut found = Vec::new();
            for row in rows {
                if matches(
                    db,
                    "main",
                    &scalar_text(sql::get(&row, "capability")),
                    &scalar_text(sql::get(&row, "answer_id")),
                    Some(home),
                    None,
                )? {
                    found.push(row);
                }
            }
            Ok(found)
        })
    }

    pub fn kept_elsewhere(&self, thread: &str, home: &str) -> Result<bool> {
        self.read(|db| {
            db.map_or(Ok(false), |db| {
                sql::exists(
                    db,
                    "SELECT 1 FROM continuations c JOIN options o ON o.capability=c.capability
         AND o.choice GLOB 'home:'||c.answer_id||':*'
         WHERE c.capability='keep_going' AND c.thread_id=? AND c.finished_at IS NULL
         AND o.choice NOT GLOB 'home:'||c.answer_id||':'||?||'*'",
                    &[thread.into(), digest(home).into()],
                )
            })
        })
    }
}
