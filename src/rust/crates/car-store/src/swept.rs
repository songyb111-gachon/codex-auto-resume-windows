//! The listing of a look that comes back: a record that does not hold up is left out and named, and the others go on.
//!
//! Everything that judges a conversation as a whole - a claim, what was sent there, what a person is shown - still reads
//! all of it or nothing.

use car_machine::domain::newtypes::HomeKey;
use car_machine::domain::record::{Record, RecordRef};
use car_machine::domain::states::RecordState;

use crate::errors::{Error, Kind, Result};
use crate::machine::vocab::STATES;
use crate::records::selection;
use crate::session::Store;
use crate::validate::validated_record;
use crate::value::{Sql, rows_kept, string};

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
            let mut statement = connection.prepare(&keys)?;
            let named = rusqlite::params_from_iter(parameters.iter().map(Sql));
            let named = statement.query_map(named, |row| {
                Ok((row.get::<_, String>(0).ok(), row.get::<_, String>(1).ok()))
            })?;
            for key in named.collect::<rusqlite::Result<Vec<_>>>()? {
                // A record is only known by a word: what stands under anything else is not one.
                let found = match key.0.as_deref() {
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
                        id: key.0.unwrap_or_default(),
                        thread: key.1.unwrap_or_default(),
                    }),
                    Err(error) => return Err(error),
                }
            }
            Ok(())
        })?;
        Ok(swept)
    }
}
