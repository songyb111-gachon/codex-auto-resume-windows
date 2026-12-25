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
