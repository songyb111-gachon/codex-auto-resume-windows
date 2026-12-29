#[path = "store/wal.rs"]
mod wal;
use wal::{Local, wal};

use car_machine::domain::{
    newtypes::{HomeKey, InterruptionId},
    record::{ListedRef, PendingRef, Record, RecordRef},
    states::RecordState,
};
use car_machine::json::{self, Options, Str, Value};
use car_store::{Row, Store, records::Register};
use std::sync::Arc;

const CODES: &[&str] = &["state", "last_error", "queue_id"];
const LISTED: &[&str] = &[
    "interruption_id",
    "home_key",
    "thread_id",
    "state",
    "last_error",
    "category",
    "gate_eval",
];
const NOW: f64 = 1_700_000_100.0;

fn key(n: i64) -> String {
    format!("{n:064x}")
}

fn register(store: &Store) {
    store.set_enabled(true, NOW).unwrap();
    for n in [3, 2, 1] {
        let row = [
            (
                "thread_id",
                Value::from(format!("0a1b2c3d-0001-7000-8000-{n:012}")),
            ),
            (
                "turn_id",
                Value::from(format!("0a1b2c3d-0002-7000-8000-{n:012}")),
            ),
            ("completed_at", Value::Float(110.0)),
            ("started_at", Value::Float(105.0)),
            ("ordinal", Value::from(n)),
            ("interruption_id", Value::from(key(n))),
            ("reset_at", Value::Null),
            ("limit_type", Value::lit("x")),
            ("uncertain", Value::Bool(false)),
            ("category", Value::lit("server_5xx")),
        ]
        .into_iter()
        .map(|(k, v)| (Str::lit(k), v))
        .collect();
        let at = if n == 3 { NOW + 1.0 } else { NOW };
        assert!(
            store
                .register(&row, at, &Register::new(RecordState::WaitingReset))
                .unwrap()
        );
    }
}

fn wire(rows: impl IntoIterator<Item = Row>) -> String {
    let values = rows.into_iter().map(Value::Object).collect();
    json::to_string(&Value::Array(values), &Options::wire()).unwrap()
}

fn expected(store: &Store, ids: &[i64], columns: &[&str]) -> String {
    wire(ids.iter().map(|n| {
        let row = store.get(&key(*n)).unwrap().unwrap();
        if columns.is_empty() {
            return row;
        }
        columns
            .iter()
            .map(|name| (Str::new(name), row[*name].clone()))
            .collect()
    }))
}

fn compare(store: &Store) {
    let oldest = expected(store, &[1, 2, 3], &[]);
    assert_eq!(wire(store.all_records().unwrap()), oldest);
    assert_eq!(wire(store.pending().unwrap()), oldest);
    assert_eq!(
        wire(
            store
                .records_in(&["waiting_reset".into()], Some(""))
                .unwrap()
        ),
        oldest
    );
    assert_eq!(
        wire(store.pending_of(CODES).unwrap()),
        expected(store, &[1, 2, 3], CODES)
    );
    assert_eq!(
        wire(store.pending_of(LISTED).unwrap()),
        expected(store, &[1, 2, 3], LISTED)
    );
    assert_eq!(
        wire(store.history_of(false, 2, LISTED).unwrap()),
        expected(store, &[3, 1], LISTED)
    );
    assert_eq!(
        wire(store.history(true, 500).unwrap()),
        expected(store, &[3, 1, 2], &[])
    );
    assert_eq!(
        wire(
            store
                .history_of(true, 0, &["state", "absent", "last_error", "state"])
                .unwrap()
        ),
        expected(store, &[3], &["state", "last_error"])
    );
    assert_eq!(full(store.all_record_rows().unwrap()), oldest);
    assert_eq!(full(store.pending_records().unwrap()), oldest);
    assert_eq!(
        full(store.history_records(false, 2).unwrap()),
        expected(store, &[3, 1], &[])
    );
    let codes = store.pending_codes().unwrap();
    let first: PendingRef<'_> = codes[0].as_ref();
    assert_eq!(first.state().required().unwrap(), RecordState::WaitingReset);
    assert_eq!(
        wire(codes.into_iter().map(|row| row.into_row())),
        expected(store, &[1, 2, 3], CODES)
    );
    let listed = store.pending_listed().unwrap();
    let item: ListedRef<'_> = listed[0].as_ref();
    assert_eq!(
        item.id().required().unwrap().as_text().as_str(),
        Some(key(1).as_str())
    );
    assert_eq!(
        wire(listed.into_iter().map(|row| row.into_row())),
        expected(store, &[1, 2, 3], LISTED)
    );
    assert_eq!(
        wire(
            store
                .history_listed(false, 2)
                .unwrap()
                .into_iter()
                .map(|row| row.into_row())
        ),
        expected(store, &[3, 1], LISTED)
    );
    let ids = [2, 4, 2, 1].map(|n| InterruptionId::new(Str::new(&key(n))));
    let batch = store.read_facts(&ids, &[]).unwrap();
    let values: Vec<_> = batch
        .records()
        .map(|entry| entry.map(|v| v.as_value().clone()).unwrap_or(Value::Null))
        .collect();
    let expected: Vec<_> = [2, 4, 2, 1]
        .map(|n| Value::from(store.get(&key(n)).unwrap()))
        .into();
    assert_eq!(
        json::to_string(&Value::Array(values), &Options::wire()),
        json::to_string(&Value::Array(expected), &Options::wire())
    );
}

