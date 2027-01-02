//! Correlating a marker to the exact turn it started.

use super::*;

/// Whether the send is uncertain, and for this reason.
fn uncertain_for(row: &Row, reason: &str) -> bool {
    state_of(row) == Some(RecordState::SubmissionUnknown)
        && columns(row).last_error().as_str() == Some(reason)
}

fn pending(row: &Row, reason: &str, now: f64, delay: f64) -> bool {
    let left = columns(row).timestamp(Timestamp::NextRetry).or_zero() - now;
    uncertain_for(row, reason) && left > 0. && left <= delay
}

/// The uncertain decision is durable before dropping dispatch. A later
/// receipt, a different claim or a corrected history invalidates the work.
/// Re-read the queued items here so a slow delete never holds dispatch.
pub(super) fn duplicates<H: Host>(
    host: &mut H,
    row: &Row,
    checked_empty: bool,
    held: Option<std::sync::MutexGuard<'_, ()>>,
) -> Result<(), Fault> {
    // Stops were checked first. Pace only cleanup, independently of the
    // longer wait for an ambiguous receipt to become attributable.
    let pace = host.option("delete_retry_seconds");
    if pending(row, "duplicate_marker", host.clock(), pace) {
        return Ok(());
    }
    let repeated = uncertain_for(row, "duplicate_marker");
    uncertain(host, row, "duplicate_marker", pace)?;
    if checked_empty {
        return Ok(());
    }
    drop(held);
    let thread = thread_of(row);
    let proof = host.proof(row);
    let queued = host.watch_source().queued_rows(&thread, &proof)?;
    if queued.is_empty() || host.watch_source().marker_rows(&thread, &proof)?.len() < 2 {
        return Ok(());
    }
    let key = key_of(row);
    let submitted = columns(row).timestamp(Timestamp::Submitted);
    let same_claim = |host: &H, current: &Row| {
        uncertain_for(current, "duplicate_marker")
            && columns(current)
                .timestamp(Timestamp::Submitted)
                .unchanged(submitted)
            && host.proof(current) == proof
            && thread_of(current) == thread
    };
    let mut results = Vec::new();
    let targets = ownership::targets(host, row, queued.iter().map(columns));
    for (index, target) in targets.iter().enumerate() {
        let Some(current) = host
            .watch_store()
            .get(&key)?
            .filter(|r| same_claim(host, r))
        else {
            return Ok(());
        };
        if index == 0 {
            if repeated && pending(&current, "duplicate_marker", host.clock(), pace) {
                return Ok(());
            }
            stops::remember(host, &current, &queued)?;
        }
        results.push(delete(host, &current, &thread, *target, false));
    }
    let (theirs, failed) = (stops::theirs(&results), results.contains(&Deleted::No));
    // Dispatch was released for deletion. Never push back a different claim.
    if (theirs || failed)
        && let Some(current) = host
            .watch_store()
            .get(&key)?
            .filter(|r| same_claim(host, r))
    {
        if theirs {
            return ownership::hand_over(host, &current);
        }
        let now = host.clock();
        let deadline = Field::Present(NumberRef::Float(now + pace));
        if columns(&current).timestamp(Timestamp::NextRetry) != deadline {
            let wait = row_of(vec![("next_retry_at", Value::Float(now + pace))]);
            host.watch_store().update(&key, &wait, Some(now), None, 0)?;
        }
    }
    Ok(())
}

/// An uncertain receipt still needs watching, but only an existing queue row
/// can keep the conversation occupied after the reconciliation window.
fn uncertain<H: Host>(host: &mut H, row: &Row, reason: &str, delay: f64) -> Py<()> {
    let mut extra = Row::new();
    // During reconciliation keep watching on every pass: neither a delayed
    // receipt nor a second copy may let a new send overtake this one.
    let now = host.clock();
    if let Some(id) = columns(row).queue_id().as_str()
        && now - submitted_or(row, now).ok_or(WRONG_KIND)?
            > host.option("unknown_reconcile_window_seconds")
    {
        let proof = host.proof(row);
        let item = host.watch_source().queue_row(&thread_of(row), id, &proof)?;
        if columns(&item).exists() == Field::Present(false) {
            extra.insert("queue_id".into(), Value::Null);
        }
    }
    if extra.is_empty()
        && uncertain_for(row, reason)
        && (reason == "duplicate_marker" || pending(row, reason, now, delay))
    {
        return Ok(());
    }
    host.transition(
        row,
        "submission_unknown",
        Some(reason),
        Some(delay),
        None,
        extra,
    )
}

