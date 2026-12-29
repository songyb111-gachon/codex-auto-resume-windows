use car_store::errors::Error;
use rusqlite::{Error::SqliteFailure, ffi};
use std::error::Error as _;

#[test]
fn an_untranslated_failure_retains_its_source_and_exact_diagnostic() {
    for code in [
        ffi::SQLITE_BUSY,
        ffi::SQLITE_LOCKED,
        ffi::SQLITE_CONSTRAINT_UNIQUE,
        ffi::SQLITE_IOERR,
    ] {
        for message in [None, Some(String::from("same diagnostic"))] {
            let original = Error::from(SqliteFailure(ffi::Error::new(code), message));
            let fault = original.fault().expect("database failure");
            assert_eq!(fault.class(), original.class());
            assert_eq!(fault.message(), original.message());
            assert_eq!(fault.to_string(), original.to_string());
            assert_eq!(
                format!("{fault:?}"),
                format!(
                    "Fault {{ class: {:?}, message: {:?} }}",
                    original.class(),
                    original.message()
                )
            );
            let source = fault
                .source()
                .unwrap()
                .downcast_ref::<rusqlite::Error>()
                .unwrap();
            assert_eq!(source.sqlite_error().unwrap().extended_code, code);
            assert_eq!(source.to_string(), original.message());
            let back = Error::from(fault);
            assert_eq!(
                (back.is_busy(), back.is_integrity(), back.to_string()),
                (
                    original.is_busy(),
                    original.is_integrity(),
                    original.to_string()
                )
            );
        }
    }
}

#[test]
fn classification_survives_a_clone_and_a_borrowed_catch_without_reformatting() {
    use car_machine::{
        caught,
        lax::{DatabaseCause, Fault},
    };
    for (code, cause) in [
        (ffi::SQLITE_BUSY_SNAPSHOT, DatabaseCause::BusyOrLocked),
        (ffi::SQLITE_LOCKED, DatabaseCause::BusyOrLocked),
        (ffi::SQLITE_CONSTRAINT_PRIMARYKEY, DatabaseCause::Constraint),
        (ffi::SQLITE_IOERR, DatabaseCause::Other),
    ] {
        let error = Error::from(SqliteFailure(
            ffi::Error::new(code),
            Some("same".to_owned()),
        ));
        let borrowed = error.fault().unwrap();
        let owned = Fault::from(error);
        let copy = owned.clone();
        let view = caught::fault_of(&copy);
        assert_eq!(borrowed.database_cause(), Some(cause));
        assert_eq!(owned.database_cause(), Some(cause));
        assert_eq!(view.database_cause(), Some(cause));
        assert_eq!(view.to_string(), "OperationalError: same");
        assert_eq!(
            format!("{view:?}"),
            format!("{:?}", Fault::of("OperationalError", "same").context())
        );
        assert!(std::ptr::eq(
            view.source()
                .unwrap()
                .downcast_ref::<rusqlite::Error>()
                .unwrap(),
            owned
                .source()
                .unwrap()
                .downcast_ref::<rusqlite::Error>()
                .unwrap()
        ));
    }
    let plain = Fault::of("OperationalError", "same");
    assert!(plain.database_cause().is_none() && plain.source().is_none());
    let driver = Fault::from(Error::from(rusqlite::Error::InvalidQuery));
    assert_eq!(driver.database_cause(), Some(DatabaseCause::Other));
    assert!(matches!(
        driver.source().unwrap().downcast_ref::<rusqlite::Error>(),
        Some(rusqlite::Error::InvalidQuery)
    ));
}
