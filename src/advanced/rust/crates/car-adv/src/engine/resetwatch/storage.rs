//! Storage of a complete reading and the rules adopted by it.
use super::*;

impl Resets {
    pub fn save_windows(&self, rows: Vec<Row>) -> Result<(), Failed> {
        self.save_and_adopt(rows, &[])
    }
    pub(super) fn save_and_adopt(
        &self,
        rows: Vec<Row>,
        adoptions: &[Adoption],
    ) -> Result<(), Failed> {
        let rows = Value::Array(rows.into_iter().map(Value::Object).collect());
        self.call(|scoped| {
            scoped.handle().writing()?;
            if scoped
                .state
                .mark("account_switch", "holds_pending")?
                .is_some()
            {
                return Ok(());
            }
            scoped.state.save_and_adopt(&rows, adoptions)
        })
    }

    pub fn set_reading(&self, values: &[(String, Value)]) -> Result<(), Failed> {
        self.call(|scoped| {
            scoped.handle().writing()?;
            scoped.state.set_reading(values)
        })
    }
}
