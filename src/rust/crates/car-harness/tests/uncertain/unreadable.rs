//! A stored record that does not hold up stops its own recovery, and no other one.
use super::*;
use std::cell::RefCell;
use std::rc::Rc;

type Said = Rc<RefCell<Vec<(Option<String>, String)>>>;

fn listen(w: &mut World) -> Said {
    let said = Said::default();
    let kept = said.clone();
    w.engine.log_sink = Box::new(move |thread, event, _| {
        kept.borrow_mut()
            .push((thread.map(str::to_owned), event.into()));
    });
    said
}

fn change(w: &World, set: &str, key: &str) {
    let db = Connection::open(&w.store.path).unwrap();
    let sql = format!("UPDATE interruptions SET {set} WHERE interruption_id=?1");
    assert_eq!(db.execute(&sql, [key]).unwrap(), 1);
}

fn cell(w: &World, column: &str, key: &str) -> rusqlite::types::Value {
    let sql = format!("SELECT {column} FROM interruptions WHERE interruption_id=?1");
    let db = Connection::open(&w.store.path).unwrap();
    db.query_row(&sql, [key], |row| row.get(0)).unwrap()
}

fn two(name: &str) -> (World, [(String, String); 2]) {
    let mut w = scratch(name);
    let threads = [w.new_conversation(), w.new_conversation()];
    for thread in &threads {
        w.codex(|home| home.fail_usage(thread, BASE, BASE + 60.0));
    }
    w.tick(1.0);
    w.sim.outcome.store(world::QUEUED, Ordering::SeqCst);
    let found = threads.map(|thread| {
        let key = w.record(&thread);
        (thread, key)
    });
    (w, found)
}

#[test]
fn a_damaged_record_does_not_hold_up_the_others() {
    for damage in [
        "reset_at='soon'",
        "retry_count=-1",
        "last_error=CAST(x'ff' AS TEXT)",
    ] {
        let (mut w, [(first, lost), (_, sound)]) = two("unreadable");
        change(&w, damage, &lost);
        let said = listen(&mut w);
        for _ in 0..4 {
            w.clock.turn(100.0);
            w.engine.tick().unwrap();
            w.engine.watch().unwrap();
        }
        assert_eq!(
            w.sim.sends.load(Ordering::SeqCst),
            1,
            "{damage} {:?}",
            said.borrow()
        );
        assert!(w.store.get(&sound).unwrap().unwrap()["submitted_at"] != Value::Null);
        assert_eq!(
            cell(&w, "submitted_at", &lost),
            rusqlite::types::Value::Null
        );
        let told = said.borrow();
        let about = |thread: &str| {
            told.iter()
                .filter(|(at, event)| {
                    at.as_deref() == Some(thread)
                        && event == "eligibility_check_failed_no_submission"
                })
                .count()
        };
        assert_eq!(about(&first), 1, "{damage} {told:?}");
    }
}

#[test]
fn a_damaged_record_does_not_let_the_others_go_after_a_sleep() {
    let (mut w, [(_, lost), (_, sound)]) = two("slept");
    change(&w, "reset_at='soon'", &lost);
    let after = Value::from("m30");
    w.engine
        .policy_values
        .insert("ask_after_sleep_minutes".into(), after);
    let since = w.clock.now();
    w.clock.turn(9_000.0);
    let held = w.engine.after_sleep(since, 9_000.0, w.clock.now()).unwrap();
    assert_eq!(held, 1);
    assert!(w.store.get(&sound).unwrap().unwrap()["hold"] != Value::Null);
    w.engine.tick().unwrap();
    assert_eq!(w.sim.sends.load(Ordering::SeqCst), 0);
}

/// What may be in Codex's queue for a conversation holds its next recovery, readable or not.
#[test]
fn a_damaged_record_in_flight_still_holds_its_conversation() {
    let (mut w, [(first, lost), (second, next)]) = two("inflight");
    change(&w, "state='submission_unknown', submitted_at='then'", &lost);
    change(&w, &format!("thread_id='{first}'"), &next);
    for _ in 0..4 {
        w.clock.turn(100.0);
        w.engine.tick().unwrap();
        w.engine.watch().unwrap();
    }
    assert_eq!(w.sim.sends.load(Ordering::SeqCst), 0, "{second}");
}

#[test]
fn a_count_with_no_next_one_is_never_claimed_past() {
    let (mut w, [(_, full), (_, sound)]) = two("counted");
    change(&w, "attempt_count=9223372036854775807", &full);
    for _ in 0..4 {
        w.clock.turn(100.0);
        w.engine.tick().unwrap();
    }
    assert_eq!(w.sim.sends.load(Ordering::SeqCst), 1);
    let full = w.store.get(&full).unwrap().unwrap();
    assert_eq!(full["attempt_count"], Value::from(i64::MAX));
    assert_eq!(full["submitted_at"], Value::Null);
    assert_eq!(full["last_error"], Value::from("recovery_budget"));
    assert!(w.store.get(&sound).unwrap().unwrap()["submitted_at"] != Value::Null);
}
