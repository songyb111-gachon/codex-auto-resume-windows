//! The watch, as `engine/reconcile.py` writes it: [`watch`], [`watch_record`], [`guard_queued`], [`withdraw_reason`],
//! [`withdraw`], [`settle`] and [`correlate`], each over the engine's [`Host`].
//!
//! What a record is looked for by is its proof (`Host::proof`): its marker, as it always was - or, for a continuation
//! the edition's plug had sent with no marker (P15), the client id it was queued under. Every look below is made for
//! that one proof, so a marker-free continuation is followed, taken back and settled exactly as one with a marker is,
//! and never sent twice.

use std::time::Instant;

use car_machine::domain::newtypes::InterruptionId;
use car_machine::domain::states::{RecordState, may_be_queued, still_followed};
use car_machine::json::{Map, Str, Value};
use car_machine::lax::{Fault, Lax};
use car_machine::pyval::{self, Py, truthy};
use car_machine::vocab_beta::{stored_withdrawal, undetermined_wait};
use car_machine::vocab_gen::domain_public::{RELEASABLE_WITHDRAWALS, SUPERSEDE_WITHDRAWALS};
use car_policy::classify::gates::was_resent;
use car_policy::classify::value::{get, number, or_zero, text, text_of};
use car_policy::plug::{Alternative, Answer, Guarded};

use crate::{Correlate, Host, Row, Withdrawn};

/// `FLAG_WITHDRAW_DELETED` (domain/public.py).
const FLAG_WITHDRAW_DELETED: i64 = 4;
const WATCHED_STATES: &[RecordState] = &[
    RecordState::Queued,
    RecordState::SubmissionUnknown,
    RecordState::Submitting,
    RecordState::WithdrawnUnconfirmed,
];

/// The shown reason of a continuation an edition's channel queued that Codex did not take in time (v0.6.27 beta, P23).
pub use car_machine::vocab_beta::CHANNEL_NOT_TAKEN;

/// `channel_reason(row, now)` as car-engine answers it (v0.6.27 beta, P23): [`CHANNEL_NOT_TAKEN`] where the plug that
/// wants P23 answers NOT_CONFIRMED for `row` (handed with `now`, core's clock, added), else None. NULL is never asked.
pub fn channel_reason_of(plug: &Guarded, row: &Row, now: f64) -> Option<String> {
    if plug.is_null() {
        return None;
    }
    let mut told = row.clone();
    told.insert(Str::lit("now"), Value::Float(now));
    matches!(
        plug.verify(&Value::Object(told)),
        Answer::Is(Alternative::NotConfirmed)
    )
    .then(|| CHANNEL_NOT_TAKEN.to_owned())
}

/// Whether `row` was taken back because Codex did not take a channel's continuation in time (P23): its stored word is
/// `not_delivered_on_open`, its shown reason [`CHANNEL_NOT_TAKEN`].
fn channel_taken_back(row: &Row) -> bool {
    text_of(row, "last_error") == Some(CHANNEL_NOT_TAKEN)
        && text_of(row, "withdraw_reason") == Some(stored_withdrawal(CHANNEL_NOT_TAKEN))
}

/// What an owned queue item becomes when it was taken back and nothing ran (`SETTLED`).
pub const SETTLED: &[(&str, &str)] = &[
    ("cancel", RecordState::Cancelled.as_str()),
    ("thread_disabled", RecordState::Cancelled.as_str()),
    ("superseded_by_user", RecordState::SupersededByUser.as_str()),
    ("user_queued_input", RecordState::SupersededByUser.as_str()),
    ("superseded", RecordState::Superseded.as_str()),
    ("duplicate_owner", RecordState::Superseded.as_str()),
    ("not_loaded", RecordState::Failed.as_str()),
    ("expired", RecordState::Failed.as_str()),
    // Withdrawn by a Pause, but it was already an uncertain submission: final, never released back to waiting. The
    // same for Observe only (v0.6.11).
    ("paused_unknown", RecordState::Failed.as_str()),
    ("observe_only_unknown", RecordState::Failed.as_str()),
];

