//! The rows of these steps for whatever keeps this PC awake, wakes it or turns it off: in the shape of core's records.
use super::*;

/// When the steps of a waiting row can begin: a time to come wakes this PC, and for a while after it the PC stays awake.
pub const WORK_AT: &str = "work_at";

/// Core's word for `stage`. A row of an account that is not signed in cannot go: nothing waits for it, and it did not go on.
fn state(stage: Stage, here: bool) -> &'static str {
    match stage {
        Stage::LimitSeen | Stage::ResetKnown if here => "waiting_reset",
        Stage::Claimed => "submitting",
        // The turn runs in the Cloud, whatever this PC does.
        Stage::Sent | Stage::Answering | Stage::Finished => "recovered",
        Stage::Cancelled => "cancelled",
        // Nothing here ever finds out more, so nobody waits for it.
        Stage::EndUnseen | Stage::SubmissionUnknown => "outcome_unverified",
        Stage::LimitSeen
        | Stage::ResetKnown
        | Stage::NotSent
        | Stage::Elsewhere
        | Stage::LimitAgain
        | Stage::Failed => "failed",
    }
}

impl Inner {
    pub(super) fn beside(&self) -> Result<Vec<Value>> {
        let Some((state, now)) = self.state() else {
            return Ok(Vec::new());
        };
        if state.cloud_armed()?.is_none() {
            return Ok(Vec::new());
        }
        let kept = state.cloud_kept(None)?;
        let history = state.cloud_usage()?;
        let owner = history.spans().last().map(|span| &span.owner);
        let (resets_at, held, held_until) = {
            let memory = lock(&self.memory);
            (memory.resets_at, memory.held, memory.held_until(now))
        };
        let opened = owner.and_then(|owner| match history.last(owner) {
            Some(Usage::Open) => history.opening(owner),
            _ => resets_at,
        });
        let claimed = kept.iter().filter_map(|(_, row)| row.claimed_at).max();
        // Held back: whatever holds it says when that ends. Several rows go one after another.
        let work_at = opened
            .filter(|_| !held)
            .map(|at| at.max(held_until).max(claimed.unwrap_or(0)));
        Ok(kept
            .into_iter()
            .map(|(scope, row)| {
                let here = owner.is_some_and(|owner| owner.scope() == scope);
                let word = self::state(row.state, here);
                let waits = word == "waiting_reset";
                let time = |at: Option<i64>| at.map_or(NULL.clone(), Value::from);
                let seen = row.failed_at.max(row.blocked_at);
                let row = [
                    ("interruption_id", Value::from(row.id.as_str())),
                    ("category", "usage_limit".into()),
                    ("state", word.into()),
                    ("detected_at", seen.into()),
                    ("submitted_at", time(row.claimed_at)),
                    ("outcome_at", time(row.ended_at.or(row.claimed_at))),
                    ("reset_at", opened.unwrap_or(seen).into()),
                    ("next_retry_at", NULL.clone()),
                    ("not_before", NULL.clone()),
                    ("hold", NULL.clone()),
                    ("queue_id", NULL.clone()),
                    ("last_error", NULL.clone()),
                    ("cancel_requested", 0.into()),
                    (WORK_AT, time(work_at.filter(|_| waits))),
                ];
                Value::Object(
                    row.map(|(key, value)| (key.into(), value))
                        .into_iter()
                        .collect(),
                )
            })
            .collect())
    }
}
