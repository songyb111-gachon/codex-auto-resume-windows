//! What waits when something could not be read or written just then: nothing is lost by it, and nothing goes sooner.
use crate::Odd;
use crate::records::{changed, ready, whole};
use crate::world::{NOW, Script, object};
use car_machine::json::Value::{self, Float, Null};
use car_policy::classify::failures;
use car_policy::plug::Alternative;
use std::sync::{Arc, Mutex};

const SOUND: Odd = Odd {
    column: "",
    value: None,
};

fn log(script: &Script) -> String {
    script.said.lock().unwrap().join("\n")
}

fn count(script: &Script, word: &str) -> usize {
    log(script).matches(word).count()
}

/// Two conversations stopped by a limit whose tag this version does not know, each with a window that was spent.
fn new_tags() -> Script {
    let script = crate::detection::listing(&SOUND, "unknown", vec![]);
    script.set("detect", Ok(Null));
    script.set("corroborates", Ok(true.into()));
    let failure = |thread: &str| {
        Value::Object(changed(
            whole("waiting_retry", "unknown"),
            vec![
                ("thread_id", thread.into()),
                ("turn_id", thread.into()),
                ("interruption_id", thread.into()),
                ("completed_at", Float(NOW - 40.0)),
                (
                    "shape",
                    failures::shape(&"weeklyLimitReached".into(), &Null),
                ),
            ],
        ))
    };
    script.set(
        "latest_failures",
        Ok(Value::Array(vec![failure("first"), failure("second")])),
    );
    script.set(
        "failure_snapshot",
        Ok(object(vec![
            ("limit_type", "codex:primary".into()),
            ("reset_at", Float(NOW + 100.0)),
        ])),
    );
    script
}

#[test]
fn a_usage_stop_that_could_not_be_written_is_tried_again() {
    let script = new_tags();
    script.next("REGISTER", vec![Err("StoreError"), Err("StoreError")]);
    script.set("get other", Ok(Null)); // neither is ever found written, so each is tried at every look
    let mut engine = script.engine();
    engine.collect().unwrap();
    assert_eq!(count(&script, "REGISTER("), 2);
    engine.collect().unwrap();
    engine.collect().unwrap();
    let log = log(&script);
    let written = |thread: &str| {
        log.matches(&format!("REGISTER({{\"thread_id\": \"{thread}\""))
            .count()
    };
    assert!(written("first") >= 2, "{log}");
    assert!(written("second") >= 2, "{log}");
    // Said for each conversation once, however often it is tried.
    let said = log.matches("detection_unavailable_no_submission").count();
    assert_eq!(said, 2, "{log}");
}

/// The clock goes back between the last look and the send.
fn launched(until: Value, back: f64, forced: bool) -> bool {
    let due = changed(
        whole("waiting_retry", "server_5xx"),
        vec![("not_before", until)],
    );
    let mut script = ready(&SOUND, due.clone());
    script.prepares = true;
    if forced {
        *script.plug.lock().unwrap() = Some([("schedule", Alternative::SendNow)].into());
    }
    let mut engine = script.engine();
    let time = Arc::new(Mutex::new(NOW));
    let read = time.clone();
    engine.clock = Box::new(move || *read.lock().unwrap());
    engine.set_usage_cache(Some((NOW - 14.0, object(vec![("available", true.into())]))));
    engine.log_sink = Box::new(move |_, event, _| {
        if event == "queue_submission_started" {
            *time.lock().unwrap() = NOW - back;
        }
    });
    engine.attempt(&due).unwrap();
    assert_eq!(count(&script, "SEND("), 1, "{}", log(&script));
    let gone = count(&script, "LAUNCH") == 1;
    assert_eq!(
        count(&script, "REFUND("),
        usize::from(!gone),
        "{}",
        log(&script)
    );
    gone
}

#[test]
fn a_clock_that_goes_back_does_not_pass_a_postponement() {
    let until = Float(NOW - 5.0);
    assert!(launched(until.clone(), 0.0, false));
    assert!(launched(until.clone(), 4.0, false));
    assert!(!launched(until, 10.0, false));
    assert!(launched(Null, 10.0, false));
    // A person's Send now passed it already.
    assert!(launched(Float(NOW + 900.0), 10.0, true));
}

