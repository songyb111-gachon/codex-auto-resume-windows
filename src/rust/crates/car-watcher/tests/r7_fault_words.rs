use car_watcher::fail::{Fault, guarded};

#[test]
fn failure_class_and_message_are_preserved() {
    for word in include_str!("data/r7_fault_words.txt").lines() {
        let failure = Fault::named(word, "detail");
        assert_eq!(
            failure.is_store_refusal(),
            matches!(word, "StoreError" | "UpgradePending")
        );
        assert_eq!(failure.class(), word);
        assert_eq!(failure.message(), "detail");
        assert_eq!(failure.to_string(), format!("{word}: detail"));
        assert_eq!(
            failure.is_newer(),
            matches!(word, "StateFromNewerVersion" | "RecordSchemaMismatch")
        );
    }
    assert_eq!(
        guarded::<()>(|| panic!("detail")).unwrap_err(),
        Fault::named("Exception", "detail")
    );
    assert_eq!(
        guarded::<()>(|| panic!("OSError: gone")).unwrap_err(),
        Fault::named("Exception", "OSError: gone")
    );
}

#[test]
fn the_words_of_a_panic_are_never_read_for_a_kind_the_loop_decides_by() {
    assert!(matches!(
        guarded::<()>(|| panic!("OSError: gone")),
        Err(Fault::Panic { .. })
    ));
    assert!(matches!(
        guarded::<()>(|| panic!("StoreError: later")),
        Err(Fault::Panic { .. })
    ));
    assert!(matches!(
        guarded::<()>(|| Err(Fault::named("StoreError", "later"))),
        Err(Fault::Store { .. })
    ));
}
