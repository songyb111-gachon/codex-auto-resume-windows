use super::*;
use crate::answers::{NOW, key, record, thread};
use rusqlite::types::Value as Cell;

/// Another surface finishes the recovery the moment a postponement is written: what is told is still of the write.
#[test]
fn a_postponement_is_told_as_it_was_written() {
    let made = twin_common::made("postponed-answer");
    record(&made, 1, &[]);
    let before = cell(&made, 1, "state");
    let Cell::Text(waiting) = &before else {
        panic!("{before:?}")
    };
    let store = car_store::Store::open(
        std::path::Path::new(&made.control.paths.state_dir),
        made.control.host.links(),
    )
    .unwrap();
    let database = crate::answers::open(&made);
    for code in ["postponed", "unpostponed"] {
        database
            .execute_batch(&format!(
                "UPDATE interruptions SET state = '{waiting}';
                 CREATE TRIGGER after_{code} AFTER INSERT ON events WHEN new.code = '{code}'
                 BEGIN UPDATE interruptions SET state = 'superseded'; END"
            ))
            .unwrap();
        let until = Value::Float(NOW + 1800.0);
        let settled = if code == "postponed" {
            store.postpone_settled(&key(1), &thread(1), &until, NOW, "gui")
        } else {
            store.unpostpone_settled(&key(1), &thread(1), NOW, "gui")
        }
        .unwrap();
        assert!(settled.answer.0, "{:?}", settled.answer.1);
        assert_eq!(cell(&made, 1, "state"), Cell::Text("superseded".into()));
        let told = settled.record.into_object().unwrap();
        assert_eq!(word(&told, "state"), *waiting);
        assert_eq!(told.get("not_before"), Some(&settled.answer.1));
    }
}

#[test]
fn a_postponement_and_its_undoing_answer_as_the_list_does() {
    let made = twin_common::made("postponed-listed");
    record(&made, 1, &[]);
    let state = cell(&made, 1, "state");
    let mut asked = row(1);
    asked.insert_str(asked.len() - 1, ",\"minutes\":30");
    let answer = done(&made, "postpone", &asked);
    assert_eq!(Cell::Text(word(&answer, "state")), state);
    let answer = done(&made, "unpostpone", &row(1));
    assert_eq!(Cell::Text(word(&answer, "state")), state);
    let listed = made.control.list_pending(false, None).unwrap();
    let listed = listed[0].clone().into_object().unwrap();
    assert_eq!(answer.get("eligible_at"), listed.get("eligible_at"));
}
