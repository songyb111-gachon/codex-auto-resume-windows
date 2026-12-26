//! A save interrupted while placing pictures is not a hold that Go on can release.
use super::{Result, prompts::When, sql};
use car_machine::json::Value;
use rusqlite::Connection;

impl When {
    pub(super) fn initial(&self) -> Value {
        sql::string(if sql::truthy(&self.held) {
            "held"
        } else {
            "waiting"
        })
    }

    pub(super) fn saved(&self, db: &Connection, id: &Value) -> Result<()> {
        if self.request != Value::Null {
            sql::exec(
                db,
                "INSERT INTO options(capability,choice,value) VALUES ('prompt_queue','request:'||?,?)",
                &[self.request.clone(), id.clone()],
            )?;
        }
        if let Value::Array(images) = &self.pictures {
            sql::exec(
                db,
                "DELETE FROM options WHERE capability='prompt_queue' AND choice GLOB 'pictures:'||?||':*'",
                std::slice::from_ref(id),
            )?;
            if !images.is_empty() || sql::truthy(&self.held) {
                let ids = images
                    .iter()
                    .map(super::py::py_str)
                    .collect::<Vec<_>>()
                    .join(",");
                sql::exec(
                    db,
                    "INSERT INTO options(capability,choice,value) VALUES ('prompt_queue','pictures:'||?||':'||?,?)",
                    &[id.clone(), sql::string(&ids), id.clone()],
                )?;
            }
        }
        if sql::truthy(&self.held) {
            sql::exec(
                db,
                "INSERT OR REPLACE INTO options(capability,choice,value)
                VALUES ('prompt_queue','placing:'||?,1)",
                std::slice::from_ref(id),
            )?;
        }
        Ok(())
    }
}

pub(super) fn placed(db: &Connection, id: &Value, folder: &std::path::Path) -> Result<bool> {
    if pictures_missing(db, "main", folder, &super::py::py_str(id), None)? {
        return Ok(false);
    }
    let arg = std::slice::from_ref(id);
    if sql::exec(
        db,
        "UPDATE prompts SET state='waiting' WHERE prompt_id=? AND state='held' AND reason IS NULL",
        arg,
    )? == 0
    {
        return Ok(false);
    }
    sql::exec(
        db,
        "DELETE FROM options WHERE capability='prompt_queue' AND choice='placing:'||?",
        arg,
    )?;
    Ok(true)
}

