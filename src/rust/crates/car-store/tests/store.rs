//! car-store on its own, in scratch folders: the cases the differential harness (tests/rustdiff/diffs_store.py)
//! runs against the reference, kept here as table tests so `cargo test` holds them without a Python.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use car_machine::json::{Map, Str, Value};
use car_store::claims::Claim;
use car_store::records::Register;
use car_store::schema::{MARK_VALUE, SCHEMA_VERSION};
use car_store::session::Links;
use car_store::{Kind, Options, Store};

const THREAD: &str = "0a1b2c3d-0001-7000-8000-000000000001";
const NOW: f64 = 1_700_000_100.0;

fn scratch(name: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let folder = std::env::temp_dir().join(format!(
        "car-store-test-{}-{}-{name}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

fn key(index: u8) -> String {
    format!("{:02x}", index + 1).repeat(32)
}

fn record(index: u8, category: &str) -> Map {
    let mut map = Map::new();
    let mut put = |name: &str, value: Value| {
        map.insert(Str::new(name), value);
    };
    put("thread_id", Value::from(THREAD));
    put(
        "turn_id",
        Value::from(format!("0a1b2c3d-0002-7000-8000-{:012}", index)),
    );
    put("completed_at", Value::Float(110.0));
    put("started_at", Value::Float(105.0));
    put("ordinal", Value::from(i64::from(index)));
    put("interruption_id", Value::from(key(index)));
    put("reset_at", Value::Null);
    put("limit_type", Value::from("x"));
    put("uncertain", Value::Bool(false));
    put("category", Value::from(category));
    map
}

/// std's own reading of a link: car-platform's probe is the product's, and these folders hold no junction.
struct StdLinks;

impl Links for StdLinks {
    fn is_symlink(&self, path: &Path) -> bool {
        std::fs::symlink_metadata(path).is_ok_and(|found| found.file_type().is_symlink())
    }
}

fn pinned(migrate: bool) -> Options {
    Options {
        migrate,
        check: true,
        clock: Box::new(|| NOW),
        links: Arc::new(StdLinks),
    }
}

#[test]
fn a_fresh_state_is_schema_5_and_marked_by_the_watcher() {
    let home = scratch("fresh");
    let store = Store::open_with(&home, pinned(false)).expect("opens");
    assert_eq!(store.schema_version().unwrap(), SCHEMA_VERSION);
    assert_eq!(
        store.pragma("application_id").unwrap(),
        Value::from(MARK_VALUE)
    );
    assert_eq!(
        store.pragma("busy_timeout").unwrap(),
        Value::from(10_000i64)
    );
    assert_eq!(store.pragma("foreign_keys").unwrap(), Value::from(1i64));
    assert_eq!(store.pragma("synchronous").unwrap(), Value::from(2i64));
    assert_eq!(store.pragma("journal_mode").unwrap(), Value::from("delete"));
    drop(store);
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn hunt_restoring_starts_a_visible_wait_without_the_old_outcome() {
    use car_store::records::Update;
    let home = scratch("restore");
    let store = Store::open_with(&home, pinned(false)).unwrap();
    let id = key(0);
    store
        .register(&record(0, "server_5xx"), NOW, &Register::default())
        .unwrap();
    let fail = |at| {
        let changes = Map::from([
            ("state".into(), Value::from("retry_budget_exhausted")),
            ("outcome_at".into(), Value::Float(at)),
        ]);
        store.update(&id, &changes, &Update::default()).unwrap();
    };
    fail(NOW);
    store.hide_history(NOW + 1., "gui").unwrap();
    assert!(store.history(false, 10).unwrap().is_empty());
    assert!(store.restore_budget(&id, NOW + 2., "gui", 3).unwrap());
    let row = store.pending().unwrap().pop().unwrap();
    assert_eq!(
        (&row["history_hidden_at"], &row["outcome_at"]),
        (&Value::Null, &Value::Null)
    );
    fail(NOW + 3.);
    assert_eq!(
        store.history(false, 10).unwrap()[0]["outcome_at"],
        Value::Float(NOW + 3.)
    );
    drop(store);
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn hunt_a_switch_cannot_undo_another_connections_cancellation() {
    let home = scratch("bound");
    let store = Store::open_with(&home, pinned(false)).unwrap();
    let other = Store::open_with(&home, pinned(false)).unwrap();
    store
        .register(&record(0, "server_5xx"), NOW, &Register::default())
        .unwrap();
    let id = key(0);
    assert!(
        store
            .set_bound_enabled(&id, THREAD, true, "gui")
            .unwrap()
            .is_some()
    );
    other.cancel_thread(THREAD, NOW + 1., "gui").unwrap();
    let stale = store.set_bound_enabled(&id, THREAD, true, "gui").unwrap();
    assert!(!other.thread_enabled(THREAD).unwrap());
    assert!(stale.is_none());
    drop(other);
    drop(store);
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn hunt_latest_outcome_can_be_older_than_two_hundred_detections() {
    let home = scratch("recent");
    let store = Store::open_with(&home, pinned(false)).unwrap();
    for i in 0..=200 {
        store
            .register(
                &record(i, "server_5xx"),
                NOW + f64::from(i),
                &Register::default(),
            )
            .unwrap();
    }
    for i in [197, 198, 199, 200, 0] {
        let changes = Map::from([
            ("state".into(), Value::from("retry_budget_exhausted")),
            (
                "outcome_at".into(),
                Value::Float(NOW + if i == 0 { 400. } else { f64::from(i) }),
            ),
        ]);
        store
            .update(&key(i), &changes, &Default::default())
            .unwrap();
    }
    let recent = store.recent_outcomes().unwrap();
    assert_eq!(recent.len(), 4);
    assert_eq!(recent[0]["interruption_id"], Value::from(key(0)));
    assert_eq!(recent[1]["interruption_id"], Value::from(key(200)));
    drop(store);
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn registration_rechecks_the_tier_changed_after_detection() {
    let home = scratch("tier");
    let store = Store::open_with(&home, pinned(false)).unwrap();
    store.set_enabled(true, NOW).unwrap();
    for (index, tier, hold) in [(0, "ask_first", "ask"), (1, "notify_only", "notify_only")] {
        store
            .set_thread_tier(THREAD, &Value::from("automatic"), NOW, "gui")
            .unwrap();
        let detected = Register::default();
        assert_eq!(store.thread_tier(THREAD).unwrap(), Value::from("automatic"));
        store
            .set_thread_tier(THREAD, &Value::from(tier), NOW, "gui")
            .unwrap();
        assert!(
            store
                .register(&record(index, "server_5xx"), NOW, &detected)
                .unwrap()
        );
        assert_eq!(
            store.get(&key(index)).unwrap().unwrap().get("hold"),
            Some(&Value::from(hold))
        );
        assert!(
            !store
                .reserve_detailed(&key(index), NOW + 10.0, &Claim::default())
                .unwrap()
                .0
        );
    }
    drop(store);
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn one_claim_then_possibly_sent() {
    let home = scratch("claim");
    let store = Store::open_with(&home, pinned(false)).unwrap();
    store.set_enabled(true, NOW).unwrap();
    assert!(
        store
            .register(&record(0, "server_5xx"), NOW, &Register::default())
            .unwrap()
    );
    assert!(
        !store
            .register(&record(0, "server_5xx"), NOW, &Register::default())
            .unwrap()
    );
    let claim = Claim::default();
    assert_eq!(
        store.reserve_detailed(&key(0), NOW + 10.0, &claim).unwrap(),
        (true, None, None)
    );
    assert_eq!(
        store.reserve_detailed(&key(0), NOW + 11.0, &claim).unwrap(),
        (
            false,
            Some("submission_safe".into()),
            Some("possibly_sent".into())
        )
    );
    // A kind core never recovers alone is refused by the NULL plug's claim.
    assert!(
        store
            .register(&record(1, "unknown"), NOW, &Register::default())
            .unwrap()
    );
    let (granted, gate, _) = store.reserve_detailed(&key(1), NOW + 12.0, &claim).unwrap();
    assert!(!granted);
    assert_eq!(gate.as_deref(), Some("submission_safe"));
    drop(store);
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn an_older_schema_waits_for_the_watcher_and_a_newer_one_is_refused() {
    let home = scratch("versions");
    drop(Store::open_with(&home, pinned(false)).unwrap());
    let path = home.join("state.sqlite");
    let set = |sql: &str| {
        let connection = rusqlite::Connection::open(&path).unwrap();
        connection.execute_batch(sql).unwrap();
    };
    set("PRAGMA user_version=6; PRAGMA application_id=0;");
    let refused = Store::open_with(&home, pinned(false))
        .err()
        .expect("refused");
    assert_eq!(refused.kind(), Some(Kind::StateFromNewerVersion));
    set("PRAGMA user_version=5;");
    assert!(
        Store::open_with(&home, pinned(true)).is_ok(),
        "a current state opens and is marked again"
    );
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn interrupted_first_creation_leaves_a_state_that_can_still_open() {
    let home = scratch("interrupt");
    std::fs::create_dir_all(&home).unwrap();
    // Simulate a journal the first creator cannot write.
    let obstacle = car_machine::pyfile::sole(&home.join("state.sqlite-journal")).unwrap();
    drop(Store::open_with(&home, pinned(false)));
    drop(obstacle);
    let again = Store::open_with(&home, pinned(false)).expect("opens after the interruption");
    assert_eq!(again.schema_version().unwrap(), SCHEMA_VERSION);
    drop(again);
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn an_empty_existing_file_is_never_reset() {
    let home = scratch("empty");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("state.sqlite"), b"").unwrap();
    let refused = Store::open_with(&home, pinned(false))
        .err()
        .expect("refused");
    assert_eq!(
        refused.message(),
        "Existing state is empty or uninitialized; refusing to reset"
    );
    std::fs::remove_dir_all(home).unwrap();
}

/// test_store `a_row_with_a_column_this_version_does_not_know_is_a_record_schema_error`: a column another
/// connection adds AFTER the store is open is in the next row a read gives (SQLite re-prepares the statement
/// on its first step), so every read of a record fails closed with the record-schema error.
#[test]
fn a_column_added_after_the_store_opened_is_a_record_schema_error() {
    let home = scratch("newcolumn");
    let store = Store::open_with(&home, pinned(false)).unwrap();
    store.set_enabled(true, NOW).unwrap();
    assert!(
        store
            .register(&record(0, "server_5xx"), NOW, &Register::default())
            .unwrap()
    );
    // Read once first, so the store's connection has prepared every statement on the old schema.
    assert!(store.get(&key(0)).unwrap().is_some());
    let other = rusqlite::Connection::open(home.join("state.sqlite")).unwrap();
    other
        .execute_batch("ALTER TABLE interruptions ADD COLUMN from_a_newer_version TEXT")
        .unwrap();
    let reads: [(&str, Result<usize, car_store::Error>); 4] = [
        (
            "get",
            store.get(&key(0)).map(|row| usize::from(row.is_some())),
        ),
        ("all_records", store.all_records().map(|rows| rows.len())),
        ("pending", store.pending().map(|rows| rows.len())),
        ("history", store.history(true, 100).map(|rows| rows.len())),
    ];
    for (name, read) in reads {
        let refused = read.err().unwrap_or_else(|| panic!("{name} read the row"));
        assert_eq!(refused.message(), "Invalid record schema", "{name}");
        assert_eq!(refused.kind(), Some(Kind::RecordSchemaMismatch), "{name}");
    }
    drop(other);
    drop(store);
    std::fs::remove_dir_all(home).unwrap();
}

/// A probe that holds every path to be a junction: a name surrogate that `is_symlink` (CPython's, symbolic links only)
/// is not.
struct JunctionEverywhere;

impl Links for JunctionEverywhere {
    fn is_symlink(&self, _path: &Path) -> bool {
        false
    }
    fn is_name_surrogate(&self, _path: &Path) -> bool {
        true
    }
}

/// F1 (AUDIT-v0628): a state folder that is a junction is refused as a symbolic link is - v0.6.26 opened it and wrote
/// the state through it - and nothing is made there.
#[test]
fn a_state_folder_that_is_a_junction_is_refused() {
    let home = scratch("junction");
    std::fs::create_dir_all(&home).unwrap();
    let options = Options {
        migrate: false,
        check: true,
        clock: Box::new(|| NOW),
        links: Arc::new(JunctionEverywhere),
    };
    let refused = Store::open_with(&home, options).err().expect("refused");
    assert!(
        refused
            .to_string()
            .contains("State paths must not be symbolic links"),
        "{refused}"
    );
    assert!(!home.join("state.sqlite").exists(), "nothing was written");
    std::fs::remove_dir_all(home).unwrap();
}
