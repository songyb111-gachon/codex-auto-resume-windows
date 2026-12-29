#[path = "store/wal.rs"]
mod wal;

use car_machine::json::{self, Options, Str, Value};
use car_store::{Row, policy::SessionSwitch, session::SettingsFacts};
use wal::wal;

fn wire(row: Row) -> String {
    json::to_string(&Value::Object(row), &Options::wire()).unwrap()
}

#[test]
fn switches_recheck_the_current_session_and_preserve_the_arming_time() {
    let (_home, store, writer) = wal("switch");
    assert_eq!(
        wire(store.settings().unwrap()),
        r#"{"enabled": false, "armed_at": 0.0, "poll_seconds": 30, "observe_only": false}"#
    );
    assert_eq!(store.start_if_enabled(|| 1).unwrap(), None);
    store.set_enabled(true, 101.25).unwrap();
    store.set_enabled(true, 111.0).unwrap();
    assert!(store.set_observe_only(true).unwrap());
    assert!(!store.set_observe_only(true).unwrap());
    assert_eq!(store.start_if_enabled(|| 1).unwrap(), Some(1));
    let session = store.session_settings().unwrap();
    assert_eq!(
        wire(SettingsFacts::from(session).into_row()),
        wire(store.settings().unwrap())
    );
    assert_eq!(
        wire(store.settings().unwrap()),
        r#"{"enabled": true, "armed_at": 101.25, "poll_seconds": 30, "observe_only": true}"#
    );
    writer
        .execute_batch("UPDATE settings SET enabled=0, poll_seconds=45")
        .unwrap();
    assert_eq!(store.start_if_enabled(|| 2).unwrap(), None);
    assert!(store.set_observe_only(false).unwrap());
    store.set_enabled(true, 123.5).unwrap();
    assert_eq!(
        wire(store.settings().unwrap()),
        r#"{"enabled": true, "armed_at": 123.5, "poll_seconds": 45, "observe_only": false}"#
    );
}

#[test]
fn old_columns_and_the_first_refusal_keep_their_answers() {
    let (_home, store, writer) = wal("damaged");
    writer
        .execute_batch(
            "ALTER TABLE settings RENAME TO saved_settings;
        CREATE TABLE settings AS SELECT 1 singleton,1 enabled,10 armed_at,137 poll_seconds",
        )
        .unwrap();
    let expected =
        r#"{"enabled": true, "armed_at": 10, "poll_seconds": 137, "observe_only": false}"#;
    assert_eq!(wire(store.settings().unwrap()), expected);
    assert_eq!(wire(store.settings_facts().unwrap().into_row()), expected);
    assert_eq!(
        wire(SettingsFacts::from(store.session_settings().unwrap()).into_row()),
        expected
    );
    writer
        .execute_batch("ALTER TABLE settings ADD COLUMN observe_only")
        .unwrap();
    for (change, message) in [
        ("enabled=1", "Invalid observe_only"),
        ("poll_seconds=4", "Invalid settings"),
        ("poll_seconds=1.0", "Invalid poll_seconds"),
        ("armed_at=x'00'", "Invalid armed_at"),
        ("enabled='true'", "Invalid enabled"),
        ("singleton=0", "Invalid settings"),
    ] {
        writer
            .execute_batch(&format!("UPDATE settings SET {change}"))
            .unwrap();
        for err in [
            store.settings().unwrap_err(),
            store.settings_facts().unwrap_err(),
            store.session_settings().unwrap_err(),
            store.start_if_enabled(|| ()).unwrap_err(),
            store.set_enabled(false, 150.0).unwrap_err(),
            store.set_observe_only(true).unwrap_err(),
        ] {
            assert_eq!(
                (err.class(), err.message()),
                ("StoreError", message.to_owned()),
                "{change}"
            );
        }
    }
}

fn switches() -> impl Iterator<Item = (Row, bool, bool)> {
    [
        (None, false, false),
        (Some("0"), false, false),
        (Some("1"), true, false),
        (Some(r#""true""#), true, false),
        (Some(r#""""#), false, false),
        (Some("null"), false, false),
        (Some("1.0"), true, false),
        (Some("{}"), false, false),
        (Some(r#"{"x":0}"#), true, false),
        (Some("true"), true, true),
        (Some("false"), false, false),
        (Some(r#"{"\u0000bytes":""}"#), false, false),
        (Some(r#"{"\u0000bytes":"00"}"#), true, false),
    ]
    .into_iter()
    .map(|(input, coerced, literal)| {
        let mut row = Row::new();
        if let Some(s) = input {
            for name in ["enabled", "observe_only"] {
                row.insert(Str::lit(name), json::from_str(s).unwrap());
            }
        }
        (row, coerced, literal)
    })
}

#[test]
fn coercion_accepts_nonzero_and_nonempty_cells() {
    for (row, expected, _) in switches() {
        for switch in [SessionSwitch::Enabled, SessionSwitch::ObserveOnly] {
            assert_eq!(switch.coerced(&row), expected, "{row:?}");
        }
    }
}

#[test]
fn literal_permission_requires_the_boolean_itself() {
    for (row, _, expected) in switches() {
        for switch in [SessionSwitch::Enabled, SessionSwitch::ObserveOnly] {
            assert_eq!(switch.literal_true(&row), expected, "{row:?}");
        }
    }
}

#[test]
fn switch_reads_do_not_confuse_the_two_columns() {
    let row = json::from_str(r#"{"enabled":true,"observe_only":0}"#)
        .unwrap()
        .into_object()
        .unwrap();
    assert!(SessionSwitch::Enabled.coerced(&row) && SessionSwitch::Enabled.literal_true(&row));
    assert!(
        !SessionSwitch::ObserveOnly.coerced(&row) && !SessionSwitch::ObserveOnly.literal_true(&row)
    );
}
