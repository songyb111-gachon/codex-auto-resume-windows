//! A parent turn that nobody could read may have been taken over by the person.
use super::*;

const OTHER: &str =
    "INSERT INTO thread_items (thread_id,turn_id,item_id,rollout_ordinal,item_json,item_type)
     SELECT thread_id,turn_id,'other',10,'{}','userMessage' FROM thread_turns
     ORDER BY rollout_ordinal DESC LIMIT 1";

/// The continuation's turn failed, its record followed it for a day, and no look at it ever succeeded.
fn unread(name: &str, start: &str) -> (World, String, String) {
    let mut w = scratch(name);
    let (thread, key) = due(&mut w, world::UNKNOWN);
    w.tick(130.0);
    child(&w, &thread, &key);
    let turn: String = history(&w)
        .query_row(
            "SELECT turn_id FROM thread_turns ORDER BY rollout_ordinal DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    Connection::open(&w.store.path)
        .unwrap()
        .execute(
            &format!(
                "UPDATE interruptions SET state='turn_started',last_error=NULL,recovery_turn_id=?1,
                 turn_started_at={start}"
            ),
            [&turn],
        )
        .unwrap();
    away(&w, true);
    w.clock.turn(90_000.0);
    w.engine.observe_all().unwrap();
    assert_eq!(w.state(&thread).0, "outcome_unverified");
    (w, thread, key)
}

fn away(w: &World, gone: bool) {
    history(w)
        .execute_batch(if gone {
            "ALTER TABLE thread_items RENAME TO items_away"
        } else {
            "ALTER TABLE items_away RENAME TO thread_items"
        })
        .unwrap();
}

#[test]
fn an_unread_parent_is_looked_at_before_its_failure_is_taken_up() {
    for start in ["NULL", "submitted_at"] {
        let (mut w, _, key) = unread("takeover", start);
        away(&w, false);
        history(&w).execute_batch(OTHER).unwrap();
        for _ in 0..4 {
            w.tick(1_000.0);
        }
        assert_eq!(w.sim.sends.load(Ordering::SeqCst), 1, "{start}");
        let rows = w.store.all_records().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["interruption_id"], Value::from(key));
        assert_eq!(rows[0]["state"], Value::from("outcome_unverified"));
        assert_eq!(rows[1]["last_error"], Value::from("parent_handed_over"));
        assert_eq!(rows[1]["state"], Value::from("superseded"));
    }
}

#[test]
fn an_unread_parent_nobody_took_over_still_lets_its_failure_recover() {
    for start in ["NULL", "submitted_at"] {
        let (mut w, _, _) = unread("untouched", start);
        away(&w, false);
        w.sim.outcome.store(world::QUEUED, Ordering::SeqCst);
        for _ in 0..4 {
            w.tick(1_000.0);
        }
        assert_eq!(w.sim.sends.load(Ordering::SeqCst), 2, "{start}");
        assert_eq!(w.store.all_records().unwrap().len(), 2);
    }
}
