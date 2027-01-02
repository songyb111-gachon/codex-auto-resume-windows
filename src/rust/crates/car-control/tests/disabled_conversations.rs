mod twin_common;
use car_control::bridge::Command;
use car_control::commands::run;
use car_machine::json::{Map, Value};

const ID: &str = "0a1b2c3d-0001-7000-8000-000000000001";
fn dashboard(control: &car_control::Control, page: bool) -> Map {
    let mut payload = Map::new();
    if page {
        payload.insert("off_conversations".into(), true.into());
    }
    run(control, Command::Dashboard, &payload)
        .unwrap()
        .into_value()
        .into_object()
        .unwrap()
}
#[test]
fn unreadable_is_unknown_and_an_empty_readable_history_is_decisive() {
    let made = twin_common::made("disabled-history");
    let control = &made.control;
    let _ = dashboard(control, false);
    control
        .set_thread_enabled(&ID.into(), false, "gui")
        .unwrap();
    let file = made.folder.join("codex/state_5.sqlite");
    std::fs::write(&file, b"unreadable").unwrap();
    let ordinary = dashboard(control, false);
    assert!(!ordinary.contains_key("off_conversations"));
    let mut page = dashboard(control, true);
    assert!(
        matches!(page.shift_remove("off_conversations"),Some(Value::Array(ref rows)) if rows.len()==1)
    );
    assert_eq!(page, ordinary);
    assert_eq!(page["pending"], Value::Array(vec![]));
    std::fs::write(&file, b"").unwrap();
    rusqlite::Connection::open(file).unwrap().execute_batch("CREATE TABLE threads(id TEXT PRIMARY KEY,name TEXT, rollout_path,source,thread_source,archived,history_mode)").unwrap();
    assert_eq!(
        dashboard(control, true)["off_conversations"],
        Value::Array(vec![])
    );
}

