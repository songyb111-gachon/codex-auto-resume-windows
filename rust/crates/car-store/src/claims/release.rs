//! A claim let go: `release_claim`, `release_withdrawn` with its proofs, and `release_clears_client_id`.

use super::*;

/// `release_withdrawn`'s proofs.
#[derive(Clone, Debug)]
pub struct Withdrawn {
    pub window: f64,
    pub later_turn: bool,
    pub marker_rows: i64,
    pub row_present: bool,
    pub fresh: bool,
    pub target: String,
    pub next_retry_at: Option<f64>,
}

/// Whether releasing `row` also clears its `recovery_client_id` (v0.6.27 beta, seat GF2; DECISIONS.md "GF2's F2
/// question", pick (a); no reference): only a row the Goal try's P23 took back - its shown reason
/// `channel_not_taken`, its stored word `not_delivered_on_open` (car-machine's beta table), a row v0.6.26 and the
/// standard edition never write. The try's channel queued under a client id of its own, which the watch kept as the row's
/// proof; left on the row, the ordinary continuation that follows the release is correlated against it and, where Codex
/// gives that item a client id too, ends `ambiguous_receipt` instead of recovered. Every other release (a Pause, Observe
/// only, queue_for_open's and other_sessions' `not_delivered_on_open`) keeps it, exactly as v0.6.26's
/// `store/claims.py` does.
pub fn release_clears_client_id(row: &Row) -> bool {
    use car_machine::vocab_beta::{CHANNEL_NOT_TAKEN, stored_withdrawal};
    text_of(row, "last_error") == Some(CHANNEL_NOT_TAKEN)
        && text_of(row, "withdraw_reason") == Some(stored_withdrawal(CHANNEL_NOT_TAKEN))
}

impl Store {
    /// `release_claim(interruption_id, target, reason, now, next_retry_at=None, actor="engine")`: undo a claim
    /// whose send never started.
    pub fn release_claim(
        &self,
        interruption_id: &str,
        target: &str,
        reason: &str,
        now: f64,
        next_retry_at: Option<f64>,
        actor: &str,
    ) -> Result<bool> {
        check_now(now)?;
        if !(has(WAITING, target)
            || matches!(
                RecordState::parse(target),
                Some(
                    RecordState::Cancelled
                        | RecordState::Superseded
                        | RecordState::SupersededByUser
                )
            ))
        {
            return Err(Error::store("Invalid release target"));
        }
        self.transaction(|connection| {
            let Some(row) = self.row(connection, interruption_id)? else { return Ok(false) };
            if text_of(&row, "state") != Some(RecordState::Submitting.as_str())
                || !matches!(get(&row, "queue_id"), Value::Null)
                || matches!(get(&row, "submitted_at"), Value::Null)
                || was_resent(&row)
            {
                return Ok(false);
            }
            execute(
                connection,
                &format!(
                    "UPDATE interruptions SET state=?, submitted_at=NULL, last_error=?, next_retry_at=?, {}, cancel_requested=CASE WHEN ?='cancelled' THEN 1 ELSE cancel_requested END, outcome_at=coalesce(?, outcome_at) WHERE interruption_id=?",
                    priced(self, connection, &row, true)?
                ),
                &[
                    string(target),
                    string(reason),
                    Value::Float(next_retry_at.unwrap_or(now)),
                    string(target),
                    if has(WAITING, target) { Value::Null } else { Value::Float(now) },
                    string(interruption_id),
                ],
            )?;
            event(connection, now, "release_claim", Event {
                record: Some(&row),
                from_state: Some(RecordState::Submitting.as_str()),
                to_state: Some(target),
                reason: string(reason),
                actor,
                ..Event::default()
            })?;
            Ok(true)
        })
    }

    /// `release_withdrawn(interruption_id, now, ...)`: a continuation withdrawn for a Pause or Observe only
    /// back to waiting, every proof re-checked here. A row the Goal try's P23 took back also gives up its
    /// `recovery_client_id` ([`release_clears_client_id`], v0.6.27 beta); every other release keeps it, as v0.6.26 does.
    pub fn release_withdrawn(
        &self,
        interruption_id: &str,
        now: f64,
        proofs: &Withdrawn,
    ) -> Result<bool> {
        check_now(now)?;
        if !has(WAITING, &proofs.target) {
            return Err(Error::store("Invalid release target"));
        }
        self.transaction(|connection| {
            let Some(row) = self.row(connection, interruption_id)? else { return Ok(false) };
            let withdrawn_at = crate::value::number(get(&row, "withdrawn_at")).unwrap_or(f64::INFINITY);
            if text_of(&row, "state") != Some(RecordState::WithdrawnUnconfirmed.as_str())
                || !text_of(&row, "withdraw_reason").is_some_and(|reason| has(RELEASABLE_WITHDRAWALS, reason))
                || !truthy(get(&row, "withdraw_deleted"))
                || now - withdrawn_at < proofs.window
                || proofs.later_turn
                || proofs.marker_rows != 0
                || proofs.row_present
                || !proofs.fresh
                || truthy(get(&row, "cancel_requested"))
                || was_resent(&row)
            {
                return Ok(false);
            }
            execute(
                connection,
                &format!(
                    "UPDATE interruptions SET state=?, submitted_at=NULL, queue_id=NULL, withdraw_reason=NULL, withdrawn_at=NULL, withdraw_deleted=0, withdraw_failures=0, last_error='released_after_withdrawal', next_retry_at=?, {}{} WHERE interruption_id=?",
                    if release_clears_client_id(&row) { "recovery_client_id=NULL, " } else { "" },
                    priced(self, connection, &row, true)?
                ),
                &[string(&proofs.target), Value::Float(proofs.next_retry_at.unwrap_or(now)), string(interruption_id)],
            )?;
            event(connection, now, "release_withdrawn", Event {
                record: Some(&row),
                from_state: Some(RecordState::WithdrawnUnconfirmed.as_str()),
                to_state: Some(&proofs.target),
                reason: get(&row, "withdraw_reason").clone(),
                flags: FLAG_WITHDRAW_DELETED,
                ..Event::default()
            })?;
            Ok(true)
        })
    }
}
