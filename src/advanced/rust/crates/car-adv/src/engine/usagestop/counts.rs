//! Whether a message still counting falls due at the reset a stopped conversation waits for.

use super::*;

// A withheld list of reset rules says nothing about which words should go.
pub(super) fn choices_available(bound: &Bound) -> bool {
    matches!(
        bound.call(|scoped| scoped.state.mark("account_switch", "holds_pending")),
        Ok(None)
    )
}

/// `_counts_here(rule, window, row, rows, now)`: whether a counting message falls due at the very reset continuation
/// `row` waits for, by reset_message's own guard - or its occasion counted already since the stop.
pub fn counts_here(
    rule: &Row,
    window: Option<&Row>,
    row: &Row,
    rows: &[(Family, Row)],
    now: f64,
) -> Result<bool, Raised> {
    if let Some(window) = window
        && resetwatch::due(rule, Some(window))?
        && is_time(cell(window, "last_closed_at"))
        && num(cell(window, "last_closed_at"))? >= num(cell(row, "created_at"))?
    {
        return Ok(true);
    }
    let reset = first_window(rows, cell(row, "chain"))
        .map_or(&car_machine::json::NULL, |meter| cell(meter, "reset_at"));
    if !is_time(reset) {
        return Ok(false);
    }
    let length = num(cell(row, "chain"))? * 60.0;
    let mut reset_at = num(reset)?;
    if reset_at - length > num(cell(row, "created_at"))? {
        reset_at -= length;
    }
    let reset_value = if reset_at.fract() == 0.0
        && matches!(reset, Value::Int(_))
        && matches!(cell(row, "chain"), Value::Int(_))
    {
        Value::from(reset_at as i64)
    } else {
        Value::from(reset_at)
    };
    let mut record = Map::new();
    record.insert("category".into(), Value::from("usage_limit"));
    record.insert("reset_at".into(), reset_value);
    crate::engine::resetmessage::same_reset(rule, window, &Value::Object(record), now)
}
