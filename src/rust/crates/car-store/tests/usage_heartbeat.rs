use car_machine::json::{Options, Value, from_str, to_string};
use car_store::{Store, session::Links, watcher::Beat};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const INPUT: &str = r#"[{"reset_at":1,"window":"primary","bucket":"codex","window_minutes":300,"used_percent":-0.0},{"bucket":"other","window":"secondary","used_percent":10,"window_minutes":null,"reset_at":null}]"#;
const STORED: &str = r#"[{"bucket":"codex","window":"primary","used_percent":-0.0,"window_minutes":300,"reset_at":1},{"bucket":"other","window":"secondary","used_percent":10,"window_minutes":null,"reset_at":null}]"#;

struct Home(PathBuf);
impl Drop for Home {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

struct Plain;
impl Links for Plain {
    fn is_symlink(&self, _: &Path) -> bool {
        false
    }
}

fn beat(at: Value, windows: Value) -> Beat {
    Beat {
        pid: 1,
        session_id: "session".into(),
        started_at: Value::from(100),
        ok: true,
        engine_state: "verified".into(),
        code_version: "v".into(),
        usage: Some((at, windows)),
        awake_since: Value::Null,
        memory_peak: Value::Null,
        sign_in: Value::Null,
        booted_at: Value::Null,
        homes: Value::Null,
    }
}

fn compact(value: &Value) -> String {
    to_string(value, &Options::new().separators(",", ":")).unwrap()
}

#[test]
fn decoding_checks_windows_first_then_projects_any_finite_time_as_a_float() {
    use car_store::watcher::heartbeat_usage;
    let mut output = Value::Null;
    for (at, expected) in [("201", "201.0"), ("-1.0", "-1.0"), ("201.5", "201.5")] {
        let reading = heartbeat_usage(&Value::from(INPUT), &from_str(at).unwrap(), &mut output)
            .unwrap()
            .unwrap();
        assert_eq!(
            compact(reading.as_value()),
            format!(r#"{{"read_at":{expected},"windows":{STORED}}}"#)
        );
    }
    let huge = INPUT.replace("-0.0", &"9".repeat(400));
    let fault = heartbeat_usage(&Value::from(huge), &Value::Null, &mut output).unwrap_err();
    assert_eq!(fault.class(), "OverflowError");
    assert!(
        heartbeat_usage(&Value::from(INPUT), &Value::Bool(true), &mut output)
            .unwrap()
            .is_none()
    );
    assert_eq!(output, Value::Null);
}

#[test]
fn actual_heartbeat_keeps_compact_bytes_and_previous_good_reading() {
    let folder = std::env::temp_dir().join(format!("usage-heartbeat-{}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    let home = Home(folder);
    let store = Store::open(&home.0, Arc::new(Plain)).unwrap();
    let at = Value::from(101);
    store
        .heartbeat(102.0, &beat(at, from_str(INPUT).unwrap()))
        .unwrap();
    let db = Connection::open(home.0.join("state.sqlite")).unwrap();
    let expected = format!(r#"{{"read_at":101.0,"windows":{STORED}}}"#);
    let mut output = Value::Null;
    let typed =
        car_store::watcher::heartbeat_usage(&Value::from(STORED), &Value::from(101), &mut output)
            .unwrap()
            .unwrap();
    assert_eq!(compact(typed.as_value()), expected);
    assert_eq!(typed.read_at(), 101.0);
    assert_eq!(typed.windows().windows().len(), 2);
    assert!(std::ptr::eq(typed.as_value(), &output));
    let verify = || {
        let row: (String, String, String) = db
            .query_row(
                "SELECT typeof(usage_at),typeof(usage),usage FROM watcher_status",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(row, ("real".into(), "text".into(), STORED.into()));
        assert_eq!(
            compact(&store.watcher_status().unwrap().unwrap()["usage"]),
            expected
        );
    };
    verify();
    let huge = from_str(&"9".repeat(400)).unwrap();
    for bad in [
        beat(
            Value::from(102),
            from_str(&INPUT.replace("300", "100801")).unwrap(),
        ),
        beat(
            Value::from(102),
            from_str(&INPUT.replace(r#""bucket""#, r#""account":0,"bucket""#)).unwrap(),
        ),
        beat(Value::from(-1), from_str(INPUT).unwrap()),
        beat(huge.clone(), Value::Array(vec![])),
    ] {
        store.heartbeat(103.0, &bad).unwrap();
        verify();
    }
    let error = store
        .heartbeat(104.0, &beat(huge, from_str(INPUT).unwrap()))
        .unwrap_err();
    assert_eq!(error.class(), "OverflowError");
    verify();
    for bad in [STORED.replace("300", "300.0"), format!("{STORED:<2049}")] {
        db.execute("UPDATE watcher_status SET usage=?", [bad])
            .unwrap();
        assert_eq!(
            store.watcher_status().unwrap().unwrap()["usage"],
            Value::Null
        );
    }
}
