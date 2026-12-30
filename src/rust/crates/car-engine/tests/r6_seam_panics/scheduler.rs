use super::*;

macro_rules! faults {
    ($(fn $method:ident($($ty:ty),*) -> $out:ty;)+) => {$(
        fn $method(&self, $(_: $ty),*) -> Result<$out, Fault> {
            self.1.borrow_mut().push(stringify!($method).into());
            assert!(self.0 != Break::Store);
            if self.0 == Break::Lookup {
                return Err(Fault::database(car_machine::lax::DatabaseCause::BusyOrLocked,
                    std::io::Error::other("busy")));
            }
            Err(Fault::of("LookupError", stringify!($method)))
        }
    )+};
}
pub(super) use faults;

#[test]
fn typed_providers_are_called_once_and_keep_their_diagnostics() {
    let proofs = Withdrawn {
        window: 1.0,
        later_turn: false,
        marker_rows: 0,
        row_present: false,
        fresh: true,
        target: String::new(),
        next_retry_at: None,
    };
    for fault in [Break::Store, Break::Error] {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let store: Caught<dyn Store> = Caught(Box::new(Batch(fault, calls.clone())));
        let source: Caught<dyn Source> = Caught(Box::new(Batch(fault, calls.clone())));
        macro_rules! check {
            ($($port:ident.$method:ident($($arg:expr),*);)+) => {$(
                let expected = if fault == Break::Store {
                    Fault::from_class("Exception")
                } else {
                    Fault::of("LookupError", stringify!($method))
                };
                assert_eq!($port.$method($($arg),*), Err(expected));
                assert_eq!(calls.take(), [stringify!($method)]);
            )+};
        }
        check! {
            store.session_settings();
            store.try_thread_enabled("thread");
            store.try_correlate("", "", 0.0, &Correlate::default());
            store.try_release_withdrawn("", 0.0, &proofs);
            store.update_record(&InterruptionId::lit("id"), &Default::default(), None, None, 0);
            store.select_records(&[], None, &mut |_| false);
            source.try_marker_rows("", "");
            source.try_queued_rows("", "");
            source.try_queue_row("", "", "");
            source.try_later_turns("", &Value::Null, None, "");
            source.try_foreign_queued("", "");
        }
    }
}

#[test]
fn database_source_survives_the_engine_boundary() {
    use car_machine::lax::DatabaseCause;
    let store: Caught<dyn Store> = Caught(Box::new(Batch(Break::Lookup, Rc::default())));
    let fault = store.session_settings().unwrap_err();
    let expected = Fault::database(DatabaseCause::BusyOrLocked, std::io::Error::other("busy"));
    assert_eq!(fault, expected);
    assert_eq!(
        std::error::Error::source(&fault).unwrap().to_string(),
        "busy"
    );
}