/// `SETTLED.get(reason, "submission_unknown")`.
pub fn settled(reason: &Value) -> &'static str {
    settled_state(reason).as_str()
}

fn settled_state(reason: &Value) -> RecordState {
    text(reason)
        .and_then(|reason| SETTLED.iter().find(|(key, _)| *key == reason))
        .and_then(|(_, state)| RecordState::parse(state))
        .unwrap_or(RecordState::SubmissionUnknown)
}

/// `_UNDETERMINED`: a running turn that has not yet recorded who started it holds back the decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Undetermined;

/// What `withdraw_reason` answers: `Ok(None)` leave it queued, `Ok(Some(reason))` take it back, `Err(Undetermined)`.
pub type Reason = Result<Option<String>, Undetermined>;

fn has(group: &[&str], word: &str) -> bool {
    group.contains(&word)
}

fn has_value(group: &[&str], value: &Value) -> bool {
    text(value).is_some_and(|word| has(group, word))
}

fn row_of(pairs: Vec<(&'static str, Value)>) -> Row {
    let mut row = Row::new();
    for (key, value) in pairs {
        row.insert(Str::lit(key), value);
    }
    row
}

fn key_of(row: &Row) -> String {
    text_of(row, "interruption_id")
        .unwrap_or_default()
        .to_owned()
}

fn thread_of(row: &Row) -> String {
    text_of(row, "thread_id").unwrap_or_default().to_owned()
}

fn state_of(row: &Row) -> Option<RecordState> {
    text_of(row, "state").and_then(RecordState::parse)
}

fn wrong_kind(_: &Value) -> Fault {
    Fault::from_class("TypeError")
}

/// The old watch seams keep the class-only answer. The typed fault is made at the original failure point.
fn required<T: Copy>(value: &Value, parsed: Option<T>) -> Result<T, Fault> {
    let view = match parsed {
        Some(parsed) => Lax::Typed(parsed),
        None => Lax::Odd(value.clone()),
    };
    view.require(wrong_kind).copied()
}

/// `int + 1` of a stored count.
fn plus_one(value: &Value) -> Result<Value, Fault> {
    match value {
        Value::Int(number) => number
            .as_i64()
            .and_then(|n| n.checked_add(1))
            .map(Value::from)
            .ok_or_else(|| Fault::from_class("OverflowError")),
        Value::Bool(on) => Ok(Value::from(i64::from(*on) + 1)),
        Value::Float(number) => Ok(Value::Float(number + 1.0)),
        _ => Err(wrong_kind(value)),
    }
}

/// `watch_needed()`: whether anything may be sitting in Codex's queue right now.
///
/// While that is true the watcher looks every second instead of every poll: the window in which a person can start
/// work ahead of our queued item is seconds long.
pub fn watch_needed<H: Host>(host: &H) -> Py<bool> {
    for record in host
        .records_with(WATCHED_STATES)
        .map_err(|fault| fault.class())?
    {
        let owns_queue_row = !matches!(record.field("queue_id"), Value::Null);
        let queued = match record.state() {
            Lax::Typed(state) => state.may_be_queued(owns_queue_row),
            // Hashability and an unknown state must keep the value seam's existing answer.
            Lax::Odd(state) => may_be_queued(&state, record.field("queue_id"))?,
        };
        if queued {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `watch()`: one pass over everything that may be in Codex's queue. Runs paused or not.
///
/// A record that owns a row in Codex's queue is looked at on every pass, whatever its schedule says. Everything else
/// that is unresolved is looked at when due. The pass has a time budget, and starts one record further on each time, so
/// one slow delete cannot keep the others waiting pass after pass.
pub fn watch<H: Host>(host: &mut H) -> Py<()> {
    let now = host.clock();
    let mut rows = host
        .records_with(WATCHED_STATES)
        .map_err(|fault| fault.class())?;
    if !rows.is_empty() {
        let offset = host.watch_offset();
        let start = (*offset % rows.len() as u64) as usize;
        rows.rotate_left(start);
        *offset += 1;
    }
    // `deadline = time.monotonic() + budget; ... if time.monotonic() > deadline: break`, as elapsed seconds: a budget
    // past what a Duration holds (1e300, inf) or NaN is never reached, a negative one at once, as in the reference.
    let budget = host.option("watch_budget_seconds");
    let started = Instant::now();
    for record in rows {
        if started.elapsed().as_secs_f64() > budget {
            break;
        }
        let row = record.to_row();
        if record.state().typed() == Some(&RecordState::SubmissionUnknown)
            && matches!(get(row, "queue_id"), Value::Null)
        {
            if or_zero(get(row, "next_retry_at")) > now {
                continue;
            }
            let window = Value::Float(host.option("unknown_reconcile_window_seconds"));
            if !still_followed(&Value::Object(row.clone()), &Value::Float(now), &window)? {
                continue;
            }
        }
        if host.for_open_rests(row)? {
            continue;
        }
        let looked = crate::caught(|| -> Py<()> {
            let lock = host.dispatch_lock();
            let _held = lock.as_ref().map(|lock| lock.lock());
            let key = InterruptionId::new(Str::from(key_of(row)));
            let current = host
                .watch_store()
                .record(&key)
                .map_err(|fault| fault.class())?;
            if let Some(current) = current
                && current
                    .state()
                    .typed()
                    .is_some_and(|state| state.is_watched())
            {
                watch_record(host, current.to_row())?;
            }
            Ok(())
        });
        if looked.is_err() {
            host.log(
                Some(&thread_of(row)),
                "reconciliation_unavailable",
                Value::Null,
            );
        }
    }
    Ok(())
}

/// `watch_record(row)`: follow one continuation that may be in Codex. Never sends anything. Where a plug may ask for a
/// resend, what each look finds is remembered for it (engine/resend.py).
pub fn watch_record<H: Host>(host: &mut H, row: &Row) -> Py<()> {
    let now = host.clock();
    let (thread, marker) = (thread_of(row), host.proof(row));
    let key = key_of(row);
    host.untraced(&key);
    let found = host.watch_source().marker_rows(&thread, &marker)?;
    if found.len() > 1 {
        // Our unique marker in two places cannot be explained by one send, so no turn is picked. Anything still queued
        // is still taken back.
        if state_of(row) != Some(RecordState::SubmissionUnknown)
            || text_of(row, "last_error") != Some("duplicate_marker")
        {
            host.transition(
                row,
                RecordState::SubmissionUnknown.as_str(),
                Some("duplicate_marker"),
                Some(60.0),
                None,
                Row::new(),
            )?;
        }
        for item in host.watch_source().queued_rows(&thread, &marker)? {
            delete(host, &thread, get(&item, "id"));
        }
        return Ok(());
    }
    if let Some(first) = found.first() {
        return correlate(host, row, first);
    }
    if state_of(row) == Some(RecordState::WithdrawnUnconfirmed) {
        // A crash may separate the durable delete receipt from P14. Replay
        // only the private session receipt, never the other move handlers.
        if text_of(row, "last_error") == Some("session_expired")
            && truthy(get(row, "withdraw_deleted"))
            && session_owner(get(row, "gate_eval")).is_some()
            && host.to_session(row)
        {
            host.moved(row, "session_withdrawn");
        }
        return settle(host, row);
    }
    if truthy(get(row, "queue_id")) {
        let queue_id = required(get(row, "queue_id"), text_of(row, "queue_id"))
            .map_err(|fault| fault.class())?
            .to_owned();
        let known = host.watch_source().queue_row(&thread, &queue_id, &marker)?;
        if truthy(get(&known, "exists")) {
            host.sighted(&key);
        }
        if truthy(get(&known, "exists")) && !truthy(get(&known, "has_marker")) {
            // Somebody edited our queued message in Codex. It is theirs now: nothing is deleted and nothing more is
            // sent.
            return host.transition(
                row,
                RecordState::HandedOver.as_str(),
                Some("queued_item_edited"),
                None,
                None,
                Row::new(),
            );
        }
    }
    let queued = host.watch_source().queued_rows(&thread, &marker)?;
    if !queued.is_empty() {
        host.sighted(&key);
        return guard_queued(host, row, &queued);
    }
    if state_of(row) == Some(RecordState::SubmissionUnknown) {
        let extra = if truthy(get(row, "queue_id")) {
            row_of(vec![("queue_id", Value::Null)])
        } else {
            Row::new()
        };
        let last = get(row, "last_error");
        let reason = if truthy(last) {
            required(last, text(last))
                .map_err(|fault| fault.class())?
                .to_owned()
        } else {
            "no_receipt_do_not_resend".to_owned()
        };
        let poll = host.option("conservative_poll_seconds");
        host.transition(
            row,
            RecordState::SubmissionUnknown.as_str(),
            Some(&reason),
            Some(poll),
            None,
            extra,
        )?;
        host.traceless(row, now);
        return Ok(());
    }
    let age = now - submitted_or(row, now)?;
    let state = text_of(row, "state").unwrap_or_default().to_owned();
    if age < host.option("delivery_timeout_seconds") {
        // Between leaving the queue and appearing in history. Waiting is safe.
        host.transition(
            row,
            &state,
            Some("awaiting_delivery_receipt"),
            Some(1.0),
            None,
            Row::new(),
        )
    } else {
        let poll = host.option("conservative_poll_seconds");
        host.transition(
            row,
            RecordState::SubmissionUnknown.as_str(),
            Some("no_receipt_do_not_resend"),
            Some(poll),
            None,
            Row::new(),
        )
    }
}

/// `row.get("submitted_at") or now`.
fn submitted_or(row: &Row, now: f64) -> Py<f64> {
    let submitted = get(row, "submitted_at");
    if truthy(submitted) {
        required(
            submitted,
            car_policy::classify::value::arithmetic(submitted),
        )
        .map_err(|fault| fault.class())
    } else {
        Ok(now)
    }
}

/// `guard_queued(row, queued)`: our item is in Codex's queue. Leave it there only while it is still right.
pub fn guard_queued<H: Host>(host: &mut H, row: &Row, queued: &[Map]) -> Py<()> {
    let reason = if queued.len() > 1 {
        Ok(Some("duplicate_owner".to_owned()))
    } else {
        withdraw_reason(host, row)?
    };
    let reason = match reason {
        Err(Undetermined) => return Ok(()),
        Ok(reason) => reason,
    };
    let Some(reason) = reason else {
        let item = &queued[0];
        let mut changes = Row::new();
        if !pyval::eq(get(row, "queue_id"), get(item, "id")) {
            changes.insert(Str::lit("queue_id"), get(item, "id").clone());
        }
        if matches!(get(row, "recovery_client_id"), Value::Null) && truthy(get(item, "client_id")) {
            changes.insert(
                Str::lit("recovery_client_id"),
                get(item, "client_id").clone(),
            );
        }
        if state_of(row) == Some(RecordState::Submitting) {
            let first = get(row, "first_queued_at");
            let first = if truthy(first) {
                first.clone()
            } else {
                Value::Float(host.clock())
            };
            changes.insert(Str::lit("first_queued_at"), first);
            return host.transition(
                row,
                RecordState::Queued.as_str(),
                None,
                Some(1.0),
                Some("submitted"),
                changes,
            );
        }
        if !changes.is_empty() {
            let at = host.clock();
            host.watch_store()
                .update(&key_of(row), &changes, Some(at), None, 0)?;
        }
        return Ok(());
    };
    if truthy(get(row, "withdraw_failures")) && or_zero(get(row, "next_retry_at")) > host.clock() {
        return Ok(()); // the last delete failed; the next one is paced
    }
    let ids: Vec<Value> = queued.iter().map(|item| get(item, "id").clone()).collect();
    withdraw(host, row, &ids, &reason)
}

/// `withdraw_reason(row)`: why our queued item must be taken back now, or None to leave it queued.
///
/// Cancel and a disabled thread withdraw it at once; so does any sign that the failure it answers is no longer the
/// thread's latest state, and then Pause. A turn that is running but has not yet recorded who started it holds back
/// only the decisions that depend on that - the supersede and expiry withdrawals - never a cancel or a Pause. A
/// submission already known to be uncertain is still withdrawn by a Pause, under its own reason; Observe only takes it
/// back as a Pause does, under reasons of its own.
pub fn withdraw_reason<H: Host>(host: &mut H, row: &Row) -> Py<Reason> {
    let now = host.clock();
    let (thread, marker) = (thread_of(row), host.proof(row));
    let take = |reason: &str| Ok(Ok(Some(reason.to_owned())));
    if truthy(get(row, "cancel_requested")) {
        return take("cancel");
    }
    if !host.watch_store().thread_enabled(&thread)? {
        return take("thread_disabled");
    }
    // v0.6.16-beta.3: a turn a wrap-up of this product's started is not someone else's (persons_turns).
    let later = host
        .watch_source()
        .later_turns(&thread, get(row, "ordinal"), &marker)?;
    let turns = host.persons_turns(&thread, later);
    let undetermined = turns
        .iter()
        .any(|turn| text_of(turn, "kind") == Some("undetermined"));
    if turns.iter().any(|turn| host.foreign(row, turn)) {
        return take("superseded_by_user");
    }
    if host.watch_source().foreign_queued(&thread, &marker)? != 0 {
        return take("user_queued_input");
    }
    if turns.is_empty() && !host.valid_interruption(row)? {
        return take("superseded");
    }
    let settings = host.watch_store().settings()?;
    let enabled = truthy(get(&settings, "enabled"));
    if !enabled || host.observing(&settings) {
        let reason = if !enabled { "paused" } else { "observe_only" };
        // v0.6.14: or one resent.
        let uncertain = state_of(row) == Some(RecordState::SubmissionUnknown) || was_resent(row);
        return if uncertain {
            take(&format!("{reason}_unknown"))
        } else {
            take(reason)
        };
    }
    let loaded = host.loaded(&thread)?;
    // v0.6.16-beta.4: or sent to another session.
    if host.for_open(row)? || host.to_session(row) {
        let reason = if host.for_open(row)? {
            host.open_reason(row, &loaded, now)?
        } else {
            host.session_reason(row, &loaded, now)
        };
        if let Some(reason) = reason {
            return Ok(if undetermined && undetermined_wait(&reason) {
                Err(Undetermined)
            } else {
                Ok(Some(reason))
            });
        }
    } else {
        // v0.6.27 beta (P23): an edition's channel's continuation Codex did not take in time, before core's own.
        if let Some(reason) = host.channel_reason(row, now)? {
            return Ok(if undetermined && undetermined_wait(&reason) {
                Err(Undetermined)
            } else {
                Ok(Some(reason))
            });
        }
        if pyval::is(&loaded, "notLoaded") {
            return take("not_loaded");
        } else if now - submitted_or(row, now)? >= host.option("delivery_timeout_seconds") {
            return Ok(if undetermined {
                Err(Undetermined)
            } else {
                Ok(Some("expired".to_owned()))
            });
        }
    }
    if host.projection_fresh(&thread) == Some(false) {
        return take("projection_stale");
    }
    Ok(if undetermined {
        Err(Undetermined)
    } else {
        Ok(None)
    })
}

/// `_delete(thread, queue_id)`: whether the backend said the delete happened (`is True`); a failure is no.
fn delete<H: Host>(host: &mut H, thread: &str, queue_id: &Value) -> bool {
    let Some(queue_id) = text(queue_id) else {
        // Codex's queue ids are text; any other value could not name a row to delete.
        return false;
    };
    matches!(host.delete_queue(thread, queue_id), Ok(Value::Bool(true)))
}

/// `SESSION_WITHDRAWALS.get(reason, reason)`, and a beta's `CHANNEL_WITHDRAWALS` (P23's `channel_not_taken` is stored
/// as `not_delivered_on_open`).
fn stored_reason(reason: &str) -> String {
    stored_withdrawal(reason).to_owned()
}

/// `withdraw(row, queue_ids, reason)`: delete our queued item. A successful delete is not proof that it never ran:
/// Codex can report the delete after the turn has already started. The settle that follows decides.
pub fn withdraw<H: Host>(host: &mut H, row: &Row, queue_ids: &[Value], reason: &str) -> Py<()> {
    let (shown, reason) = (reason.to_owned(), stored_reason(reason)); // v0.6.16-beta.4 (tosession.py)
    let now = host.clock();
    let (thread, marker) = (thread_of(row), host.proof(row));
    let key = key_of(row);
    let results: Vec<bool> = queue_ids
        .iter()
        .map(|queue_id| delete(host, &thread, queue_id))
        .collect();
    let told = |reason: &str| {
        let mut told = row.clone();
        told.insert(Str::lit("withdraw_reason"), Value::from(reason));
        told
    };
    if !results.is_empty() && results.iter().all(|done| *done) {
        let changes = row_of(vec![
            ("state", Value::from("withdrawn_unconfirmed")),
            ("withdraw_reason", Value::from(reason.as_str())),
            ("withdrawn_at", Value::Float(now)),
            ("withdraw_deleted", Value::Bool(true)),
            ("queue_id", queue_ids[0].clone()),
            ("last_error", Value::from(shown.as_str())),
            ("next_retry_at", Value::Float(now + 1.0)),
        ]);
        host.watch_store().update(
            &key,
            &changes,
            Some(now),
            Some("withdraw"),
            FLAG_WITHDRAW_DELETED,
        )?;
        // P14 is told why (v0.6.15-beta): a tripwire reads not_delivered_on_open there.
        let mut receipt = told(&reason);
        if shown == "session_expired" && session_owner(get(row, "gate_eval")).is_some() {
            receipt.insert("withdraw_deleted".into(), Value::Bool(true));
        }
        host.moved(&receipt, RecordState::WithdrawnUnconfirmed.as_str());
        host.log(
            Some(&thread),
            "withdrawn_unconfirmed",
            Value::from(shown.as_str()),
        );
        return Ok(());
    }
    let remaining = host.watch_source().queued_rows(&thread, &marker)?;
    if !remaining.is_empty() {
        host.sighted(&key);
        let attempts = plus_one(get(row, "withdraw_failures")).map_err(|fault| fault.class())?;
        let pace = host.option("delete_retry_seconds");
        let over = number(&attempts).is_some_and(|n| n >= host.option("max_withdraw_attempts"));
        if over && state_of(row) != Some(RecordState::SubmissionUnknown) {
            // Still watched on every pass while the row exists; only the deletes are paced.
            let extra = row_of(vec![
                ("withdraw_failures", attempts),
                ("queue_id", get(&remaining[0], "id").clone()),
            ]);
            host.transition(
                row,
                RecordState::SubmissionUnknown.as_str(),
                Some("queue_cleanup_unconfirmed"),
                Some(pace),
                None,
                extra,
            )?;
        } else {
            let changes = row_of(vec![
                ("withdraw_failures", attempts),
                ("next_retry_at", Value::Float(now + pace)),
            ]);
            host.watch_store()
                .update(&key, &changes, Some(now), None, 0)?;
        }
        return Ok(());
    }
    // Gone, but not by our hand: dispatched, or removed in Codex.
    let changes = row_of(vec![
        ("state", Value::from("withdrawn_unconfirmed")),
        ("withdraw_reason", Value::from(reason.as_str())),
        ("withdrawn_at", Value::Float(now)),
        ("withdraw_deleted", Value::Bool(false)),
        ("last_error", Value::from(shown.as_str())),
        ("next_retry_at", Value::Float(now + 1.0)),
    ]);
    host.watch_store()
        .update(&key, &changes, Some(now), Some("withdraw"), 0)?;
    let mut receipt = told(&reason);
    if shown == "session_expired" {
        receipt.insert("session_delete_unknown".into(), Value::Bool(true));
    }
    host.moved(&receipt, RecordState::WithdrawnUnconfirmed.as_str());
    host.log(
        Some(&thread),
        "withdrawn_unconfirmed",
        Value::from(shown.as_str()),
    );
    Ok(())
}

/// `settle(row)`: decide what a withdrawn item became, once it can be decided.
///
/// For the delivery window after the withdrawal the watch keeps looking for our marker. If it appears, the
/// continuation ran after all and is followed like any other. If it never appears and Codex's history is known to be
/// current, nothing ran. If the history cannot be trusted, the record stays unknown - never resent.
pub fn settle<H: Host>(host: &mut H, row: &Row) -> Py<()> {
    let now = host.clock();
    let (thread, marker) = (thread_of(row), host.proof(row));
    let key = key_of(row);
    let queued = host.watch_source().queued_rows(&thread, &marker)?;
    if !queued.is_empty() {
        host.sighted(&key);
        // Back in the queue, or never really gone: take it back again.
        for item in &queued {
            delete(host, &thread, get(item, "id"));
        }
        // v0.6.27 beta (seat GF2, REVIEW-gf GFR-1; DECISIONS.md "GFR-1's rule goes core-wide (maintainer, 2026-12-02 ~04:10)"):
        // an item that came back after Codex said it was deleted is never released - the window below counts from the
        // FIRST delete, so a release could follow the second by seconds and two continuations run. Every withdrawn row
        // (a Pause, Observe only, a window ended, queue_for_open, other_sessions, the Goal try's take-back) ends unknown,
        // never sent again. v0.6.26 (reconcile.py:262-270) deleted it again and kept the window: the intended difference
        // GFR1-returned-item-unknown.
        host.transition(
            row,
            RecordState::SubmissionUnknown.as_str(),
            Some("withdraw_unconfirmed"),
            Some(host.option("conservative_poll_seconds")),
            None,
            Row::new(),
        )?;
        return Ok(());
    }
    // Looked at on every pass of the window, so a lag anywhere in it is known - to a watcher started after it too: the
    // row keeps that its history was behind, which is never released below.
    if host.projection_now(&thread) == Some(false)
        && truthy(get(row, "withdraw_deleted"))
        && has_value(RELEASABLE_WITHDRAWALS, get(row, "withdraw_reason"))
    {
        let behind = row_of(vec![("withdraw_reason", Value::from("projection_stale"))]);
        host.watch_store()
            .update(&key, &behind, Some(now), None, 0)?;
    }
    let withdrawn = get(row, "withdrawn_at");
    let withdrawn_at = required(withdrawn, number(withdrawn)).map_err(|fault| fault.class())?;
    if now - withdrawn_at < host.option("delivery_timeout_seconds") {
        return Ok(());
    }
    let fresh = host.fresh_throughout(&thread, withdrawn_at);
    let reason = get(row, "withdraw_reason").clone();
    let poll = host.option("conservative_poll_seconds");
    if !fresh || pyval::is(&reason, "projection_stale") {
        return host.transition(
            row,
            RecordState::SubmissionUnknown.as_str(),
            Some("withdraw_unconfirmed"),
            Some(poll),
            None,
            Row::new(),
        );
    }
    if has_value(RELEASABLE_WITHDRAWALS, &reason) {
        let later = !host
            .watch_source()
            .later_turns(&thread, get(row, "ordinal"), &marker)?
            .is_empty();
        let target = host.waiting_state(row)?;
        let proofs = Withdrawn {
            window: host.option("delivery_timeout_seconds"),
            later_turn: later,
            marker_rows: 0,
            row_present: false,
            fresh,
            target: target.clone(),
            next_retry_at: Some(now),
        };
        if host.watch_store().release_withdrawn(&key, now, &proofs)? {
            host.moved(row, &target);
            host.log(Some(&thread), "released_after_withdrawal", reason);
            return Ok(());
        }
        return host.transition(
            row,
            RecordState::SubmissionUnknown.as_str(),
            Some("withdraw_unconfirmed"),
            Some(poll),
            None,
            Row::new(),
        );
    }
    let target = settled_state(&reason);
    let why = if pyval::is(&reason, "duplicate_owner") {
        "duplicate_owner"
    } else {
        "owned_queue_removed"
    };
    host.transition(row, target.as_str(), Some(why), None, None, Row::new())
}

mod correlate;
pub use correlate::correlate;

/// Private evidence attached to the gate vector of an Agents submission.
pub fn session_owner(gates: &Value) -> Option<(String, i64)> {
    let Value::Object(map) = car_machine::json::from_str(text(gates)?).ok()? else {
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
