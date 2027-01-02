//! A message that could not go within a day of its time is dropped unsent, also where nothing looked in that day.

use car_machine::json::Value;

use super::{DUE_FOR, number, period};
use crate::runtime::AsText;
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

/// Whether `row` goes at `trigger`.
fn goes(row: &Row, trigger: PromptTrigger) -> bool {
    sql::get(row, "trigger").as_text() == Some(trigger.as_str())
}

/// The seconds between a series' occurrences; none for a message that goes once.
pub(super) fn every(row: &Row) -> Option<i64> {
    goes(row, PromptTrigger::Recurring).then(|| period(sql::get(row, "every")))?
}

/// Whether `row` was made ready by a clock that ran ahead: its own time is still to come.
pub(super) fn early(row: &Row, now: f64) -> bool {
    !goes(row, PromptTrigger::AfterTurn)
        && number(sql::get(row, "due_at")).is_ok_and(|due| now < due)
}

/// The last occurrence that fell by `now` of one due at `due`: that very one for a message that goes once.
pub(super) fn last(row: &Row, due: f64, now: f64) -> f64 {
    match every(row) {
        Some(every) => due + ((now - due) / every as f64).floor().max(0.0) * every as f64,
        None => due,
    }
}

/// Whether the occurrence of `due` could have gone for a day and did not: its day counts from its time, from when the
/// one before it in the queue was over, and from when it was given back. A message with no time of its own has none.
pub(super) fn a_day_late(row: &Row, queue: &[Row], due: f64, now: f64) -> Result<bool, ()> {
    if number(sql::get(row, "due_at")).is_err() {
        return Ok(false);
    }
    Ok(now - could_go(row, queue)?.max(due) >= DUE_FOR)
}

pub(super) fn overdue(row: &Row, queue: &[Row], now: f64) -> Result<bool, ()> {
    a_day_late(row, queue, number(sql::get(row, "due_at"))?, now)
}
