use super::*;
use car_engine::Store as _;
use car_machine::json::NULL;
use car_scheduler::Store as _;
use car_store::records::Register;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

const NOW: f64 = 1_700_000_100.0;
const THREAD: &str = "0a1b2c3d-0001-7000-8000-000000000001";

struct Home(PathBuf);
impl Home {
    fn new(label: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("car-v0629-r6-{label}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Home {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

struct Links;
impl car_store::session::Links for Links {
    fn is_symlink(&self, path: &Path) -> bool {
        path.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.len() == 64 && name.bytes().all(|b| b == b'd'))
    }
}

#[test]
fn typed_store_calls_keep_the_complete_refusal() {
    let home = Home::new("diagnostic");
    let mut store = Store::open(&home.0, Arc::new(Links)).unwrap();
    store.close();
    let store = EngineStore(Rc::new(store), None);
    let id = "a".repeat(64);
    let key = InterruptionId::new(id.as_str().into());
    let states = [RecordState::WaitingReset];
    let expected = Fault::of("StoreError", "Store is closed");
    for fault in [
        store.record(&key).unwrap_err(),
        store.records_with(&states, None).unwrap_err(),
        store
            .followed_records(&states, None, &|| (NOW, 1.0))
            .unwrap_err(),
        store.bind_home("", &id).unwrap_err(),
        store.owns_record(&id, &id).unwrap_err(),
        store.retried_at(&id, NOW).unwrap_err(),
    ] {
        assert_eq!(fault, expected);
    }
    assert_eq!(
        store.usage_left(&id, &Value::Null, f64::NAN, None),
        Err(Fault::of("StoreError", "Invalid now"))
    );
    assert_eq!(store.get(&id), Err("StoreError"));
}

#[test]
fn a_failed_retry_lookup_is_never_a_click() {
    let home = Home::new("retry");
    let mut store = Store::open(&home.0, Arc::new(Links)).unwrap();
    store.close();
    let answer = EngineStore(Rc::new(store), None).retried_at(&"a".repeat(64), NOW);
    assert_eq!(answer.unwrap_err().class(), "StoreError");
}

#[test]
fn record_and_settings_reads_match_scalars_and_see_changes() {
    let home = Home::new("facts");
    let store = EngineStore(
        Rc::new(Store::open(&home.0, Arc::new(Links)).unwrap()),
        None,
    );
    let id = "a".repeat(64);
    let key = InterruptionId::new(id.as_str().into());
    let detection = car_engine::py::row(vec![
        ("thread_id", Value::from(THREAD)),
        (
            "turn_id",
            Value::from("0a1b2c3d-0002-7000-8000-000000000001"),
        ),
        ("completed_at", Value::Float(110.0)),
        ("started_at", Value::Float(105.0)),
        ("ordinal", Value::from(1_i64)),
        ("interruption_id", Value::from(id.as_str())),
        ("reset_at", Value::Null),
        ("limit_type", Value::from("x")),
        ("uncertain", Value::Bool(false)),
        ("category", Value::from("server_5xx")),
    ]);
    store.0.set_enabled(true, NOW).unwrap();
    let state = RecordState::WaitingReset;
    assert!(
        store
            .0
            .register(&detection, NOW, &Register::new(state))
            .unwrap()
    );
    let record = store.record(&key).unwrap().unwrap();
    assert_eq!(record.to_row(), &store.get(&id).unwrap().unwrap());
    let rows = store
        .records_with(&[state], Some(&HomeKey::lit("")))
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].to_row(), record.to_row());
    let mut seen = Vec::new();
    let selected = store.select_records(&[state, state], Some(&HomeKey::lit("")), &mut |r| {
        seen.push(r.to_row().clone());
        false
    });
    assert_eq!(selected, Ok(Vec::new()));
    assert_eq!(seen, [record.into_row()]);
    assert!(store.record_facts("invalid", THREAD).is_none());
    assert!(store.record_facts(&id, "invalid").is_none());
    for enabled in [true, false] {
        if !enabled {
            store
                .0
                .set_thread_enabled(THREAD, false, "gui", Some(NOW))
                .unwrap();
            store.0.set_enabled(false, NOW + 1.0).unwrap();
        }
        let session = store.session().unwrap();
        let settings = store.settings().unwrap();
        let typed = store.try_session().unwrap();
        assert!(typed.as_row().iter().eq(settings.iter()));
        assert!(
            store
                .session_settings()
                .unwrap()
                .into_row()
                .iter()
                .eq(settings.iter())
        );
        assert_eq!(store.try_thread_enabled(THREAD), Ok(enabled));
        assert_eq!(session.enabled, enabled);
        assert_eq!(settings["enabled"], Value::Bool(session.enabled));
        assert_eq!(settings["observe_only"], Value::Bool(session.observe_only));
        assert_eq!(settings["armed_at"], session.armed_at);
        assert_eq!(settings["poll_seconds"], session.poll_seconds);
        for candidate in [&id, &"b".repeat(64)] {
            let facts = store.record_facts(candidate, THREAD).unwrap().unwrap();
            let snapshot = store.try_record_facts(candidate, THREAD).unwrap().unwrap();
            assert_eq!(snapshot.map(Record::into_row), facts);
            assert_eq!(facts.thread_enabled, enabled);
            assert_eq!(facts.thread_enabled, store.thread_enabled(THREAD).unwrap());
            assert_eq!(facts.record, store.get(candidate).unwrap());
            assert_eq!(facts.record.is_some(), candidate == &id);
        }
    }
}

mod engine_store;
mod guards;
mod selection;

#[test]
fn one_request_preserves_exact_spelling_links_and_unreadable_times() {
    let home = Home::new("requests");
    let store = EngineStore(
        Rc::new(Store::open(&home.0, Arc::new(Links)).unwrap()),
        None,
    );
    let folder = home.0.join("usage-checks");
    let id = "a".repeat(64);
    assert!(store.0.ask_usage_check(&id, NOW, "retry").unwrap());
    fs::create_dir(folder.join("c".repeat(64))).unwrap();
    fs::write(folder.join("d".repeat(64)), "10").unwrap();
    fs::write(folder.join("E".repeat(64)), "12").unwrap();
    let map = store.usage_checks_asked(NOW).unwrap();
    assert!(
        store
            .try_usage_checks_asked(NOW)
            .unwrap()
            .0
            .iter()
            .eq(map.iter())
    );
    for (digit, expected) in [
        ("a", Value::Float(NOW)),
        ("b", Value::Null),
        ("c", Value::Float(0.0)),
        ("d", Value::Null),
        ("e", Value::Null),
    ] {
        let key = digit.repeat(64);
        assert_eq!(store.try_get_usage_request(&key, NOW).unwrap(), expected);
        assert_eq!(store.usage_check_asked(&key, NOW).unwrap(), expected);
        assert_eq!(map.get(key.as_str()).unwrap_or(&NULL), &expected);
    }
    fs::write(folder.join(&id), "14.5 rescan").unwrap();
    assert_eq!(
        store.try_get_usage_request(&id, NOW),
        Ok(Value::Float(14.5))
    );
    assert_eq!(store.usage_check_asked(&id, NOW), Ok(Value::Float(14.5)));
}
