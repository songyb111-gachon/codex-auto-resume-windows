use super::*;
use crate::answers::{record, state_file, thread};

#[test]
fn a_conversations_switch_answers_with_what_it_wrote_itself() {
    let made = twin_common::made("thread-answers");
    record(&made, 1, &[]);
    // In place of another surface that switches it off again at once. Set once the store is open: it refuses a
    // state that has a trigger.
    let path = state_file(&made);
    *made.host.on_now.lock().unwrap() = Some(Box::new(move || {
        let off = "BEGIN UPDATE threads SET enabled = 0 WHERE thread_id = NEW.thread_id; END;";
        rusqlite::Connection::open(path)
            .unwrap()
            .execute_batch(&format!(
                "CREATE TRIGGER added AFTER INSERT ON threads WHEN NEW.enabled = 1 {off}
                 CREATE TRIGGER moved AFTER UPDATE ON threads WHEN NEW.enabled = 1 {off}"
            ))
            .unwrap();
    }));
    let named = Value::from(thread(1));
    let answer = made
        .control
        .set_thread_enabled(&named, true, "mcp")
        .unwrap();
    assert_eq!(
        answer.into_object().unwrap().get("enabled"),
        Some(&Value::Bool(true))
    );
    let stored: i64 = crate::answers::open(&made)
        .query_row("SELECT enabled FROM threads", [], |row| row.get(0))
        .unwrap();
    assert_eq!(stored, 0, "the other surface was there");
}
