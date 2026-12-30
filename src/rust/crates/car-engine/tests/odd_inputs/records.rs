//! The records, turns and answers every case starts from.
use crate::Odd;
use crate::world::{KEY, NOW, Script, object};
use car_engine::Row;
use car_engine::py::row;
use car_machine::json::Value::{self, Null};

pub fn whole(state: &str, category: &str) -> Row {
    row(vec![
        ("interruption_id", KEY.into()),
        ("thread_id", "thread".into()),
        ("turn_id", "turn".into()),
        ("ordinal", 4.into()),
        ("state", state.into()),
        ("category", category.into()),
        ("marker", "[marker]".into()),
        ("home_key", "".into()),
        ("completed_at", Value::Float(NOW - 40.0)),
        ("detected_at", Value::Float(NOW - 30.0)),
        ("next_retry_at", Value::Float(NOW - 1.0)),
        ("reset_at", Null),
        ("not_before", Null),
        ("objection_at", Null),
        ("objection_until", Null),
        ("usage_probe_at", Null),
        ("usage_unavailable_seconds", Value::Float(0.0)),
        ("submitted_at", Null),
        ("first_queued_at", Null),
        ("turn_started_at", Null),
        ("attempt_count", 0.into()),
        ("recovery_attempts", 0.into()),
        ("chain_continuations", 0.into()),
        ("no_progress_count", 0.into()),
        ("budget_resets", 0.into()),
        ("chain_origin_id", KEY.into()),
        ("parent_interruption_id", Null),
        ("chain_first_detected_at", Value::Float(NOW - 30.0)),
        ("limit_type", Null),
        ("last_error", Null),
        ("gate_eval", Null),
        ("queue_id", Null),
        ("hold", Null),
        ("task_print", Null),
        ("cancel_requested", 0.into()),
        ("user_joined", 0.into()),
        ("withdraw_deleted", 0.into()),
        ("withdraw_reason", Null),
        ("recovery_turn_id", Null),
        ("recovery_turn_status", Null),
        ("recovery_client_id", Null),
    ])
}

pub fn changed(mut row: Row, set: Vec<(&str, Value)>) -> Row {
    for (name, value) in set {
        row.insert(name.into(), value);
    }
    row
}

/// Codex's history and the app as a send needs them.
pub fn ready(odd: &Odd, row: Row) -> Script {
    let script = Script {
        words: true,
        ..Script::default()
    };
    let session = vec![
        ("enabled", true.into()),
        ("observe_only", false.into()),
        ("armed_at", Value::Float(NOW - 60.0)),
    ];
    script.set(
        "settings",
        odd.answer("session", car_engine::py::row(session)),
    );
    script.set("projection", Ok(object(vec![("fresh", true.into())])));
    script.set("latest", Ok(object(vec![("turn_id", "turn".into())])));
    script.set("detect", Ok(Value::Object(row.clone())));
    script.set("admissible", Ok(Value::Object(row.clone())));
    script.set("app_identity", Ok("app".into()));
    script.set("loaded", Ok("loaded".into()));
    script.set("usage", Ok(object(vec![("available", true.into())])));
    script.set("unchanged", Ok(true.into()));
    script.set("RELEASE", Ok(true.into()));
    script.set("REFUND", Ok(true.into()));
    script.set(
        "send",
        Ok(object(vec![
            ("outcome", "accepted".into()),
            ("queue_id", "queue".into()),
        ])),
    );
    *script.current.lock().unwrap() = Some(odd.put("row", row));
    script
}
