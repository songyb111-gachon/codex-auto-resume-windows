//! A look that comes back goes on past a record that does not hold up; a listing for a decision does not.
use car_machine::domain::states::RecordState;
use car_machine::json::{Map, Value};
use car_store::claims::Claim;
use car_store::records::Register;
use car_store::session::Links;
use car_store::{Kind, Store};
use rusqlite::Connection;
use std::path::{Path, PathBuf};

const NOW: f64 = 1_700_000_100.25;

struct Home(PathBuf);
impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
struct Local;
impl Links for Local {
    fn is_symlink(&self, _: &Path) -> bool {
        false
    }
}

fn thread(n: u8) -> String {
    format!("0a1b2c3d-0001-7000-8000-{n:012}")
}

fn three(name: &str) -> (Home, Store, Vec<String>) {
    let root = std::env::temp_dir().join(format!("car-swept-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let store = Store::open(&root, std::sync::Arc::new(Local)).unwrap();
    let ids = (1..=3).map(|n: u8| {
        let id = format!("{n:02x}").repeat(32);
        let record: Map = [
            ("interruption_id", Value::from(id.as_str())),
            ("thread_id", Value::from(thread(n))),
            (
                "turn_id",
                Value::from(format!("0a1b2c3d-0002-7000-8000-{n:012}")),
            ),
            ("category", Value::from("server_5xx")),
            ("completed_at", Value::Float(110.0)),
            ("started_at", Value::Float(105.0)),
            ("ordinal", Value::from(i64::from(n))),
            ("uncertain", Value::Bool(false)),
            ("limit_type", Value::from("x")),
            ("reset_at", Value::Null),
        ]
        .into_iter()
        .map(|(name, value)| (name.into(), value))
        .collect();
        assert!(store.register(&record, NOW, &Register::default()).unwrap());
        id
    });
    let ids = ids.collect();
    (Home(root), store, ids)
}

fn change(store: &Store, set: &str, id: &str) {
    let db = Connection::open(&store.path).unwrap();
    let sql = format!("UPDATE interruptions SET {set} WHERE interruption_id=?1");
    assert_eq!(db.execute(&sql, [id]).unwrap(), 1);
}

const WAITING: &[RecordState] = &[RecordState::WaitingRetry, RecordState::WaitingReset];

#[test]
fn a_damaged_record_is_named_and_the_others_are_read() {
    for damage in [
        "reset_at='soon'",
        "attempt_count=1.5",
        "marker='x'",
        "last_error=CAST(x'ff' AS TEXT)",
        "thread_id=x'00'",
    ] {
        let (_home, store, ids) = three("named");
        change(&store, damage, &ids[1]);
        let swept = store.swept(WAITING, None, None, &mut |_| true).unwrap();
        let read: Vec<_> = swept
            .records
            .iter()
            .map(|record| record.as_ref().id().or_empty().to_owned())
            .collect();
        assert_eq!(read, [ids[0].clone(), ids[2].clone()], "{damage}");
        assert_eq!(swept.left_out.len(), 1, "{damage}");
        assert_eq!(swept.left_out[0].id, ids[1], "{damage}");
        let named = &swept.left_out[0].thread;
        assert!(damage.starts_with("thread_id") || *named == thread(2));
        // What a decision is made from is still all of it or nothing.
        assert!(store.records_with(WAITING, None).is_err(), "{damage}");
    }
}

#[test]
fn sound_records_are_read_as_ever() {
    let (_home, store, ids) = three("sound");
    let swept = store.swept(WAITING, None, None, &mut |_| true).unwrap();
    let listed = store.records_with(WAITING, None).unwrap();
    let rows = |records: Vec<car_machine::domain::record::Record>| {
        records
            .into_iter()
            .map(|record| record.into_row())
            .collect::<Vec<_>>()
    };
    assert_eq!(rows(swept.records), rows(listed));
    assert!(swept.left_out.is_empty());
    let one =
        &mut |record: car_machine::domain::record::RecordRef<'_>| record.id().or_empty() == ids[2];
    assert_eq!(
        store.swept(WAITING, None, None, one).unwrap().records.len(),
        1
    );
    let none = store.swept(&[], None, None, &mut |_| true).unwrap();
    assert!(none.records.is_empty());
}

#[test]
fn another_schema_still_refuses_the_whole_listing() {
    let (_home, store, _) = three("schema");
    let db = Connection::open(&store.path).unwrap();
    db.execute_batch("ALTER TABLE interruptions ADD COLUMN extra")
        .unwrap();
    let error = store.swept(WAITING, None, None, &mut |_| true).unwrap_err();
    assert_eq!(error.kind(), Some(Kind::RecordSchemaMismatch));
}

#[test]
fn the_last_count_is_not_claimed_past() {
    let (_home, store, ids) = three("count");
    store.set_enabled(true, NOW).unwrap();
    change(&store, "attempt_count=9223372036854775807", &ids[0]);
    change(&store, "attempt_count=9223372036854775806", &ids[1]);
    for forced in [false, true] {
        let claim = Claim {
            forced,
            ..Claim::default()
        };
        let (claimed, gate, reason) = store
            .reserve_detailed(&ids[0], NOW + 900.0, &claim)
            .unwrap();
        assert!(!claimed);
        assert_eq!(gate.as_deref(), Some("attempt_budget"));
        assert_eq!(reason.as_deref(), Some("recovery_budget"));
    }
    assert!(
        store
            .reserve_detailed(&ids[1], NOW + 900.0, &Claim::default())
            .unwrap()
            .0
    );
    let count = |id: &str| store.get(id).unwrap().unwrap()["attempt_count"].clone();
    assert_eq!(count(&ids[0]), Value::from(i64::MAX));
    assert_eq!(count(&ids[1]), Value::from(i64::MAX));
}