fn not_started(category: &str, damage: Vec<(&str, Value)>) -> String {
    let due = changed(whole("waiting_retry", category), damage);
    let script = ready(&SOUND, due.clone());
    script.set(
        "send",
        Ok(object(vec![
            ("outcome", "not_started".into()),
            ("error_code", "process_not_started".into()),
        ])),
    );
    let mut engine = script.engine();
    engine.set_usage_cache(Some((NOW - 14.0, object(vec![("available", true.into())]))));
    engine.attempt(&due).unwrap();
    assert_eq!(count(&script, "SEND("), 1, "{}", log(&script));
    log(&script)
}

fn bad_counts() -> Vec<Value> {
    let numbers = [1.5, -1.0, f64::NAN, f64::INFINITY, 1e300].map(Float);
    let mut found = vec!["two".into(), "".into(), (-3).into(), i64::MAX.into()];
    found.extend(numbers);
    found
}

#[test]
fn a_count_that_cannot_be_read_ends_a_send_that_never_left() {
    for bad in bad_counts() {
        let log = not_started("server_5xx", vec![("retry_count", bad.clone())]);
        assert!(log.contains("\"state\": \"failed\""), "{bad:?} {log}");
        assert!(log.contains("queue_launch_retry_limit"), "{bad:?} {log}");
        assert!(log.contains("\"submitted_at\": null"), "{bad:?} {log}");
        assert!(log.contains("\"retry_count\": 5"), "{bad:?} {log}");
        assert_eq!(log.matches("notify(").count(), 1, "{bad:?} {log}");
    }
    for sound in [0.into(), Float(1.0), true.into()] {
        let log = not_started("server_5xx", vec![("retry_count", sound)]);
        assert!(log.contains("queue_process_not_started"), "{log}");
    }
}

#[test]
fn a_spent_budget_is_never_read_as_an_unspent_one() {
    for name in [
        "recovery_attempts",
        "no_progress_count",
        "chain_continuations",
    ] {
        for bad in bad_counts() {
            let due = changed(
                whole("waiting_retry", "server_5xx"),
                vec![(name, bad.clone())],
            );
            let script = ready(&SOUND, due.clone());
            script.engine().attempt(&due).unwrap();
            let log = log(&script);
            assert!(!log.contains("CLAIM("), "{name} {bad:?} {log}");
            assert!(log.contains("exhausted\""), "{name} {bad:?} {log}");
            assert_eq!(log.matches("notify(").count(), 1, "{name} {bad:?} {log}");
        }
    }
    // A usage limit's own wait counts no attempts: what stands there changes nothing.
    let counts = vec![
        ("recovery_attempts", "two".into()),
        ("retry_count", 0.into()),
    ];
    let log = not_started("usage_limit", counts);
    assert!(log.contains("queue_process_not_started"), "{log}");
}

#[test]
fn a_time_that_cannot_be_read_holds_only_its_own_record() {
    for name in ["not_before", "next_retry_at", "reset_at"] {
        for bad in ["soon".into(), Float(f64::NAN), Value::Array(vec![1.into()])] {
            let held = changed(
                whole("waiting_retry", "server_5xx"),
                vec![(name, bad), ("thread_id", "held".into())],
            );
            let script = ready(&SOUND, whole("waiting_retry", "server_5xx"));
            let mut engine = script.engine();
            for _ in 0..3 {
                engine.attempt(&held).unwrap();
            }
            let log = log(&script);
            assert!(!log.contains("CLAIM("), "{name} {log}");
            assert!(!log.contains("UPDATE("), "{name} {log}");
            let said = log.matches("eligibility_check_failed_no_submission");
            assert_eq!(said.count(), 1, "{name} {log}");
        }
    }
}

#[test]
fn a_first_time_that_cannot_be_read_is_not_written_back() {
    for bad in ["then".into(), Float(f64::NAN), Float(-4.0)] {
        let due = changed(
            whole("waiting_retry", "server_5xx"),
            vec![("first_queued_at", bad)],
        );
        let script = ready(&SOUND, due.clone());
        script.engine().attempt(&due).unwrap();
        let log = log(&script);
        let now = "\"first_queued_at\": 1790000000.0";
        assert!(log.contains(now), "{log}");
    }
}
