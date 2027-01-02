//! A message that waits for the one before it, and the home both belong to.
use super::prompt_save::{SAME_HOME, digest, saved_home};
use super::sql::{float, string};
use super::{
    AdvancedState, Result,
    prompts::{PENDING, When},
    sql,
};
use crate::vocabulary::{PromptReason, PromptState, RecordState};
use car_machine::json::Value;
use rusqlite::Connection;

impl When {
    /// The one before gets this message's home here, where it has none yet. Bound later, by a look in
    /// another home, it would leave this message with nothing to wait for.
    pub(super) fn check_dependency(
        &self,
        db: &Connection,
        thread: &Value,
        position: &Value,
        edit: Option<&Value>,
    ) -> Result<()> {
        if !sql::truthy(&self.depends) {
            return Ok(());
        }
        let home = match edit {
            Some(id) => saved_home(db, id)?,
            None => super::py::text(&self.home).map_or(Value::Null, |p| sql::string(&digest(p))),
        };
        let before = sql::first(
            db,
            &format!(
                "SELECT p.prompt_id FROM prompts p WHERE p.thread_id=?1 AND p.position<?2
                 AND {SAME_HOME} ORDER BY p.position DESC LIMIT 1"
            ),
            &[thread.clone(), position.clone(), home.clone()],
        )?;
        let Some(before) = before else {
            return Err(super::Error::refused(
                crate::vocabulary::Refusal::DependencyUnknown.as_str(),
            ));
        };
        if home != Value::Null && saved_home(db, &before[0])? == Value::Null {
            sql::exec(
                db,
                "INSERT INTO options(capability,choice,value)
                 VALUES ('prompt_queue','home:'||?1||':'||?2,?1)",
                &[before[0].clone(), home],
            )?;
        }
        Ok(())
    }
}

impl AdvancedState {
    /// A local conversation switch says nothing about a copy in another home.
    pub fn conversation_off(&self, thread: &str, home: &str, now: f64) -> Result<i64> {
        self.end_queue(
            PromptReason::ConversationOff.as_str(),
            Some(thread),
            now,
            Some(home),
        )
    }

    pub(super) fn end_queue(
        &self,
        reason: &str,
        thread: Option<&str>,
        now: f64,
        home: Option<&str>,
    ) -> Result<i64> {
        let mut clauses = vec!["p.state IN (?,?,?)", "(c.state IS NULL OR c.state=?)"];
        let mut values = sql::words(PENDING);
        values.push(string(RecordState::Waiting.as_str()));
        if let Some(thread) = thread {
            clauses.push("p.thread_id=?");
            values.push(string(thread));
        }
        if let Some(home) = home {
            clauses.push(
                "(SELECT group_concat(choice) FROM options WHERE capability='prompt_queue'
                AND value=p.prompt_id AND choice GLOB 'home:'||p.prompt_id||':*')
                = 'home:'||p.prompt_id||':'||?",
            );
            values.push(string(&digest(home)));
        }
        self.transaction(false, |connection| {
            let Some(connection) = connection else {
                return Ok(0);
            };
            // A delivery acknowledged after cancellation must not open another slot.
            if thread.is_some() {
                sql::exec(connection,&format!("UPDATE prompts AS p SET occurrences=sent_count+1
                    WHERE state='ready' AND sent_count<occurrences AND record_id IN
                    (SELECT record_id FROM records WHERE state='in_flight') AND {}",clauses[2..].join(" AND ")),&values[4..])?;
            }
            super::unlaunched::withdraw(
                connection,
                super::unlaunched::Kind::Prompt,
                &clauses[1..]
                    .join(" AND ")
                    .replacen("(c.state IS NULL OR c.state=?)", "1", 1)
                    .replace("p.", "m."),
                &values[4..],
                reason,
            )?;
            let rows = sql::tuples(
                connection,
                &format!(
                    "SELECT p.prompt_id, p.record_id FROM prompts p LEFT JOIN records c ON c.record_id = p.record_id \
                     WHERE {}",
                    clauses.join(" AND ")
                ),
                &values,
            )?;
            for row in &rows {
                sql::exec(
                    connection,
                    "UPDATE prompts SET state=?, reason=?, words=NULL, finished_at=? WHERE prompt_id=?",
                    &[string(PromptState::Cancelled.as_str()), string(reason), float(now), row[0].clone()],
                )?;
                if !matches!(row[1], Value::Null) {
                    sql::exec(
                        connection,
                        "UPDATE records SET state=?, finished_at=? WHERE record_id=?",
                        &[string(RecordState::Cancelled.as_str()), float(now), row[1].clone()],
                    )?;
                }
            }
            Ok(rows.len() as i64)
        })
    }
}
