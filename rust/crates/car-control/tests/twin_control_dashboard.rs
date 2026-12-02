//! Rust twin of tests/test_control.py BridgeTests `test_a_dashboard_part_that_fails_costs_only_that_part` (seat amend,
//! tests/tag_amendments.json class W-d; DECISIONS.md "Two owner answers", 2026-12-01). The tag test makes `Store.history`
//! raise a StoreError whose text is the home's path, a Python patch no Rust store can see. Here a part fails for a stored
//! reason instead: a finished record the store refuses (its thread id is the home's path), which the history and the week
//! read and the pending list does not. The behaviour held is the tag's: the Overview still answers, ok, with the status
//! and every part that could be read; each failed part is `<part>_error` with the generic words, and no path anywhere.

mod twin_common;

use car_control::bridge::GENERIC_ERROR;
use car_control::commands::run;
use car_machine::json::{Map, Str, Value};
use car_store::records::Register;
use car_store::session::Store;

const THREAD: &str = "0a1b2c3d-0001-7000-8000-000000000001";
const OTHER: &str = "0a1b2c3d-0003-7000-8000-000000000003";

fn detection(key: char, thread: &str) -> Map {
    let mut map = Map::new();
    let mut put = |name: &str, value: Value| {
        map.insert(Str::new(name), value);
    };
    put("thread_id", Value::from(thread));
    put(
        "turn_id",
        Value::from("0a1b2c3d-0002-7000-8000-000000000002"),
    );
    put("completed_at", Value::Float(110.0));
    put("started_at", Value::Float(105.0));
    put("ordinal", Value::from(2));
    put("interruption_id", Value::from(key.to_string().repeat(64)));
    put("reset_at", Value::Float(150.0));
    put("limit_type", Value::from("codex.primary"));
    put("uncertain", Value::Bool(false));
    put("category", Value::from("usage_limit"));
    map
}

fn keyed(key: char) -> Map {
    let mut map = Map::new();
    map.insert(
        Str::new("interruption_id"),
        Value::from(key.to_string().repeat(64)),
    );
    map
}

#[test]
fn a_dashboard_part_that_fails_costs_only_that_part() {
    let made = twin_common::made("dashboard");
    let control = &made.control;
    let home = control.paths.home.clone();
    run(control, "status", &Map::new()).expect("a status opens the state");
    let state = std::path::PathBuf::from(&control.paths.state_dir);
    {
        let store = Store::open(&state, control.host.links()).expect("the state");
        store
            .register(&detection('a', THREAD), 100.0, &Register::default())
            .unwrap();
        store
            .register(&detection('b', OTHER), 100.0, &Register::default())
            .unwrap();
    }
    run(control, "cancel", &keyed('b')).expect("the second record is cancelled");
    let database = rusqlite::Connection::open(state.join("state.sqlite")).unwrap();
    database
        .execute(
            "UPDATE interruptions SET thread_id = ?1 WHERE thread_id = ?2",
            (home.as_str(), OTHER),
        )
        .unwrap();
    drop(database);

    let Some(Value::Object(reply)) =
        run(control, "dashboard", &Map::new()).expect("the Overview answers")
    else {
        panic!("an object")
    };
    assert_eq!(reply.get("ok"), Some(&Value::Bool(true)));
    assert!(
        matches!(reply.get("status"), Some(Value::Object(_))),
        "the status stays"
    );
    let Some(Value::Array(pending)) = reply.get("pending") else {
        panic!("the pending part stays: {reply:?}")
    };
    assert_eq!(pending.len(), 1);
    assert!(!reply.contains_key("history"));
    assert_eq!(
        reply.get("history_error"),
        Some(&Value::from(GENERIC_ERROR))
    );
    assert!(
        !format!("{reply:?}").contains(home.as_str()),
        "no path in the Overview"
    );
}
