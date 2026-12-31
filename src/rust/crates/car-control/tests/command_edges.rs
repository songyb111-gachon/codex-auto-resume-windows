mod answers;
mod twin_common;

use answers::{NOW, key, open, record, thread};
use car_control::error::{ControlError, Failure};
use car_control::host::Raised;
use car_machine::json::Value;
use twin_common::made;

#[test]
fn switching_back_on_dates_one_event_by_the_host() {
    let m = made("switch-clock");
    m.control.set_enabled(true).unwrap();
    let id = Value::from(thread(1));
    for on in [false, true, true] {
        m.control.set_thread_enabled(&id, on, "gui").unwrap();
    }
    let (count, at): (i64, f64) = open(&m)
        .query_row(
            "SELECT count(*), max(at) FROM events WHERE code='thread_enabled'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!((count, at), (1, NOW));
}

#[test]
fn a_reset_reports_an_interruption_lost_after_the_write() {
    let m = made("reset-gone");
    m.control.set_enabled(true).unwrap();
    for n in [1, 2] {
        record(&m, n, &[("state", "'retry_budget_exhausted'")]);
    }
    let reset = |n| m.control.reset_recovery_budget(&Value::from(key(n)), "gui");
    reset(1).unwrap();
    // Install the test trigger after the store has opened and checked its schema.
    let path = answers::state_file(&m);
    *m.host.on_now.lock().unwrap() = Some(Box::new(move || {
        rusqlite::Connection::open(path)
            .unwrap()
            .execute_batch(
                "CREATE TRIGGER gone AFTER UPDATE OF budget_resets ON interruptions BEGIN
         DELETE FROM interruptions WHERE interruption_id = NEW.interruption_id;
         END;",
            )
            .unwrap();
    }));
    let gone = reset(2);
    assert!(
        matches!(gone, Err(Failure::Control(ref e)) if e.code == "no_such_interruption"),
        "{gone:?}"
    );
}

#[test]
fn rescan_preserves_a_control_refusal_before_judging() {
    let m = made("rescan-refusal");
    let refusal = ControlError::new("the state is busy", "state_busy");
    *m.host.judge_error.lock().unwrap() = Some(Raised::control(&refusal));
    assert_eq!(
        m.control.rescan("gui", false),
        Err(Failure::Control(refusal))
    );
}

#[test]
fn only_a_history_read_limit_gets_the_long_conversation_explanation() {
    let m = made("long-history");
    m.control.set_enabled(true).unwrap();
    record(&m, 1, &[]);
    for (error, expected) in [
        ("projection_table_missing", "projection_table_missing"),
        ("queue_page_budget", "projection_table_missing"),
        ("history_page_budget", "history_page_budget"),
    ] {
        let gates = r#"{"engine_compatible":["BLOCK","projection_table_missing"]}"#;
        open(&m)
            .execute(
                "UPDATE interruptions SET gate_eval=?1, last_error=?2",
                [gates, error],
            )
            .unwrap();
        let record = m
            .control
            .list_pending(false, None)
            .unwrap()
            .pop()
            .unwrap()
            .into_object()
            .unwrap();
        let shown = record["gates"].clone().into_object().unwrap();
        assert_eq!(
            shown["engine_compatible"],
            Value::Array(vec![Value::from("BLOCK"), Value::from(expected)])
        );
        let stored: String = open(&m)
            .query_row("SELECT gate_eval FROM interruptions", [], |row| row.get(0))
            .unwrap();
        assert_eq!(stored, gates);
    }
}
