//! What waits when something could not be read or written just then: nothing is lost by it, and nothing goes sooner.
use crate::Odd;
use crate::records::{changed, whole};
use crate::world::{NOW, Script, object};
use car_machine::json::Value::{self, Float, Null};
use car_policy::classify::failures;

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