fn full(rows: Vec<Record>) -> String {
    wire(rows.into_iter().map(Record::into_row))
}

#[test]
fn ordinary_and_migrated_rows_keep_selection_and_column_order() {
    let (home, store, writer) = wal("ordered");
    register(&store);
    compare(&store);
    drop(writer);
    drop(store);
    car_store::downgrade::downgrade_state(&home.0, 3, &Local).unwrap();
    let mut options = car_store::Options::new(Arc::new(Local));
    options.migrate = true;
    let migrated = Store::open_with(&home.0, options).unwrap();
    assert_eq!(migrated.migrated_from, Some(3));
    assert_eq!(migrated.pragma("journal_mode").unwrap(), Value::lit("wal"));
    compare(&migrated);
}

fn checkpoint(writer: &rusqlite::Connection) -> i64 {
    writer
        .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn a_writer_commits_inside_the_filter_but_the_read_keeps_one_snapshot() {
    let (_home, store, writer) = wal("writer");
    register(&store);
    writer.busy_timeout(std::time::Duration::ZERO).unwrap();
    let old = expected(&store, &[1, 2, 3], &[]);
    let mut count = 0;
    let rows = store
        .records_where(&["waiting_reset"], None, &mut |_| {
            count += 1;
            if count == 1 {
                writer
                    .execute_batch("UPDATE interruptions SET last_error='next'")
                    .unwrap();
                assert_eq!(checkpoint(&writer), 1);
            }
            true
        })
        .unwrap();
    assert_eq!(count, 3);
    assert_eq!(wire(rows), old);
    assert_eq!(checkpoint(&writer), 0);
    assert_ne!(wire(store.pending().unwrap()), old);
}

fn refused(store: &Store, message: &str) {
    for error in [
        store.all_records().unwrap_err(),
        store.pending_of(CODES).unwrap_err(),
        store.history_of(true, 500, LISTED).unwrap_err(),
        store
            .records_in(&["waiting_reset".into()], None)
            .unwrap_err(),
        store.all_record_rows().unwrap_err(),
        store.pending_codes().unwrap_err(),
        store.pending_listed().unwrap_err(),
        store.history_listed(true, 500).unwrap_err(),
        store.pending_records().unwrap_err(),
        store.history_records(true, 500).unwrap_err(),
        store
            .filter_records(&[RecordState::WaitingReset], None, |_| true)
            .unwrap_err(),
    ] {
        assert_eq!(
            (error.class(), error.message()),
            ("StoreError", message.to_owned())
        );
    }
}

#[test]
fn typed_filter_keeps_its_snapshot_and_lends_the_returned_cells() {
    let (_home, store, writer) = wal("filter");
    register(&store);
    writer.busy_timeout(std::time::Duration::ZERO).unwrap();
    let before = expected(&store, &[2, 3], &[]);
    let mut seen = Vec::new();
    let rows = store
        .filter_records(
            &[RecordState::WaitingReset],
            Some(&HomeKey::lit("")),
            |row: RecordRef<'_>| {
                if seen.is_empty() {
                    writer
                        .execute_batch("UPDATE interruptions SET last_error='changed'")
                        .unwrap();
                    assert_eq!(checkpoint(&writer), 1);
                }
                seen.push(
                    row.id()
                        .required()
                        .unwrap()
                        .as_text()
                        .as_str()
                        .unwrap()
                        .as_ptr(),
                );
                seen.len() != 1
            },
        )
        .unwrap();
    assert_eq!(checkpoint(&writer), 0);
    assert_eq!(seen.len(), 3);
    for (row, address) in rows.iter().zip(&seen[1..]) {
        assert_eq!(
            row.as_ref()
                .id()
                .required()
                .unwrap()
                .as_text()
                .as_str()
                .unwrap()
                .as_ptr(),
            *address
        );
    }
    assert_eq!(full(rows), before);
}

