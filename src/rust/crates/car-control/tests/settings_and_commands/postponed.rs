use super::*;
use crate::answers::record;

/// Another surface finishes the recovery the moment the postponement is written: the answer is still of the write.
#[test]
fn a_postponement_is_answered_from_what_it_wrote() {
    let made = twin_common::made("postponed-answer");
    record(&made, 1, &[]);
    let before = cell(&made, 1, "state");
    let database = crate::answers::open(&made);
    let after = |code: &str| {
        database
            .execute_batch(&format!(
                "CREATE TRIGGER after_{code} AFTER INSERT ON events WHEN new.code = '{code}'
                 BEGIN UPDATE interruptions SET state = 'superseded'; END"
            ))
            .unwrap()
    };
    after("postponed");
    let mut asked = row(1);
    asked.insert_str(asked.len() - 1, ",\"minutes\":30");
    let state = |answer: &Map| rusqlite::types::Value::Text(word(answer, "state"));
    let done_one = done(&made, "postpone", &asked);
    assert_eq!(state(&done_one), before);
    assert_eq!(
        cell(&made, 1, "state"),
        rusqlite::types::Value::Text("superseded".into())
    );

    let rusqlite::types::Value::Text(waiting) = &before else {
        panic!("{before:?}")
    };
    database
        .execute_batch(&format!("UPDATE interruptions SET state = '{waiting}'"))
        .unwrap();
    after("unpostponed");
    let undone = done(&made, "unpostpone", &row(1));
    assert_eq!(state(&undone), before);
    assert_eq!(undone.get("not_before"), Some(&Value::Null));
    assert_ne!(undone.get("eligible_at"), Some(&Value::Null));
}
