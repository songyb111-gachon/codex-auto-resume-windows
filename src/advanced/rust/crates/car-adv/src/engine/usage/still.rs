//! Whether a wrap-up that waited (quiet hours, a turn that would not take it) is still right when it may go.

use super::*;

/// What a wrap-up made of a window's reading is worth now.
enum Now {
    /// That very window, read lately, is still at its number.
    Due,
    /// Not known: the reading is old, or none was made since.
    Unknown,
    /// The window has reset since: another one is counted.
    Over,
}

impl UsageWrapUp {
    /// Only the waiting wrap-ups whose own turn is still running.
    pub(super) fn still_due(&self, bound: &Bound, waiting: Vec<Row>) -> Vec<Row> {
        let Ok(source) = self.source() else {
            return waiting;
        };
        let mut kept = Vec::new();
        for row in waiting {
            let thread = cell(&row, "thread_id").clone();
            let latest = match source.latest(&self.world, &thread_text(&thread)) {
                Ok(latest) => latest,
                Err(_) => {
                    kept.push(row);
                    continue;
                }
            };
            let running = latest.as_ref().is_some_and(|latest| {
                eq(field(latest, "ordinal"), cell(&row, "ordinal"))
                    && is_word(field(latest, "status"), "inProgress")
            });
            if running {
                kept.push(row);
            } else {
                end(bound, &row);
            }
        }
        kept
    }

    /// Of those, the ones still in the very window they were made for, by a reading that would make them now: the rest
    /// ends, or waits for a reading. An `Err`: nothing is known now.
    pub(super) fn in_their_window(
        &self,
        bound: &Bound,
        waiting: Vec<Row>,
    ) -> Result<Vec<Row>, Raised> {
        let options = bound.call(|scoped| scoped.options())?;
        let wrap = Wrap::read(&options);
        let on = acting(&options);
        let rows = bound.call(meter_rows)?;
        let read = of_account(&self.world, &rows, &self.paths, Some(bound))?;
        let mut kept = Vec::new();
        for row in waiting {
            match window_now(&row, &read, &wrap, &on, bound.now())? {
                Now::Due => kept.push(row),
                Now::Unknown => {}
                Now::Over => end(bound, &row),
            }
        }
        Ok(kept)
    }
}

/// `row` ends: what it says is of a turn or a window that is over.
fn end(bound: &Bound, row: &Row) {
    let _ = bound.call(|scoped| {
        scoped.handle().continuations_writing()?;
        scoped
            .state
            .end_answer(cell(row, "answer_id"), &scoped.capability, "superseded")
    });
}

fn window_now(
    row: &Row,
    read: &[Row],
    wrap: &Wrap<'_>,
    on: &[i64],
    now: f64,
) -> Result<Now, Raised> {
    let mut over = false;
    for window in read {
        let minutes = cell(window, "minutes");
        if !eq(minutes, cell(row, "chain")) || now - num(cell(window, "read_at"))? > FRESH {
            continue;
        }
        let made = made_for(cell(row, "thread_id"), window);
        if eq(&made, cell(row, "answer_id")) {
            let due =
                acts_on(on, minutes) && reached(window, wrap.thresholds.threshold(minutes), now)?;
            return Ok(if due { Now::Due } else { Now::Unknown });
        }
        over = true;
    }
    Ok(if over { Now::Over } else { Now::Unknown })
}

/// The one wrap-up a conversation gets in a window.
pub(super) fn made_for(thread: &Value, window: &Row) -> Value {
    Value::from(answer_key(&[
        Value::from(WRAP_UP),
        thread.clone(),
        cell(window, "bucket").clone(),
        cell(window, "minutes").clone(),
        cell(window, "reset_at").clone(),
    ]))
}
