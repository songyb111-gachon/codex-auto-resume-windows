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
    let written = |thread: &str| log.matches(&format!("REGISTER({{\"thread_id\": \"{thread}\"")).count();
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
    assert_eq!(count(&script, "REFUND("), usize::from(!gone), "{}", log(&script));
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
