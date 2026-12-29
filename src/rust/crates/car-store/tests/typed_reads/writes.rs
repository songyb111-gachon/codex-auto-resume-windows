use super::{NOW, NoLinks, Scratch, THREAD, detection};
use car_machine::domain::states::RecordState;
use car_machine::domain::{
    newtypes::InterruptionId,
    record::{Field, Record},
};
use car_machine::json::{self, Map, Options, Value};
use car_machine::lax::Number;
use car_store::Store;
use car_store::records::{RecordChanges, RecordEdit, Register, Update};
use std::sync::Arc;

fn history(store: &Store) -> String {
    let mut rows = store.all_records().unwrap();
    rows.extend(store.events(None, None, 10).unwrap());
    json::to_string(
        &Value::Array(rows.into_iter().map(Value::Object).collect()),
        &Options::wire(),
    )
    .unwrap()
}

fn changes(cells: &[(&'static str, Value)]) -> Map {
    cells
        .iter()
        .map(|(k, v)| ((*k).into(), v.clone()))
        .collect()
}

#[test]
fn ordinary_registration_and_update_keep_the_complete_history() {
    let home = Scratch::new("writes");
    let store = Store::open(&home.0, Arc::new(NoLinks)).unwrap();
    let id = "a".repeat(64);
    let input = detection(&id, THREAD, 1);
    for expected in [true, false] {
        assert_eq!(
            store.register(&input, NOW, &Register::default()).unwrap(),
            expected
        );
    }
    let edit = changes(&[
        ("state", "waiting_retry".into()),
        ("last_error", "paused".into()),
        ("next_retry_at", (NOW + 8.5).into()),
    ]);
    let options = Update {
        at: Some(NOW + 1.0),
        flags: 7,
        ..Update::default()
    };
    store.update(&id, &edit, &options).unwrap();
    let expected = r#"[{"interruption_id": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
"thread_id": "0a1b2c3d-0001-7000-8000-000000000001", "turn_id": "0a1b2c3d-0002-7000-8000-000000000001",
"completed_at": 110.0, "started_at": 105.0, "ordinal": 1, "detected_at": 1700000100.0, "reset_at": null,
"limit_type": "x", "uncertain": false, "state": "waiting_retry", "retry_count": 0,
"next_retry_at": 1700000108.5, "resumed_at": null, "last_error": "paused",
"marker": "[codex-auto-resume:aaaaaaaaaaaaaaaa]", "queue_id": null, "submitted_at": null, "attempt_count": 0,
"cancel_requested": false, "category": "server_5xx", "recovery_attempts": 0, "no_progress_count": 0,
"recovery_turn_id": null, "recovery_client_id": null, "recovery_turn_status": null, "user_joined": false,
"after_user_work": false, "legacy": false, "withdraw_reason": null, "withdrawn_at": null,
"withdraw_deleted": false, "withdraw_failures": 0, "turn_started_at": null, "outcome_at": null,
"first_queued_at": null, "last_claim_at": null, "parent_interruption_id": null,
"chain_origin_id": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
"chain_first_detected_at": 1700000100.0, "chain_continuations": 0, "budget_resets": 0, "retry_now_count": 0,
"usage_unavailable_seconds": 0.0, "usage_probe_at": null, "gate_eval": null, "gate_eval_at": null,
"history_hidden_at": null, "not_before": null, "hold": null, "task_print": null, "context_tokens": null,
"objection_at": null, "objection_until": null, "home_key": ""}, {"event_id": 1, "at": 1700000100.0,
"interruption_id": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "code": "detected",
"from_state": null, "to_state": "waiting_reset", "reason": null, "actor": "engine", "turn_ref": "failed",
"flags": 0, "value": null}, {"event_id": 2, "at": 1700000101.0,
"interruption_id": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "code": "state",
"from_state": "waiting_reset", "to_state": "waiting_retry", "reason": "paused", "actor": "engine",
"turn_ref": null, "flags": 7, "value": null}]"#.replace('\n', " ");
    assert_eq!(history(&store), expected);

    let other = Scratch::new("typed-writes");
    let store = Store::open(&other.0, Arc::new(NoLinks)).unwrap();
    let detection = Record::from_row(input);
    for expected in [true, false] {
        assert_eq!(
            store
                .register_record(
                    detection.as_ref(),
                    NOW,
                    &Register::typed(RecordState::WaitingReset)
                )
                .unwrap(),
            expected
        );
    }
    let mut updates = RecordChanges::new();
    updates.push(RecordEdit::State(RecordState::WaitingRetry));
    updates.push(RecordEdit::LastError(None));
    updates.push(RecordEdit::NextRetryAt(Some(Number::Float(NOW + 8.5))));
    updates.push(RecordEdit::LastError(Some("paused".into())));
    assert_eq!(updates.as_columns(), &edit);
    let key = InterruptionId::new(id.into());
    store.update_record(&key, &updates, &options).unwrap();
    assert_eq!(history(&store), expected);
    let selected = store
        .select_records(&[RecordState::WaitingRetry], None, &mut |row| {
            row.state() == Field::Present(RecordState::WaitingRetry)
        })
        .unwrap();
    assert_eq!(selected, store.all_record_rows().unwrap());
}

