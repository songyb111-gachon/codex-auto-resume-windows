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

impl Resets {
    // No home means no observation. A known home with no rules, by
    // contrast, may discard the windows it no longer needs.
    pub(super) fn snapshot(
        &self,
        capability: Option<&str>,
        pending: &Value,
    ) -> Result<Option<Vec<Row>>, Failed> {
        let word = capability.map_or(Null, Value::from);
        self.call(|scoped| {
            let rules = scoped.state.reset_rules(&word, pending)?;
            let Ok(home) = crate::codex::home::codex_home(&scoped.state.paths) else {
                return Ok(None);
            };
            if home.is_empty()
                || scoped
                    .state
                    .mark("account_switch", "holds_pending")?
                    .is_some()
            {
                return Ok(None);
            }
            scoped.state.local_rules(&home, rules).map(Some)
        })
    }
}