#[test]
fn hidden_terminal_and_odd_rows_keep_their_filters() {
    let (_home, store, writer) = wal("filters");
    register(&store);
    writer.execute_batch("UPDATE interruptions SET outcome_at=20,attempt_count=9223372036854775807,gate_eval='{}';
        UPDATE interruptions SET history_hidden_at=30 WHERE ordinal=1;
        UPDATE interruptions SET state='failed',outcome_at=40 WHERE ordinal=2").unwrap();
    assert_eq!(
        full(store.pending_records().unwrap()),
        expected(&store, &[1, 3], &[])
    );
    assert_eq!(
        wire(
            store
                .history_listed(false, 500)
                .unwrap()
                .into_iter()
                .map(|r| r.into_row())
        ),
        expected(&store, &[3, 2], LISTED)
    );
    assert_eq!(
        full(store.history_records(true, 0).unwrap()),
        expected(&store, &[3], &[])
    );
    assert_eq!(
        wire(store.recent_outcomes().unwrap()),
        expected(&store, &[2, 3], &[])
    );
    assert_eq!(
        full(store.recent_outcome_records().unwrap()),
        expected(&store, &[2, 3], &[])
    );
    let rows = store
        .filter_records(
            &[RecordState::WaitingReset],
            Some(&HomeKey::lit("other")),
            |_| true,
        )
        .unwrap();
    assert!(rows.is_empty());
}

#[test]
fn followed_records_keep_receipts_and_include_the_deadline() {
    let (_home, store, writer) = wal("deadline");
    register(&store);
    writer
        .execute_batch(
            "UPDATE interruptions SET state='submission_unknown',submitted_at=100;
         UPDATE interruptions SET submitted_at=99 WHERE ordinal IN (2,3);
         UPDATE interruptions SET queue_id='0a1b2c3d-0001-7000-8000-000000000001' WHERE ordinal=3;",
        )
        .unwrap();
    let states = [
        RecordState::SubmissionUnknown,
        RecordState::SubmissionUnknown,
    ];
    assert_eq!(
        full(store.records_with(&states, None).unwrap()),
        expected(&store, &[1, 2, 3], &[])
    );
    let followed = store
        .records_at(&states, None, Some((110.0, 10.0)))
        .unwrap();
    assert_eq!(full(followed), expected(&store, &[1, 3], &[]));
    let bad_home = HomeKey::new(Str::from_code_points([0xd800]).unwrap());
    assert!(
        store
            .filter_records(&[], Some(&bad_home), |_| panic!())
            .unwrap()
            .is_empty()
    );
    let err = store
        .filter_records(&states, Some(&bad_home), |_| panic!())
        .unwrap_err();
    assert_eq!(
        (err.class(), err.message()),
        ("StoreError", "Invalid home_key".to_owned())
    );
}

#[test]
fn damaged_keys_fall_back_and_a_later_decode_failure_still_wins() {
    let (_home, store, writer) = wal("bad-keys");
    register(&store);
    writer
        .execute_batch(
            "PRAGMA ignore_check_constraints=ON;
        UPDATE interruptions SET interruption_id=x'01' WHERE ordinal=1",
        )
        .unwrap();
    refused(&store, "Invalid interruption_id");
    writer
        .execute_batch("UPDATE interruptions SET task_print=CAST(x'ff' AS TEXT) WHERE ordinal=3")
        .unwrap();
    refused(&store, "State transaction failed");
    assert_eq!(checkpoint(&writer), 0);
}

#[test]
fn malformed_unselected_columns_still_fail_and_scalar_retry_is_independent() {
    let (_home, store, writer) = wal("retry");
    register(&store);
    writer
        .execute_batch("UPDATE interruptions SET task_print=x'00' WHERE ordinal=2")
        .unwrap();
    refused(&store, "Invalid task_print");
    let ids = [1, 2].map(|n| InterruptionId::new(Str::new(&key(n))));
    let error = store.read_facts(&ids, &[]).unwrap_err();
    assert_eq!(
        (error.class(), error.message()),
        ("StoreError", "Invalid task_print".to_owned())
    );
    assert!(store.record(&ids[0]).unwrap().is_some());
    assert_eq!(checkpoint(&writer), 0);
}
