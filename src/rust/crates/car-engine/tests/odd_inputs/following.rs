//! What became of a turn that was sent, and what is said of every move.
use crate::records::{changed, whole};
use crate::world::{NOW, Script, object};
use crate::{Table, classed, told};
use car_engine::py::row;
use car_machine::json::Value::{self, Null};
use std::collections::BTreeMap;

#[test]
fn an_outcome_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let seen = [
        "seen",
        "seen.found",
        "seen.status",
        "seen.progress",
        "seen.completed_at",
        "seen.foreign_user_messages",
        "seen.progress_before_foreign",
        "seen.later_started",
        "seen.later_terminal",
        "row.state",
        "row.thread_id",
        "row.interruption_id",
        "row.recovery_turn_id",
        "row.recovery_turn_status",
        "row.turn_started_at",
        "booted",
        "booted.booted_at",
    ];
    for (title, state, status, foreign) in [
        ("a turn that completed", "turn_completed", "completed", 0),
        ("a turn that failed", "turn_completed", "failed", 0),
        ("a turn just started", "turn_started", "completed", 0),
        ("a turn that runs", "turn_started", "inProgress", 0),
        ("a turn a person joined", "turn_completed", "inProgress", 1),
    ] {
        table.case(title, &seen, |odd| {
            let script = Script::default();
            let followed = changed(
                whole(state, "server_5xx"),
                vec![
                    ("recovery_turn_id", "recovery".into()),
                    ("turn_started_at", Value::Float(NOW - 600.0)),
                ],
            );
            let answer = row(vec![
                ("found", true.into()),
                ("status", status.into()),
                ("progress", true.into()),
                ("completed_at", Value::Float(NOW - 500.0)),
                ("foreign_user_messages", foreign.into()),
                ("later_terminal", false.into()),
            ]);
            script.set("turn_observation", odd.answer("seen", answer));
            let booted = row(vec![("booted_at", Value::Float(NOW - 9000.0))]);
            script.set("watcher_status", odd.answer("booted", booted));
            let followed = Value::Object(odd.put("row", followed));
            script.set("records", Ok(Value::Array(vec![followed])));
            let answer = script.engine().observe_all();
            (script, told(answer))
        });
    }
    table.holds("outcomes.txt", include_str!("outcomes.txt"));
}

#[test]
fn a_move_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let columns = [
        "row.interruption_id",
        "row.thread_id",
        "row.category",
        "row.reset_at",
        "row.state",
        "row.last_error",
        "row.attempt_count",
        "row.budget_resets",
        "row.home_key",
        "row.cancel_requested",
        "row.hold",
    ];
    for (title, plugged) in [("told to a person", false), ("told to the plug", true)] {
        table.case(title, &columns, |odd| {
            let script = Script::default();
            script.set("settings", Ok(object(vec![("enabled", true.into())])));
            script.set("notify", Err("OSError"));
            if plugged {
                *script.plug.lock().unwrap() = Some(BTreeMap::new());
            }
            let before = odd.put("row", whole("turn_completed", "server_5xx"));
            let mut engine = script.engine();
            let mut answers = Vec::new();
            for (state, reason) in [
                ("recovered", Some("progress_observed")),
                ("terminal_failure", None),
                ("submission_unknown", Some("odd")),
                ("submission_unknown", Some("odd")),
                ("turn_completed", None),
            ] {
                let extra = car_engine::Row::new();
                answers.push(classed(engine.transition(
                    &before,
                    state,
                    reason,
                    Some(5.0),
                    None,
                    extra,
                )));
            }
            let detail = |state: Value| row(vec![("state", state)]);
            engine.announce("interruption", &before, detail(Null));
            engine.announce("interruption", &before, detail(Null));
            engine.announce("result", &before, detail("recovered".into()));
            (script, Ok(format!("{answers:?}")))
        });
    }
    table.holds("moves.txt", include_str!("moves.txt"));
}
