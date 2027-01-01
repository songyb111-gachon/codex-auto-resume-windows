//! Windows and reading timestamps belong to a Codex home, even when two
//! homes use the same bucket. The active set stays in the original tables.
//! Switching the sets is a single write. Older readers ignore the parked sets.
use super::{
    AdvancedState, Error, Result, arming,
    prompt_save::digest,
    py,
    resets::{CREDIT, MESSAGE, READING, family, keyed},
    sql,
    sql::{Row, int, py_eq},
};
use rusqlite::Connection;

fn switch(db: &Connection, home: &str) -> Result<()> {
    // Before there was an owner mark the adopted rules may already
    // identify the home of the open windows. Prefer that evidence.
    let owner = "SELECT substr(choice,7) FROM options
                 WHERE capability='reset_message' AND choice GLOB 'owner:*'
                 UNION ALL
                 SELECT min(substr(o.choice,-64)) FROM options o
                 JOIN reset_rules r ON r.capability=o.capability AND r.rule_id=o.value
                 WHERE o.choice GLOB 'home:*' AND r.adopted_at IS NOT NULL
                   AND r.state IN ('counting','ready','held')
                 HAVING count(DISTINCT substr(o.choice,-64))=1
                 LIMIT 1";
    let old: Option<String> = db
        .prepare(owner)?
        .query_map([], |row| row.get(0))?
        .next()
        .transpose()?;
    if let Some(old) = old.filter(|old| old != home) {
        db.execute("INSERT INTO options SELECT 'reset_message','window:'||?1||':'||
        json_array(bucket,minutes,open_reset_at,open_full,last_closed_at,resets,hits,seen_at,misses),1 FROM windows",[&old])?;
        db.execute("INSERT INTO options SELECT 'reset_message','reading:'||?1||':'||
        json_array(read_at,asked_at,applied_at,signal_at,credits,expiry_known,nearest_expiry),1 FROM readings",[&old])?;
        db.execute_batch("DELETE FROM windows;
        UPDATE readings SET read_at=NULL,asked_at=NULL,applied_at=NULL,signal_at=NULL,credits=NULL,expiry_known=NULL,nearest_expiry=NULL;
        DELETE FROM options WHERE capability='reset_message' AND choice GLOB 'owner:*';")?;
        db.execute("INSERT INTO windows(bucket,minutes,open_reset_at,open_full,last_closed_at,resets,hits,seen_at,misses)
        SELECT j->>0,j->>1,j->>2,j->>3,j->>4,j->>5,j->>6,j->>7,j->>8 FROM
        (SELECT substr(choice,length(?1)+2) j FROM options WHERE capability='reset_message' AND choice GLOB ?1||':*')",[format!("window:{home}")])?;
        db.execute("INSERT OR REPLACE INTO readings(singleton,read_at,asked_at,applied_at,signal_at,credits,expiry_known,nearest_expiry)
        SELECT 1,j->>0,j->>1,j->>2,j->>3,j->>4,j->>5,j->>6 FROM
        (SELECT substr(choice,length(?1)+2) j FROM options WHERE capability='reset_message' AND choice GLOB ?1||':*')",[format!("reading:{home}")])?;
        db.execute(
            "DELETE FROM options WHERE capability='reset_message' AND
          (choice GLOB 'window:'||?1||':*' OR choice GLOB 'reading:'||?1||':*')",
            [home],
        )?;
    }
    db.execute(
        "INSERT OR IGNORE INTO options VALUES('reset_message','owner:'||?,1)",
        [home],
    )?;
    Ok(())
}

impl AdvancedState {
    pub fn local_rules(&self, home: &str, mut rules: Vec<sql::Row>) -> Result<Vec<sql::Row>> {
        for capability in [MESSAGE, CREDIT] {
            self.bind_homes(capability, home)?;
            let others = self.elsewhere(capability, home)?;
            rules.retain(|rule| !others.has(rule));
        }
        let id = digest(home);
        let needed = "SELECT 1 FROM reset_rules WHERE NOT EXISTS
            (SELECT 1 FROM options WHERE capability='reset_message' AND choice='owner:'||?)";
        if self.read(|db| {
            db.map_or(Ok(false), |db| {
                sql::exists(db, needed, &[id.clone().into()])
            })
        })? {
            self.writing(|db| switch(db, &id))?;
        }
        Ok(rules)
    }
}

use car_machine::json::Value;

pub struct Adoption {
    pub rule: i64,
    pub base: i64,
    pub at: f64,
}

impl AdvancedState {
    // ------------------------------------------------------------------ windows
    /// `windows()`: {(bucket, minutes): the window's row} for every window counted.
    pub fn windows(&self) -> Result<Vec<((Value, Value), Row)>> {
        let rows = self.read(|connection| match connection {
            None => Ok(Vec::new()),
            Some(connection) => sql::all(connection, "SELECT * FROM windows", &[]),
        })?;
        Ok(keyed(rows))
    }

    /// `save_windows(rows)`: the windows counted, exactly these.
    pub fn save_windows(&self, rows: &Value) -> Result<()> {
        self.save_and_adopt(rows, &[])
    }
    pub fn save_and_adopt(&self, rows: &Value, adoptions: &[Adoption]) -> Result<()> {
        self.transaction(false, |connection| {
            let Some(connection) = connection else {
                return Ok(());
            };
            for adoption in adoptions {
                let adopted = connection.execute(
                    "UPDATE reset_rules SET base=?,adopted_at=? WHERE rule_id=? AND state='counting' AND adopted_at IS NULL",
                    rusqlite::params![adoption.base, adoption.at, adoption.rule],
                )?;
                if adopted != 1 { return Err(Error::stale()); }
            }
            let mut kept = Vec::new();
            for row in arming::iterate(rows)? {
                let window = family(&py::item(&row, "bucket")?, &py::item(&row, "minutes")?)?;
                kept.push(window.clone());
                let open_full = int(i64::from(sql::truthy(&py::item(&row, "open_full")?)));
                sql::exec(
                    connection,
                    "INSERT OR REPLACE INTO windows (bucket, minutes, open_reset_at, open_full, last_closed_at, \
                     resets, hits, seen_at, misses) VALUES (?,?,?,?,?,?,?,?,?)",
                    &[
                        window.0,
                        window.1,
                        py::item(&row, "open_reset_at")?,
                        open_full,
                        py::item(&row, "last_closed_at")?,
                        py::item(&row, "resets")?,
                        py::item(&row, "hits")?,
                        py::item(&row, "seen_at")?,
                        py::item(&row, "misses")?,
                    ],
                )?;
            }
            for stored in sql::tuples(connection, "SELECT bucket, minutes FROM windows", &[])? {
                if !kept
                    .iter()
                    .any(|(bucket, minutes)| py_eq(bucket, &stored[0]) && py_eq(minutes, &stored[1]))
                {
                    sql::exec(
                        connection,
                        "DELETE FROM windows WHERE bucket=? AND minutes=?",
                        &[stored[0].clone(), stored[1].clone()],
                    )?;
                }
            }
            Ok(())
        })
    }

    // ------------------------------------------------------------------ the last reading
    /// `reading()`: the one row of `readings`, or its empty form with no file.
    pub fn reading(&self) -> Result<Row> {
        let row = self.read(|connection| match connection {
            None => Ok(None),
            Some(connection) => sql::one(connection, "SELECT * FROM readings", &[]),
        })?;
        Ok(match row {
            None => READING
                .iter()
                .map(|name| (sql::key(name), Value::Null))
                .collect(),
            Some(mut row) => {
                row.shift_remove("singleton");
                row
            }
        })
    }

    /// `set_reading(**values)`: some fields of the last reading written, and nothing else of it.
    pub fn set_reading(&self, values: &[(String, Value)]) -> Result<()> {
        if values.is_empty()
            || !values
                .iter()
                .all(|(name, _)| READING.contains(&name.as_str()))
        {
            return Err(Error::state("invalid reading"));
        }
        let mut sorted: Vec<_> = values.iter().collect();
        sorted.sort_by(|a, b| a.0.cmp(&b.0));
        self.transaction(false, |connection| {
            let Some(connection) = connection else {
                return Ok(());
            };
            let sets: Vec<String> = sorted.iter().map(|(name, _)| format!("{name}=?")).collect();
            let parameters: Vec<_> = sorted.iter().map(|(_, value)| value.clone()).collect();
            sql::exec(
                connection,
                &format!("UPDATE readings SET {} WHERE singleton=1", sets.join(", ")),
                &parameters,
            )?;
            Ok(())
        })
    }
}
