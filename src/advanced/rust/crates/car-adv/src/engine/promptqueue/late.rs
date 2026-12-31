//! A message that could not go within a day of its time is dropped unsent, also where nothing looked in that day.

use car_machine::json::Value;

use super::{DUE_FOR, number, period, plus, word};
use crate::state::prompts::same_queue;
use crate::state::sql::{self, Row};
use crate::vocabulary::PromptTrigger;

/// `could_go(row, queue)`: when a ready occurrence could first go.
pub(crate) fn could_go(row: &Row, queue: &[Row]) -> Result<f64, ()> {
    let due = number(sql::get(row, "due_at"))?;
    let waiting = match sql::get(row, "waiting_since") {
        found if car_machine::pyval::truthy(found) => number(found)?,
        _ => due,
    };
    let position = sql::get(row, "position");
    let mut latest = due.max(waiting);
    for other in queue {
        let before = matches!(
            car_machine::pyval::order(sql::get(other, "position"), position),
            Ok(Some(std::cmp::Ordering::Less))
        );
        if before
            && same_queue(row, other)
            && !matches!(sql::get(other, "finished_at"), Value::Null)
        {
            latest = latest.max(number(sql::get(other, "finished_at"))?);
        }
    }
    Ok(latest)
}

/// The seconds between a series' occurrences; none for a message that goes once.
pub(super) fn every(row: &Row) -> Option<i64> {
    let recurring = word(PromptTrigger::Recurring.as_str());
    match sql::py_eq(sql::get(row, "trigger"), &recurring) {
        true => period(sql::get(row, "every")),
        false => None,
    }
}

/// Whether `row` was made ready by a clock that ran ahead: its own time is still to come.
pub(super) fn early(row: &Row, now: f64) -> Result<bool, ()> {
    let after_turn = word(PromptTrigger::AfterTurn.as_str());
    match sql::get(row, "due_at") {
        Value::Null => Ok(false),
        _ if sql::py_eq(sql::get(row, "trigger"), &after_turn) => Ok(false),
        due => Ok(now < number(due)?),
    }
}

/// The last occurrence of `row` that fell by `now`: its own time for a message that goes once.
pub(super) fn last(row: &Row, now: f64) -> Value {
    let due = sql::get(row, "due_at");
    let fell = || {
        let every = every(row)?;
        let late = ((now - number(due).ok()?) / every as f64).floor() as i64;
        plus(due, late.max(0).checked_mul(every)?).ok()
    };
    fell().unwrap_or_else(|| due.clone())
}

/// Whether the occurrence of `due` could have gone for a day and did not: its day counts from its time, from when the
/// one before it in the queue was over, and from when it was given back. A message with no time of its own has none.
pub(super) fn a_day_late(row: &Row, queue: &[Row], due: &Value, now: f64) -> Result<bool, ()> {
    if matches!(sql::get(row, "due_at"), Value::Null) {
        return Ok(false);
    }
    Ok(now - could_go(row, queue)?.max(number(due)?) >= DUE_FOR)
}
