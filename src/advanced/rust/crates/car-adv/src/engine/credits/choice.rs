use super::*;
use car_machine::domain::usage::UsageWindow;

/// Read once per rule snapshot. The final live check remains in the guard.
pub(super) struct Choice<'a> {
    pub id: &'a Value,
    pub counter: resetwatch::Counter<'a>,
    pub family: Family,
    pub created: &'a Value,
    pub reason: &'a Value,
    pub repeat: bool,
    pub ask_first: bool,
}
impl<'a> Choice<'a> {
    pub fn read(row: &'a Row) -> Self {
        Self {
            id: get(row, "rule_id"),
            counter: resetwatch::Counter::read(row),
            family: resetwatch::family_of(row),
            created: get(row, "created_at"),
            reason: get(row, "reason"),
            repeat: car_machine::pyval::truthy(get(row, "repeat")),
            ask_first: car_machine::pyval::truthy(get(row, "ask_first")),
        }
    }
}

/// A detailed reading has already passed the stored-window projection.
pub(super) struct Detail<'a> {
    windows: &'a Value,
    pub credits: &'a Value,
    pub known: bool,
    pub nearest: &'a Value,
}
impl<'a> Detail<'a> {
    pub fn read(source: &'a Value) -> Self {
        Self {
            windows: field(source, "windows"),
            credits: field(source, "credits"),
            known: car_machine::pyval::truthy(field(source, "expiry_known")),
            nearest: field(source, "nearest_expiry"),
        }
    }
    pub fn window(&self, family: &Family) -> Result<Option<UsageWindow<'a>>, Raised> {
        let Some(raw) = resetwatch::selected(self.windows, family)? else {
            return Ok(None);
        };
        UsageWindow::read(raw).map_err(|fault| Raised::new(fault.class()))
    }
}

impl Inner {
    /// Whether a recovery waits for usage now.
    pub(super) fn awaits_usage(&self, view: &dyn View) -> Result<bool, Raised> {
        let rows = view.records_in(resetwatch::waiting_states());
        for row in rows.unwrap_or_default() {
            if is_word(
                super::super::usage::get_of(&row, "category")?,
                "usage_limit",
            ) {
                return Ok(true);
            }
        }
        let cloud =
            |bound: &Bound| bound.with(|scoped| super::super::cloud::uses_a_credit(scoped.state));
        Ok(self.bound.as_ref().and_then(cloud) == Some(true))
    }
}
