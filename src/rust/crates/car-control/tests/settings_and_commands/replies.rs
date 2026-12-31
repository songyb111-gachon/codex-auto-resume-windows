use super::*;
use crate::answers::{record, thread};
use std::sync::atomic::{AtomicBool, Ordering};

/// `sql` written again and again by another program while `body` runs.
fn beside(made: &Made, sql: &str, body: impl FnOnce()) {
    let over = AtomicBool::new(false);
    let other = crate::answers::open(made);
    std::thread::scope(|scope| {
        let stop = &over;
        scope.spawn(move || {
            other
                .busy_timeout(std::time::Duration::from_secs(5))
                .unwrap();
            while !stop.load(Ordering::Relaxed) {
                let _ = other.execute_batch(sql);
            }
        });
        struct Over<'a>(&'a AtomicBool);
        impl Drop for Over<'_> {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Relaxed);
            }
        }
        let _over = Over(&over);
        body();
    });
}

#[test]
fn a_switch_answers_with_what_it_wrote_itself() {
    let made = twin_common::made("switch-answers");
    record(&made, 1, &[]);
    beside(
        &made,
        "UPDATE settings SET enabled = 1, armed_at = 1789999000.0",
        || {
            for _ in 0..200 {
                let (said, data) = told(&made, "pause_auto_recovery", "{}");
                assert!(said.starts_with("Automatic recovery is paused"), "{said}");
                assert_eq!(data.get("enabled"), Some(&Value::Bool(false)));
            }
        },
    );
    beside(&made, "UPDATE settings SET enabled = 0", || {
        for _ in 0..200 {
            let (_, data) = told(&made, "resume_auto_recovery", "{}");
            assert_eq!(data.get("enabled"), Some(&Value::Bool(true)));
        }
    });
    let asked = format!("{{\"thread_id\":\"{}\"}}", thread(1));
    beside(&made, "UPDATE threads SET enabled = 0", || {
        for _ in 0..200 {
            let (_, data) = told(&made, "enable_conversation_recovery", &asked);
            assert_eq!(data.get("enabled"), Some(&Value::Bool(true)));
        }
    });
}
