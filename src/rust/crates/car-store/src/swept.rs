//! The listing of a look that comes back: a record that does not hold up is left out and named, and the others go on.
//!
//! Everything that judges a conversation as a whole - a claim, what was sent there, what a person is shown - still reads
//! all of it or nothing.

use car_machine::domain::newtypes::HomeKey;
use car_machine::domain::record::{Record, RecordRef};
use car_machine::domain::states::RecordState;
use car_machine::json::Value;
use rusqlite::Connection;

use crate::errors::{Error, Kind, Result};
use crate::machine::vocab::STATES;
use crate::session::Store;
use crate::validate::validated_record;
use crate::value::{Sql, marks, rows_kept, string, words};

pub(crate) const OLDEST_FIRST: &str = " ORDER BY detected_at, interruption_id";

/// A stored record that cannot be used as it reads, and its conversation: both as they are written, or empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut {
    pub id: String,
    pub thread: String,
}

#[derive(Debug, Default)]
pub struct Swept {
    pub records: Vec<Record>,
    pub left_out: Vec<LeftOut>,
}

/// The words of `states` in the order the store knows them.
pub(crate) fn state_words(states: &[RecordState]) -> Vec<&'static str> {
    STATES
        .iter()
        .copied()
        .filter(|word| states.iter().any(|state| state.as_str() == *word))
        .collect()
}

pub(crate) fn home_text(home: Option<&HomeKey>) -> Result<Option<&str>> {
    home.map(|key| {
        key.as_text()
            .as_str()
            .ok_or_else(|| Error::store("Invalid home_key"))
    })
    .transpose()
}

/// The restriction to these states, this home and what is still followed, with its parameters.
pub(crate) fn selection(
    wanted: &[&str],
    home_key: Option<&str>,
    follow: Option<(f64, f64)>,
) -> (String, Vec<Value>) {
    let mut parameters = words(wanted);
    let home = match home_key {
        Some(home) => {
            parameters.push(string(home));
            " AND home_key=?"
        }
        None => "",
    };
    // still_followed: never age out a queue receipt or a missing timestamp.
    let live = if let Some((now, window)) = follow {
        parameters.extend([now, now, window].map(Value::Float));
        " AND (state<>'submission_unknown' OR queue_id IS NOT NULL OR
             ?-coalesce(nullif(submitted_at,0),nullif(detected_at,0),?)<=?)"
    } else {
        ""
    };
    let filter = format!(" AND state IN ({}){home}{live}", marks(wanted.len()));
    (filter, parameters)
}

impl Store {
    /// [`Store::records_at`] for a look that goes on past a damaged record. A schema that is not this version's and a
    /// database that cannot be read are still the refusal of the whole listing.
    pub fn swept(
        &self,
        states: &[RecordState],
        home_key: Option<&HomeKey>,
        follow: Option<(f64, f64)>,
        wanted: &mut dyn FnMut(RecordRef<'_>) -> bool,
    ) -> Result<Swept> {
        let states = state_words(states);
        let mut swept = Swept::default();
        if states.is_empty() {
            return Ok(swept);
        }
        let (filter, parameters) = selection(&states, home_text(home_key)?, follow);
        let keys = format!(
            "SELECT interruption_id, thread_id FROM interruptions WHERE 1{filter}{OLDEST_FIRST}"
        );
        let one = format!("{} WHERE interruption_id=?", self.record_sql);
        self.read(|connection| {
            for key in named(connection, &keys, &parameters)? {
                // A record is only known by a word: what stands under anything else is not one.
                let found = match key.id.as_deref() {
                    None => Err(Error::store("Invalid interruption_id")),
                    Some(id) => match rows_kept(connection, &one, &[string(id)]) {
                        Ok(rows) => rows.into_iter().map(validated_record).collect(),
                        Err(rusqlite::Error::FromSqlConversionFailure(..)) => {
                            Err(Error::store("Invalid record text"))
                        }
                        Err(error) => return Err(error.into()),
                    },
                };
                match found {
                    Ok::<Vec<_>, _>(rows) => swept.records.extend(
                        rows.into_iter()
                            .map(Record::from_row)
                            .filter(|record| wanted(record.as_ref())),
                    ),
                    Err(Error::Store(Kind::Store, _)) => swept.left_out.push(LeftOut {
                        id: key.id.unwrap_or_default(),
                        thread: key.thread.unwrap_or_default(),
                    }),
                    Err(error) => return Err(error),
                }
            }
            Ok(())
        })?;
        Ok(swept)
    }
}

struct Key {
    id: Option<String>,
    thread: Option<String>,
}

fn named(connection: &Connection, sql: &str, parameters: &[Value]) -> Result<Vec<Key>> {
    let mut statement = connection.prepare(sql)?;
    let keys = statement.query_map(
        rusqlite::params_from_iter(parameters.iter().map(Sql)),
        |row| {
            Ok(Key {
                id: row.get(0).ok(),
                thread: row.get(1).ok(),
            })
        },
    )?;
    Ok(keys.collect::<rusqlite::Result<_>>()?)
}
