use car_store::journal::{Event, event};
use rusqlite::Connection;

#[test]
fn journal_retention_applies_even_when_no_recovery_is_running() {
    let db = Connection::open_in_memory().unwrap();
    car_store::schema::create_schema(&db).unwrap();
    let start = 1_700_000_000.0;
    for offset in 0..5000 {
        event(&db, start + offset as f64, "paused", Event::default()).unwrap();
    }
    // First activity after a long absence. No pending rows can protect old entries.
    let now = start + 92.0 * 86400.0;
    event(&db, now, "paused", Event::default()).unwrap();
    let counts: (i64, i64) = db
        .query_row(
            "SELECT count(*), sum(at < ?) FROM events",
            [now - 90.0 * 86400.0],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(counts, (1, 0), "(retained, over 90 days) after a write");
}

fn held(db: &Connection, cutoff: f64) -> (i64, i64) {
    db.query_row(
        "SELECT count(*), coalesce(sum(at < ?), 0) FROM events",
        [cutoff],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .unwrap()
}

/// PROM-3's neighbours: 5,000 entries, the newest, after every write past them.
#[test]
fn both_bounds_hold_after_every_single_write() {
    let db = Connection::open_in_memory().unwrap();
    car_store::schema::create_schema(&db).unwrap();
    let start = 1_700_000_000.0;
    let limit = car_store::journal::EVENT_LIMIT;
    for offset in 0..limit + 300 {
        event(&db, start + offset as f64, "paused", Event::default()).unwrap();
        if offset >= limit {
            assert_eq!(held(&db, 0.0).0, limit, "after write {offset}");
        }
    }
    let oldest: f64 = db
        .query_row("SELECT min(at) FROM events", [], |row| row.get(0))
        .unwrap();
    assert_eq!(oldest, start + 300.0, "the newest are the ones kept");
}

/// An entry written while the clock was ahead does not hide the old ones after it.
#[test]
fn an_entry_from_a_clock_that_was_ahead_does_not_keep_the_old_ones() {
    let db = Connection::open_in_memory().unwrap();
    car_store::schema::create_schema(&db).unwrap();
    let start = 1_700_000_000.0;
    event(&db, start + 400.0 * 86400.0, "paused", Event::default()).unwrap();
    for offset in 0..10 {
        event(&db, start + offset as f64, "paused", Event::default()).unwrap();
    }
    let now = start + 92.0 * 86400.0;
    event(&db, now, "paused", Event::default()).unwrap();
    assert_eq!(held(&db, now - 90.0 * 86400.0), (2, 0));
}
