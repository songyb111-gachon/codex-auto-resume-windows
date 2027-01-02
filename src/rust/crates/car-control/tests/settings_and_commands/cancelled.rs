use super::*;
use crate::answers::record;

#[test]
fn a_second_cancel_tells_being_taken_back_from_over() {
    let made = twin_common::made("cancel-twice");
    record(
        &made,
        1,
        &[("state", "'queued'"), ("submitted_at", "1789999000.0")],
    );
    record(&made, 2, &[]);
    let first = done(&made, "cancel", &row(1));
    assert_eq!(first.get("changed"), Some(&Value::Bool(true)));

    let again = done(&made, "cancel", &row(1));
    assert_eq!(again.get("changed"), Some(&Value::Bool(false)));
    assert_eq!(word(&again, "state"), "queued");
    let said = word(&again, "message");
    assert!(
        said.starts_with("already cancelled") && said.contains("still queued"),
        "{said}"
    );

    let all = done(&made, "cancel-all", "null");
    let count = |name: &str| all.get(name).cloned();
    assert_eq!(count("requested"), Some(Value::from(2)));
    assert_eq!(count("cancelled"), Some(Value::from(1)));
    assert_eq!(count("already_finished"), Some(Value::from(0)));
    assert_eq!(count("withdrawing"), Some(Value::from(1)));

    let over = done(&made, "cancel", &row(2));
    assert_eq!(word(&over, "message"), "already finished; nothing to stop");
    let still = |answer: &Map| answer.get("withdrawing").cloned();
    assert_eq!(
        [still(&first), still(&again), still(&over)],
        [None, Some(Value::Bool(true)), None]
    );
}
