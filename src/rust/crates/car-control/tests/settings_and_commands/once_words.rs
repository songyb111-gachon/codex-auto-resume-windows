use super::*;
use crate::answers::{key, record, thread};

#[test]
fn words_that_cannot_be_read_now_are_not_said_to_be_none() {
    let made = twin_common::made("once-unread");
    record(&made, 1, &[]);
    record(&made, 2, &[]);
    done(
        &made,
        "once-words",
        &format!(
            "{{\"interruption_id\":\"{}\",\"thread_id\":\"{}\",\"text\":\"Run the tests first.\"}}",
            key(1),
            thread(1)
        ),
    );
    let asked = format!("{{\"interruption_id\":\"{}\"}}", key(1));
    let listed = || -> Vec<Value> {
        made.control
            .list_pending(false, None)
            .unwrap()
            .into_iter()
            .map(|each| each.into_object().unwrap()["once_words"].clone())
            .collect()
    };
    let count = || {
        car_control::oncewords::OnceWords::of(
            &made.control.paths.once_words_file,
            &*made.control.host,
        )
        .count()
    };
    let held = locked(&made.control.paths.once_words_file);
    assert_eq!(refused(&made, "once-words", &asked), "state_busy");
    assert_eq!(listed(), [Value::Null, Value::Null]);
    assert!(count().is_err(), "no count is not a count of none");
    drop(held);
    assert_eq!(
        word(&done(&made, "once-words", &asked), "text"),
        "Run the tests first."
    );
    assert_eq!(listed(), [Value::Bool(true), Value::Bool(false)]);
    assert_eq!(count(), Ok(1));
}