/// Preserve a predecessor's result before deletion. Only its immediate successor depended on it.
pub(super) fn settle(db: &Connection, id: &Value, completed_only: bool) -> Result<()> {
    let Some(row) = sql::one(db, "SELECT thread_id,position,reason FROM prompts
        WHERE prompt_id=? AND (NOT ? OR (state='done' AND reason IN ('delivered','handed_over') AND words IS NULL))",
        &[id.clone(),Value::Bool(completed_only)])? else {return Ok(())};
    let change = if sql::get(&row, "reason") == &Value::from("delivered") {
        "depends=0"
    } else {
        "state='held',reason='dependency_failed'"
    };
    sql::exec(db,&format!("UPDATE prompts SET {change} WHERE depends=1 AND state='waiting'
        AND prompt_id=(SELECT prompt_id FROM prompts WHERE thread_id=? AND position>? ORDER BY position LIMIT 1)"),
        &[sql::get(&row,"thread_id").clone(),sql::get(&row,"position").clone()])?;
    Ok(())
}

pub(super) fn prune(db: &Connection, before: f64, limit: i64) -> Result<()> {
    sql::exec(
        db,
        "DELETE FROM options WHERE capability='prompt_queue' AND choice GLOB 'pictures:*'
        AND value NOT IN (SELECT prompt_id FROM prompts WHERE state IN ('waiting','ready','held'))",
        &[],
    )?;
    sql::exec(db,"DELETE FROM options WHERE capability='prompt_queue' AND choice GLOB 'request:*' AND value <=
        (SELECT max(prompt_id)-5000 FROM prompts) AND value NOT IN (SELECT prompt_id FROM prompts)",&[])?;
    let excess = sql::number(db, "SELECT count(*) FROM prompts", &[])? - limit;
    let rows = sql::tuples(db,"SELECT prompt_id FROM prompts
        WHERE state IN ('done','cancelled') AND (coalesce(finished_at,created_at) < ? OR prompt_id IN
        (SELECT prompt_id FROM prompts WHERE state IN ('done','cancelled') ORDER BY coalesce(finished_at,created_at) LIMIT ?))",
        &[Value::Float(before),sql::int(excess.max(0))])?;
    for row in &rows {
        settle(db, &row[0], false)?;
    }
    for row in rows {
        sql::exec(db, "DELETE FROM prompts WHERE prompt_id=?", &row)?;
    }
    sql::exec(
        db,
        "DELETE FROM options WHERE capability='prompt_queue' AND choice GLOB 'placing:*'
        AND NOT EXISTS(SELECT 1 FROM prompts WHERE choice='placing:'||prompt_id AND state='held')",
        &[],
    )?;
    Ok(())
}

pub(super) fn current(db: &Connection, row: &sql::Row) -> Result<bool> {
    let stored = sql::one(
        db,
        &format!("{} WHERE p.prompt_id=?", super::prompts::SELECT),
        std::slice::from_ref(sql::get(row, "prompt_id")),
    )?;
    Ok(stored.is_some_and(|stored| super::prompts::prompt_row(stored) == *row))
}

impl super::AdvancedState {
    /// Sweep only names already present when the current owners are read.
    pub fn sweep_images(&self, pending: &[String]) {
        crate::images::sweep_checked(self.folder(), pending, |id| {
            self.read(|db| match db {
                Some(db)=> sql::exists(db,"SELECT 1 FROM prompts WHERE prompt_id=? AND state IN ('ready','waiting','held')",&[Value::from(id)]),
                None=>Ok(false)
            }).unwrap_or(true)
        });
    }

    pub fn pictures_missing(&self, id: &str) -> bool {
        self.read(|db| match db {
            Some(db) => pictures_missing(db, "main", self.folder(), id, None),
            None => Ok(true),
        })
        .unwrap_or(true)
    }
}

// The copy names can tell us one of several is gone. Only the saved list can tell us all are gone.
pub(crate) fn pictures_missing(
    db: &Connection,
    schema: &str,
    folder: &std::path::Path,
    id: &str,
    channel: Option<bool>,
) -> Result<bool> {
    let expected = sql::first(
        db,
        &format!(
            "SELECT choice FROM {schema}.options WHERE capability='prompt_queue'
        AND choice GLOB 'pictures:'||?||':*'"
        ),
        &[Value::from(id)],
    )?;
    let actual = crate::images::of(folder, id);
    if let Some(expected) = expected {
        let ids: Vec<_> = actual.iter().map(|(id, _)| id.as_str()).collect();
        if expected[0] != sql::string(&format!("pictures:{id}:{}", ids.join(","))) {
            return Ok(true);
        }
    }
    Ok(!actual.is_empty() && (channel == Some(false) || crate::images::problem(folder, id)))
}

impl When {
    pub(super) fn duplicate(
        &self,
        db: &Connection,
        thread: &Value,
        words: &Value,
        trigger: &str,
    ) -> Result<Option<i64>> {
        if self.request == Value::Null {
            return Ok(None);
        }
        let token = super::py::text(&self.request)
            .filter(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or_else(super::Error::stale)?;
        let Some(old)=sql::first(db,"SELECT o.value,p.thread_id,p.words,p.state,p.trigger,p.every,p.occurrences,p.at,p.depends,p.while_running FROM options o LEFT JOIN prompts p ON p.prompt_id=o.value
            WHERE o.capability='prompt_queue' AND o.choice='request:'||?", &[Value::from(token)])? else {return Ok(None)};
        if old[1] != *thread
            || old[2] != *words
            || !matches!(super::py::text(&old[3]), Some("waiting" | "ready"))
            || old[4] != Value::from(trigger)
            || old[5] != self.every
            || !sql::py_eq(&old[6], &self.occurrences)
            || !sql::py_eq(&old[7], &self.at)
            || !sql::py_eq(&old[8], &self.depends)
            || old[9] != self.while_running
        {
            return Err(super::Error::stale());
        }
        // A replay must never run picture placement against an already published message.
        if matches!(&self.pictures,Value::Array(ids) if !ids.is_empty())
            || sql::exists(
                db,
                "SELECT 1 FROM options WHERE capability='prompt_queue' AND choice GLOB 'pictures:*' AND value=?",
                std::slice::from_ref(&old[0]),
            )?
        {
            return Err(super::Error::stale());
        }
        Ok(super::py::small(&old[0]))
    }

    pub(super) fn check_edit(
        &self,
        db: &Connection,
        id: &Value,
        folder: &std::path::Path,
    ) -> Result<()> {
        if self.revision == Value::Null {
            return Ok(());
        }
        let Value::Object(old) = &self.revision else {
            return Err(super::Error::stale());
        };
        let Some(row) = sql::one(
            db,
            "SELECT * FROM prompts WHERE prompt_id=?",
            std::slice::from_ref(id),
        )?
        else {
            return Err(super::Error::stale());
        };
        let row = super::prompts::prompt_row(row);
        for key in [
            "words",
            "trigger",
            "every",
            "occurrences",
            "due_at",
            "sent_count",
            "depends",
            "while_running",
            "created_at",
            "thread_id",
        ] {
            if !sql::py_eq(sql::get(old, key), sql::get(&row, key)) {
                return Err(super::Error::stale());
            }
        }
        let prompt = super::py::py_str(id);
        if let Some(Value::Array(images)) = old.get("images") {
            let ids = crate::images::of(folder, &prompt);
            if images.len()!=ids.len() || images.iter().zip(ids).any(|(im,(id,_))|
                !matches!(im,Value::Object(m) if sql::get(m,"id")==&sql::string(&id))) {
                return Err(super::Error::stale());
            }
        }
        Ok(())
    }
}

/// Turning the feature off while a request is out also ends the rest of that series.
pub(super) fn stop_series(db: &Connection) -> Result<()> {
    sql::exec(db,"UPDATE records SET withdraw=1 WHERE state='in_flight' AND record_id IN
        (SELECT record_id FROM prompts WHERE state='ready' AND (launching_at IS NOT NULL OR sent_at IS NOT NULL))",&[])?;
    sql::exec(
        db,
        "UPDATE prompts SET occurrences=sent_count+1 WHERE state='ready' AND sent_count<occurrences
        AND record_id IN (SELECT record_id FROM records WHERE state='in_flight' AND withdraw=1)",
        &[],
    )?;
    Ok(())
}

pub(super) fn stop_released(db: &Connection, key: &Value, now: f64) -> Result<()> {
    let args = [Value::Float(now), key.clone()];
    sql::exec(
        db,
        "UPDATE records SET state='cancelled', finished_at=?, withdraw=0 WHERE record_id=?",
        &args,
    )?;
    sql::exec(
        db,
        "UPDATE prompts SET state='cancelled', words=NULL, reason='by_person', finished_at=? WHERE record_id=?",
        &args,
    )?;
    Ok(())
}
