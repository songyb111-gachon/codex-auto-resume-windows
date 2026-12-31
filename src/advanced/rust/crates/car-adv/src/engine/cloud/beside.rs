//! The rows of these steps for whatever keeps this PC awake, wakes it or turns it off: in core's words.
use super::*;
use car_machine::domain::states::RecordState;

/// Core's word for `stage`. A row of an account that is not signed in cannot go: nothing waits for it, and it did not go on.
fn state(stage: Stage, here: bool) -> RecordState {
    match stage {
        Stage::LimitSeen | Stage::ResetKnown if here => RecordState::WaitingReset,
        Stage::Claimed => RecordState::Submitting,
        // The turn runs in the Cloud, whatever this PC does.
        Stage::Sent | Stage::Answering | Stage::Finished => RecordState::Recovered,
        Stage::Cancelled => RecordState::Cancelled,
        // Nothing here ever finds out more, so nobody waits for it.
        Stage::EndUnseen | Stage::SubmissionUnknown => RecordState::OutcomeUnverified,
        Stage::LimitSeen
        | Stage::ResetKnown
        | Stage::NotSent
        | Stage::Elsewhere
        | Stage::LimitAgain
        | Stage::Failed => RecordState::Failed,
    }
}

impl Inner {
    pub(super) fn beside(&self) -> Result<Vec<KeptRecovery>> {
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
                let state = self::state(row.state, here);
                let seen = row.failed_at.max(row.blocked_at);
                KeptRecovery {
                    id: row.id,
                    state,
                    detected_at: seen,
                    reset_at: opened.unwrap_or(seen),
                    submitted_at: row.claimed_at,
                    ended_at: row.ended_at.or(row.claimed_at),
                    work_at: work_at.filter(|_| state == RecordState::WaitingReset),
                }
            })
            .collect())
    }
}