#[test]
fn the_first_refusal_leaves_the_row_and_journal_alone() {
    let home = Scratch::new("write-order");
    let store = Store::open(&home.0, Arc::new(NoLinks)).unwrap();
    let id = "b".repeat(64);
    let input = detection(&id, THREAD, 1);
    let invalid = Register::new(RecordState::Failed);
    let mut bad = input.clone();
    bad.insert("thread_id".into(), Value::Null);
    bad.insert("ordinal".into(), (-1).into());
    for (record, now, options, message) in [
        (&Map::new(), f64::NAN, &invalid, "Invalid now"),
        (&Map::new(), NOW, &invalid, "Invalid detection record"),
        (
            &bad,
            NOW,
            &invalid,
            "A new interruption must start in a waiting state",
        ),
        (&bad, NOW, &Register::default(), "Invalid thread_id"),
    ] {
        assert_eq!(
            store
                .register(record, now, options)
                .unwrap_err()
                .to_string(),
            format!("StoreError: {message}")
        );
        assert_eq!(history(&store), "[]");
    }
    assert!(store.register(&input, NOW, &Register::default()).unwrap());
    let before = history(&store);
    for (key, edit, message) in [
        ("absent", Map::new(), "Invalid record update"),
        (
            "absent",
            changes(&[("thread_id", Value::Null)]),
            "Invalid record update",
        ),
        (
            "absent",
            changes(&[("state", "unknown".into())]),
            "Unknown interruption",
        ),
        (
            &id,
            changes(&[("state", "unknown".into()), ("last_error", 42.into())]),
            "Invalid last_error",
        ),
        (
            &id,
            changes(&[("state", "unknown".into()), ("queue_id", 3.into())]),
            "Unknown record state",
        ),
        (
            &id,
            changes(&[("state", "submitting".into())]),
            "Missing submission timestamp",
        ),
        (
            &id,
            changes(&[("state", "submitting".into()), ("submitted_at", NOW.into())]),
            "Illegal state transition waiting_reset -> submitting",
        ),
    ] {
        assert_eq!(
            store
                .update(key, &edit, &Update::default())
                .unwrap_err()
                .to_string(),
            format!("StoreError: {message}")
        );
        assert_eq!(history(&store), before);
    }
}

#[test]
fn edits_preserve_column_order_and_do_not_expand_write_permission() {
    use RecordEdit::*;
    let mut edits = RecordChanges::new();
    for edit in [
        State(RecordState::WaitingRetry),
        LastError(Some("paused".into())),
        QueueId(None),
        RecoveryClientId(Some("id".into())),
        NextRetryAt(Some(Number::Int(1.into()))),
        SubmittedAt(Some(Number::Float(2.0))),
        LastClaimAt(None),
        OutcomeAt(None),
        WithdrawnAt(None),
        WithdrawReason(None),
        WithdrawDeleted(false),
        AttemptCount(4),
        GateEval(None),
        GateEvalAt(None),
        LastError(None),
    ] {
        edits.push(edit);
    }
    let encoded = json::to_string(&Value::Object(edits.into_columns()), &Options::wire()).unwrap();
    assert_eq!(
        encoded,
        r#"{"state": "waiting_retry", "last_error": null, "queue_id": null, "recovery_client_id": "id", "next_retry_at": 1, "submitted_at": 2.0, "last_claim_at": null, "outcome_at": null, "withdrawn_at": null, "withdraw_reason": null, "withdraw_deleted": false, "attempt_count": 4, "gate_eval": null, "gate_eval_at": null}"#
    );
    let home = Scratch::new("typed-refusal");
    let store = Store::open(&home.0, Arc::new(NoLinks)).unwrap();
    let id = InterruptionId::lit("absent");
    let mut denied = RecordChanges::new();
    denied.push(LastClaimAt(None));
    let columns = changes(&[("last_claim_at", Value::Null)]);
    assert_eq!(denied, RecordChanges::from_columns(columns));
    assert_eq!(
        store
            .update_record(&id, &denied, &Update::default())
            .unwrap_err()
            .to_string(),
        "StoreError: Invalid record update"
    );
    assert_eq!(history(&store), "[]");
}
