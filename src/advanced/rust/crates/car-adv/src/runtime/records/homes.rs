//! The edition's own messages in flight, of the Codex home that is driven now.

use car_machine::json::{Map, Value};

use crate::runtime::{Runtime, number};
use crate::state::Error;
use crate::state::sql::{self, Row};

impl Runtime {
    /// The messages of `capability` in `rows` that went in `home`, every one still to go bound to its own first. One of
    /// another home is not looked for in this one's queue and turns: it is watched again when its home is, and where it
    /// went a day ago or more its end is not known (`over`, by its record).
    pub(super) fn at_home(
        &self,
        capability: &str,
        id: &str,
        rows: Vec<Row>,
        home: Option<String>,
        over: &mut Vec<Value>,
    ) -> Result<Vec<Row>, Error> {
        let Some(home) = home else { return Ok(rows) };
        self.state.bind_homes(capability, &home)?;
        let others = match rows.is_empty() {
            true => return Ok(rows),
            false => self.state.elsewhere(capability, &home)?,
        };
        let (away, here): (Vec<Row>, Vec<Row>) = rows
            .into_iter()
            .partition(|row| others.contains(sql::get(row, id)));
        for row in away {
            let sent = ["sent_at", "launching_at"]
                .iter()
                .find_map(|name| number(sql::get(&row, name)));
            if sent.is_some_and(|sent| self.now() - sent >= crate::engine::promptqueue::DUE_FOR) {
                let mut record = Map::new();
                record.insert("record_id".into(), sql::get(&row, "record_id").clone());
                over.push(Value::Object(record));
            }
        }
        Ok(here)
    }
}