/// `correlate(row, found)`: our marker is in history; record the exact turn it started.
///
/// That turn is the turn of the row holding the marker - never the thread's latest turn, which may already be
/// somebody else's.
pub fn correlate<H: Host>(host: &mut H, row: &Row, found: &Map) -> Py<()> {
    let now = host.clock();
    let thread = thread_of(row);
    let key = key_of(row);
    let ambiguous = |host: &mut H| uncertain(host, row, "ambiguous_receipt", 900.0);
    let found = columns(found);
    let (own, theirs) = (columns(row).recovery_client_id(), found.client_id());
    if own.is_set() && theirs.is_set() && !own.same(theirs) {
        return ambiguous(host);
    }
    if found.first_unset().coerced() || found.turn_id().absent() {
        // Codex has not yet recorded who started that turn. Wait - bounded.
        let submitted = submitted_or(row, now).ok_or(WRONG_KIND)?;
        if now - submitted > host.option("unknown_reconcile_window_seconds") {
            ambiguous(host)?;
        }
        return Ok(());
    }
    let client = if theirs.is_set() { theirs } else { own }.to_cell();
    let turn_id = found.turn_id().as_str().ok_or(WRONG_KIND)?;
    // A split file's slot identifies it for life. Only later_turns is in time order.
    let proof = host.proof(row);
    let turns = turns_after(host, row, &thread, &proof)?;
    let Some(at) = turns.iter().map(columns).position(|turn| {
        turn.turn_id().as_str() == Some(turn_id) && turn.ordinal().same(found.ordinal())
    }) else {
        return ambiguous(host);
    };
    let status = found.turn_status().to_cell();
    if !found.starts_turn().coerced() {
        // Our text landed inside a turn somebody else started. That turn is theirs.
        let options = Correlate {
            client_id: client,
            status,
            state: RecordState::HandedOver.as_str().into(),
            reason: Value::from("marker_not_turn_initiator"),
            user_joined: true,
            ..Correlate::default()
        };
        if host.watch_store().correlate(&key, turn_id, now, &options)? {
            host.moved(row, RecordState::HandedOver.as_str());
            host.log(
                Some(&thread),
                "handed_over",
                Value::from("marker_not_turn_initiator"),
            );
            return Ok(());
        }
        return ambiguous(host);
    }
    let before_ours = turns[..at].iter().any(|turn| host.foreign(row, turn));
    let withdrawn = state_of(row) == Some(RecordState::WithdrawnUnconfirmed);
    let after_user = before_ours || withdrawn_for(row, SUPERSEDE_WITHDRAWALS);
    // v0.6.27 beta: a channel's continuation taken back (P23) that ran all the same ran despite our delete, as one taken
    // back for any other reason of core's - not while paused or observing, which its stored word would otherwise say.
    let extra = if withdrawn
        && withdrawn_for(row, RELEASABLE_WITHDRAWALS)
        && !host.to_session(row)
        && !channel_taken_back(row)
    {
        Some(
            if columns(row).withdraw_reason().as_str() == Some("paused") {
                "dispatched_while_paused"
            } else {
                "dispatched_while_observing"
            },
        )
    } else if withdrawn && columns(row).withdraw_deleted().coerced() {
        Some("dispatched_despite_delete")
    } else if before_ours {
        Some("continuation_after_user_turn")
    } else {
        None
    };
    let options = Correlate {
        client_id: client,
        status,
        after_user_work: after_user,
        extra_event: extra.map(str::to_owned),
        ..Correlate::default()
    };
    if !host.watch_store().correlate(&key, turn_id, now, &options)? {
        return ambiguous(host);
    }
    host.moved(row, RecordState::TurnStarted.as_str());
    host.log(
        Some(&thread),
        "turn_started",
        extra.map_or(Value::Null, Value::from),
    );
    let detail = row_of(vec![
        ("state", Value::from("turn_started")),
        ("reason", Value::Null),
    ]);
    host.announce("result", row, detail);
    Ok(())
}

/// Private evidence attached to the gate vector of an Agents submission.
pub fn session_owner(gates: &Value) -> Option<(String, i64)> {
    let Value::Object(map) = &car_machine::json::from_str(text(gates)?).ok()? else {
        return None;
    };
    let Value::Array(pair) = map.get("session_owner")? else {
        return None;
    };
    let [Value::Str(identity), Value::Int(version)] = pair.as_slice() else {
        return None;
    };
    Some((identity.as_str()?.to_owned(), version.as_i64()?))
}
