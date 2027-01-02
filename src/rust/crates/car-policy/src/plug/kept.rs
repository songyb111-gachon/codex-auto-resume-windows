//! The recoveries a plug keeps in a place of its own.
use car_machine::domain::states::RecordState;
use car_machine::json::{NULL, Str};
use car_machine::vocab_gen::domain_states::TERMINAL;

use crate::classify::value::Row;

/// One recovery that is not among core's records, in core's words.
#[derive(Debug, Clone, PartialEq)]
pub struct KeptRecovery {
    /// Shaped as the id of a record is.
    pub id: String,
    pub state: RecordState,
    pub detected_at: i64,
    pub reset_at: i64,
    pub submitted_at: Option<i64>,
    pub ended_at: Option<i64>,
    /// When its next step can begin, where that is known: a time to come wakes this PC, and it stays awake a while.
    pub work_at: Option<i64>,
}

impl KeptRecovery {
    /// Whether it still waits or runs.
    pub fn is_open(&self) -> bool {
        !TERMINAL.contains(&self.state.as_str())
    }

    /// As a row of core's, as far as the power settings read one.
    pub fn row(&self) -> Row {
        let time = |at: Option<i64>| at.map_or(NULL.clone(), Into::into);
        Row::from([
            (Str::new("interruption_id"), self.id.as_str().into()),
            (Str::new("category"), "usage_limit".into()),
            (Str::new("state"), self.state.as_str().into()),
            (Str::new("detected_at"), self.detected_at.into()),
            (Str::new("submitted_at"), time(self.submitted_at)),
            (Str::new("outcome_at"), time(self.ended_at)),
            (Str::new("reset_at"), self.reset_at.into()),
            (Str::new("next_retry_at"), NULL.clone()),
            (Str::new("not_before"), NULL.clone()),
            (Str::new("hold"), NULL.clone()),
            (Str::new("queue_id"), NULL.clone()),
            (Str::new("last_error"), NULL.clone()),
            (Str::new("cancel_requested"), 0.into()),
        ])
    }
}
