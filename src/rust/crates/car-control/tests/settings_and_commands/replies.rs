use super::*;
use crate::answers::{record, state_file, thread};
use std::sync::atomic::{AtomicBool, Ordering};

/// `sql` written again and again by other programs while `body` runs, each time the moment the state is free.
fn beside(made: &Made, sql: &str, body: impl FnOnce()) {
    struct Over<'a>(&'a AtomicBool);
    impl Drop for Over<'_> {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Relaxed);
        }
    }
    let over = AtomicBool::new(false);
    std::thread::scope(|scope| {
        for _ in 0..2 {
            let other = crate::answers::open(made);
            let stop = &over;
            scope.spawn(move || {
                other.busy_timeout(std::time::Duration::ZERO).unwrap();
                other.execute_batch("PRAGMA synchronous = OFF").unwrap();
                while !stop.load(Ordering::Relaxed) {
                    let _ = other.execute_batch(sql);
                    std::thread::yield_now();
                }
            });
        }
        let _over = Over(&over);
        body();
    });
}

#[test]
fn pause_and_resume_answer_with_what_they_wrote_themselves() {
    let made = twin_common::made("switch-answers");
    record(&made, 1, &[]);
    let switched = |tool: &str, on: bool| {
        for _ in 0..200 {
            let (said, data) = told(&made, tool, "{}");
            // Another program that writes all the time may keep the state busy; that is no answer.
            if data.contains_key("error_code") {
                continue;
            }
            assert_eq!(data.get("enabled"), Some(&Value::Bool(on)), "{said}");
        }
    };
    let on = "UPDATE settings SET enabled = 1, armed_at = 1789999000.0";
    beside(&made, on, || switched("pause_auto_recovery", false));
    let off = "UPDATE settings SET enabled = 0";
    beside(&made, off, || switched("resume_auto_recovery", true));
}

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
