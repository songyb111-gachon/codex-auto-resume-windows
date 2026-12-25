use car_watcher::fail::{Failed, guarded};

#[test]
fn failure_class_and_message_are_preserved() {
    for word in include_str!("data/r7_fault_words.txt").lines() {
        let failure = Failed::new(word, "detail");
        assert_eq!(failure.class, word);
        assert_eq!(failure.message, "detail");
        assert_eq!(failure.to_string(), format!("{word}: detail"));
        assert_eq!(
            failure.newer(),
            matches!(word, "StateFromNewerVersion" | "RecordSchemaMismatch")
        );
    }
    assert_eq!(
        guarded::<()>(|| panic!("detail")).unwrap_err(),
        Failed::new("Exception", "detail")
    );
    assert_eq!(
        guarded::<()>(|| panic!("OSError: gone")).unwrap_err(),
        Failed::new("OSError", "OSError: gone")
    );
}
