mod r7_tick;

macro_rules! case {
    ($test:ident,$build:expr,$tick:expr,$code:expr,$line:literal) => {
        #[test]
        fn $test() {
            r7_tick::check(stringify!($test), $build, $tick, |code, log, _| {
                assert_eq!(code, $code, "{log}");
                assert!(log.contains($line), "{log}");
                if $build == Some("Unreadable") {
                    assert!(!log.contains("failed (Unreadable)"), "{log}");
                }
            });
        }
    };
}
case!(
    newer_state,
    Some("StateFromNewerVersion"),
    None,
    4,
    "schema_newer_than_watcher"
);
case!(
    newer_record,
    None,
    Some("RecordSchemaMismatch"),
    4,
    "schema_newer_than_watcher"
);
case!(
    unread_before_engine,
    Some("Unreadable"),
    None,
    0,
    "watcher stopped"
);
case!(
    unread_with_engine,
    None,
    Some("Unreadable"),
    0,
    "tick failed (Unreadable)"
);
case!(
    store_before_engine,
    Some("StoreError"),
    None,
    0,
    "tick failed (StoreError)"
);
case!(
    upgrade_before_engine,
    Some("UpgradePending"),
    None,
    0,
    "tick failed (UpgradePending)"
);
case!(
    other_before_engine,
    Some("OSError"),
    None,
    0,
    "initialising Codex adapter failed (OSError)"
);
case!(
    other_with_engine,
    None,
    Some("OSError"),
    0,
    "tick failed (OSError)"
);

/// The store is open and validated before a concurrent writer changes a row.
/// Neither the tick nor its poll reader may interpret a malformed flag as consent.
#[test]
fn odd_settings_refuse_the_tick_and_keep_the_poll_fallback() {
    use car_store::session::{Store, connect};
    use car_watcher::watchloop::{World, poll_interval};
    fn corrupt(store: &Store) {
        connect(&store.path).unwrap().execute_batch(
            "PRAGMA ignore_check_constraints=ON; UPDATE settings SET enabled=2, armed_at=10, poll_seconds=137;"
        ).unwrap();
    }
    const POLL: &str = "poll interval read failed (StoreError); no submission was made";
    r7_tick::check_with(
        "odd_settings_refuse_the_tick_and_keep_the_poll_fallback",
        None,
        None,
        |app| {
            let (store, _) = app.open_store().unwrap();
            corrupt(&store);
            assert_eq!(poll_interval(app, &store, None), 30);
            assert_eq!(poll_interval(app, &store, Some(17)), 17);
            let log = std::fs::read_to_string(&app.paths.log_file).unwrap();
            assert_eq!(log.matches(POLL).count(), 1, "{log}");
            connect(&store.path)
                .unwrap()
                .execute_batch("UPDATE settings SET enabled=1;")
                .unwrap();
            assert_eq!(poll_interval(app, &store, None), 137);
        },
        corrupt,
        |code, log, _| {
            assert_eq!(code, 0, "{log}");
            assert_eq!(log.matches(POLL).count(), 2, "{log}");
            assert!(
                log.contains("tick failed (StoreError); no submission was made"),
                "{log}"
            );
            assert!(!log.contains("auto-resume is "), "{log}");
        },
    );
}

#[test]
fn malformed_settings_never_supply_a_poll_or_consent() {
    use car_store::session::connect;
    use car_watcher::watchloop::{World, poll_interval};
    r7_tick::check_with(
        "malformed_settings_never_supply_a_poll_or_consent",
        None,
        None,
        |app| {
            let (store, _) = app.open_store().unwrap();
            let db = connect(&store.path).unwrap();
            // Only the scratch table has unconstrained columns. Exercise malformed and older schemas
            // against the already-open watcher connection, then put its original schema back.
            db.execute_batch("ALTER TABLE settings RENAME TO saved_settings;")
                .unwrap();
            for change in [
                "DELETE FROM settings",
                "UPDATE settings SET enabled=NULL",
                "UPDATE settings SET enabled='yes'",
                "UPDATE settings SET enabled=-1",
                "UPDATE settings SET poll_seconds=NULL",
                "UPDATE settings SET poll_seconds='bad'",
                "UPDATE settings SET poll_seconds=4",
                "UPDATE settings SET poll_seconds=3601",
                "UPDATE settings SET armed_at=NULL",
                "UPDATE settings SET armed_at='bad'",
                "UPDATE settings SET armed_at=0",
                "UPDATE settings SET armed_at=253402300800",
                "UPDATE settings SET observe_only=NULL",
                "UPDATE settings SET observe_only='bad'",
                "UPDATE settings SET observe_only=2",
                "ALTER TABLE settings DROP COLUMN enabled",
                "ALTER TABLE settings DROP COLUMN poll_seconds",
                "ALTER TABLE settings DROP COLUMN armed_at",
            ] {
                db.execute_batch("CREATE TABLE settings AS SELECT 1 singleton,1 enabled,10 armed_at,137 poll_seconds,0 observe_only;").unwrap();
                db.execute_batch(change).unwrap();
                assert!(store.settings_facts().is_err(), "{change}");
                assert_eq!(poll_interval(app, &store, None), 30, "{change}");
                db.execute_batch("DROP TABLE settings").unwrap();
            }
            db.execute_batch("CREATE TABLE settings AS SELECT 1 singleton,1 enabled,10 armed_at,137 poll_seconds;").unwrap();
            let facts = store.settings_facts().unwrap();
            assert!(facts.enabled && !facts.observe_only);
            assert_eq!(poll_interval(app, &store, None), 137);
            db.execute_batch("DROP TABLE settings; ALTER TABLE saved_settings RENAME TO settings;")
                .unwrap();
        },
        |_| {},
        |code, log, _| {
            assert_eq!(code, 0, "{log}");
            assert!(
                log.contains("auto-resume is disabled (kill switch active; no submissions)"),
                "{log}"
            );
        },
    );
}

#[test]
fn unvalidated_poll_arguments_keep_python_integer_conversion() {
    use car_machine::json::Value;
    use car_watcher::watchloop::poll_seconds;
    assert_eq!(poll_seconds(Some(&Value::from("  +57 "))).unwrap(), 57);
    assert_eq!(poll_seconds(Some(&Value::Float(5.8))).unwrap(), 5);
    assert_eq!(poll_seconds(Some(&Value::Bool(true))).unwrap(), 1);
    assert_eq!(poll_seconds(None).unwrap_err().class(), "KeyError");
    assert!(poll_seconds(Some(&Value::Null)).is_err());
}

#[test]
fn quiet_hours_saved_after_start_are_read_before_the_first_tick() {
    r7_tick::check_with(
        "quiet_hours_saved_after_start_are_read_before_the_first_tick",
        None,
        None,
        |app| {
            std::fs::write(
                app.paths.path(car_config::Which::SettingsFile),
                r#"{"quiet_hours_start":"18:00","quiet_hours_end":"08:00"}"#,
            )
            .unwrap();
        },
        |_| {},
        |code, log, _| {
            assert_eq!(code, 0);
            assert!(log.contains("settings reloaded"), "{log}");
        },
    );
}