#[test]
fn a_second_home_and_a_live_heartbeat_name_the_stop_but_only_on_pending() {
    use car_control::{
        disabled::stop_key,
        mcp::{server::Server, tools::object},
    };
    use car_machine::json::{Options, from_str, to_string};
    use car_store::watcher::Beat;
    let made = twin_common::made("disabled-homes");
    let control = &made.control;
    let other = made.folder.join("other");
    std::fs::create_dir(&other).unwrap();
    for home in [made.folder.join("codex"), other.clone()] {
        let db = rusqlite::Connection::open(home.join("state_5.sqlite")).unwrap();
        db.execute_batch("CREATE TABLE threads(id TEXT PRIMARY KEY,name TEXT, rollout_path,source,thread_source,archived,history_mode)").unwrap();
        if home == other {
            db.execute("INSERT INTO threads(id,name) VALUES(?1,'Example')", [ID])
                .unwrap();
        }
    }
    let path = other.to_str().unwrap();
    let entry = object([("path", path.into()), ("alias", "Other".into())]);
    control
        .update_settings(&object([("codex_homes", Value::Array(vec![entry]))]))
        .unwrap();
    let _ = dashboard(control, false);
    control
        .set_thread_enabled(&ID.into(), false, "gui")
        .unwrap();
    let store = control.open_current().unwrap();
    *made.host.running.lock().unwrap() = Some(true);
    let started = Value::Float(1789999000.);
    let beat = Beat {
        pid: 4242,
        session_id: "fixture".into(),
        started_at: started.clone(),
        ok: true,
        engine_state: "unknown".into(),
        code_version: "0.6.30".into(),
        usage: None,
        awake_since: Value::Null,
        memory_peak: Value::Null,
        sign_in: Value::Null,
        booted_at: Value::Null,
        homes: Value::Null,
    };
    store.heartbeat(1790000000., &beat).unwrap();
    let key = car_policy::settings::homes::key(&*control.host.os(), &path.into()).unwrap();
    let stop = stop_key(&key, ID);
    let note = object([
        ("format", "codex-auto-resume/selfcheck/1".into()),
        ("started_at", started),
        (
            "disabled_stops",
            object([(
                stop.as_str(),
                Value::Array(vec!["usage_limit".into(), Value::Float(1789999900.)]),
            )]),
        ),
    ]);
    let file = &control.paths.self_check_file;
    std::fs::create_dir_all(std::path::Path::new(file).parent().unwrap()).unwrap();
    std::fs::write(file, to_string(&note, &Options::wire()).unwrap()).unwrap();
    let page = dashboard(control, true);
    let Value::Array(rows) = &page["off_conversations"] else {
        panic!()
    };
    assert_eq!(rows.len(), 1);
    let Value::Object(row) = &rows[0] else {
        panic!()
    };
    assert_eq!(row["home"], Value::from("Other"));
    assert_eq!(row["name"], Value::from("Example"));
    assert_eq!(
        row.get("category"),
        Some(&Value::from("usage_limit")),
        "{page:?}"
    );
    let Value::Object(status) = &page["status"] else {
        panic!()
    };
    assert_eq!(status["pending"], Value::from(0));
    assert!(!format!("{status:?}").contains("disabled_stops"));
    assert!(control.look(&store).unwrap().pending.is_empty());
    assert!(store.pending().unwrap().is_empty());
    assert!(control.list_pending(false, None).unwrap().is_empty());
    let look = control.look(&store).unwrap();
    assert!(
        control
            .pending_with(&store, &look, None)
            .unwrap()
            .is_empty()
    );
    let rows = Value::Array(
        store
            .pending()
            .unwrap()
            .into_iter()
            .map(Value::Object)
            .collect(),
    );
    let published = car_policy::settings::statusfile::content(
        &1790000000_f64.into(),
        &"0.6.30".into(),
        &true.into(),
        &true.into(),
        &false.into(),
        &"unknown".into(),
        &rows,
        &Value::Null,
    )
    .unwrap()
    .into_object()
    .unwrap();
    assert_eq!(published["pending"], 0.into());
    assert!(!format!("{published:?}").contains(ID));
    made.host
        .allow_power
        .store(true, std::sync::atomic::Ordering::Relaxed);
    let choice = from_str(
        r#"{"action":"shut_down","after":"all_recovered","repeat":"once","grace_minutes":5}"#,
    )
    .unwrap();
    control
        .arm_power_action(&choice, "dashboard", false)
        .unwrap();
    let (_, power) = control.read_power_action().unwrap();
    let Value::Object(doc) = &power else { panic!() };
    let Value::Object(armed) = &doc["armed"] else {
        panic!()
    };
    assert_eq!(armed["carried"], Value::Array(vec![]));
    let request=from_str(r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"list_pending","arguments":{}}}"#).unwrap().into_object().unwrap();
    let answer = Server::new(control).handle(&request).unwrap();
    let wire = to_string(&answer, &Options::wire()).unwrap();
    assert!(
        wire.contains("0 recoveries listed") && !wire.contains(ID),
        "{wire}"
    );
    store
        .heartbeat(
            1790000000.,
            &Beat {
                started_at: Value::Float(1789999999.),
                ..beat
            },
        )
        .unwrap();
    let reread = dashboard(control, true);
    assert!(!format!("{:?}", reread["off_conversations"]).contains("usage_limit"));
    control.set_thread_enabled(&ID.into(), true, "gui").unwrap();
    assert_eq!(
        dashboard(control, true)["off_conversations"],
        Value::Array(vec![])
    );
}

fn detection(key: char, thread: &str) -> Map {
    let mut map = Map::new();
    let mut put = |name: &str, value: Value| {
        map.insert(car_machine::json::Str::new(name), value);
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

#[test]
fn switching_off_preserves_the_waiting_row_without_adding_another() {
    let made = twin_common::made("disabled-waiting");
    let control = &made.control;
    let _ = dashboard(control, false);
    let store = control.open_current().unwrap();
    store
        .register(&detection('a', ID), 100., &Default::default())
        .unwrap();
    control
        .set_interruption_recovery(&"a".repeat(64).into(), &ID.into(), false, "gui")
        .unwrap();
    let page = dashboard(control, true);
    let Value::Array(pending) = &page["pending"] else {
        panic!()
    };
    assert_eq!(pending.len(), 1);
    let Value::Object(row) = &pending[0] else {
        panic!()
    };
    assert_eq!(row["thread_enabled"], false.into());
    assert_eq!(page["off_conversations"], Value::Array(vec![]));
    control.cancel_thread(&ID.into(), "gui").unwrap();
    let page = dashboard(control, true);
    assert_eq!(page["pending"], Value::Array(vec![]));
    assert!(matches!(&page["off_conversations"],Value::Array(rows) if rows.len()==1));
}
