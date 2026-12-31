use super::*;
use car_store::journal::{EVENT_LIMIT, EVENT_MAX_AGE};

/// A recovery that waits, one that is over, and more entries of nobody's than the journal keeps, written at `late`.
fn crowded(name: &str, late: f64) -> (PathBuf, Store, rusqlite::Connection) {
    let home = scratch(name);
    let store = Store::open_with(&home, pinned(false)).unwrap();
    store.set_enabled(true, NOW).unwrap();
    for index in 0..2 {
        assert!(
            store
                .register(&record(index, "server_5xx"), NOW, &Register::default())
                .unwrap()
        );
    }
    let db = rusqlite::Connection::open(&store.path).unwrap();
    db.execute(
        "UPDATE interruptions SET state='recovered' WHERE interruption_id=?",
        [key(1)],
    )
    .unwrap();
    db.execute(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<?) \
         INSERT INTO events (at, code, flags) SELECT ?, 'state', 0 FROM n",
        rusqlite::params![EVENT_LIMIT + 300, late],
    )
    .unwrap();
    (home, store, db)
}

fn entries(db: &rusqlite::Connection, of: &str) -> Vec<i64> {
    db.prepare("SELECT event_id FROM events WHERE interruption_id=? ORDER BY event_id")
        .unwrap()
        .query_map([of], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn pruning_keeps_the_story_of_a_recovery_that_still_runs() {
    for (name, late) in [
        ("story-number", NOW + 1.),
        ("story-age", NOW + EVENT_MAX_AGE + 1.),
    ] {
        let (home, store, db) = crowded(name, late);
        let story = entries(&db, &key(0));
        assert!(!story.is_empty() && !entries(&db, &key(1)).is_empty());
        // Off writes no entry; on writes one, and with it the limits are kept.
        for on in [false, true] {
            store
                .set_thread_enabled(THREAD, on, "gui", Some(late + 1.))
                .unwrap();
        }
        assert_eq!(entries(&db, &key(0)), story, "{name}: a waiting recovery");
        assert!(entries(&db, &key(1)).is_empty(), "{name}: one that is over");
        let count: i64 = db
            .query_row("SELECT count(*) FROM events", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, EVENT_LIMIT, "{name}");
        drop((db, store));
        std::fs::remove_dir_all(home).unwrap();
    }
}
