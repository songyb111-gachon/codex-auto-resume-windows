//! The watcher follows an existing submission. No backend process is started.
#[path = "../../car-engine/tests/r6_world/mod.rs"]
mod r6_world;

use car_machine::json::Value;
use car_scheduler::watch;
use r6_world::{NOW, World};

#[test]
fn a_missing_receipt_never_returns_a_message_to_sending() {
    for (state, age, old, expected, reason) in [
        ("queued", 1., None, "queued", "awaiting_delivery_receipt"),
        (
            "queued",
            3600.,
            None,
            "submission_unknown",
            "no_receipt_do_not_resend",
        ),
        (
            "submission_unknown",
            1.,
            None,
            "submission_unknown",
            "no_receipt_do_not_resend",
        ),
        (
            "submission_unknown",
            3600.,
            Some("ambiguous_receipt"),
            "submission_unknown",
            "ambiguous_receipt",
        ),
    ] {
        let world = World::default();
        let mut row = r6_world::record();
        row.insert("state".into(), state.into());
        row.insert("submitted_at".into(), Value::Float(NOW - age));
        row.insert("queue_id".into(), "gone".into());
        row.insert("last_error".into(), old.map_or(Value::Null, Value::from));
        world.current.replace(Some(row.clone()));
        watch::watch_record(&mut world.engine(), &row).unwrap();
        let stored = world.current.borrow();
        let result = stored.as_ref().unwrap();
        assert_eq!(result["state"], expected.into());
        assert_eq!(result["last_error"], reason.into());
        if state == "submission_unknown" {
            assert_eq!(result["queue_id"], Value::Null);
        }
        assert!(world.sent.borrow().is_none());
        assert!(world.calls.borrow().iter().any(|s| s == "queue_row"));
    }
}

#[test]
fn a_withdrawal_needs_a_known_reason_to_settle() {
    for (reason, outcome) in [
        ("cancel", "cancelled"),
        ("thread_disabled", "cancelled"),
        ("superseded_by_user", "superseded_by_user"),
        ("user_queued_input", "superseded_by_user"),
        ("superseded", "superseded"),
        ("duplicate_owner", "superseded"),
        ("not_loaded", "failed"),
        ("expired", "failed"),
        ("paused_unknown", "failed"),
        ("observe_only_unknown", "failed"),
        ("unknown", "submission_unknown"),
    ] {
        assert_eq!(watch::settled(&reason.into()), outcome);
    }
    assert_eq!(watch::settled(&Value::Null), "submission_unknown");
}
