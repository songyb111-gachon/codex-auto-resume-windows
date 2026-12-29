use car_machine::caught::{self, Raised};
use car_machine::json::{self, Int, Options, Str, Value};
use car_machine::lax::{Fault, FaultContext, FaultKind, Lax};

fn answer(class: &str, message: &str, display: &str) -> String {
    let fields = [("message", message), ("class", class), ("line", display)];
    let row = fields
        .into_iter()
        .map(|(k, v)| (Str::new(k), Value::from(v)))
        .collect();
    json::to_string(&Value::Object(row), &Options::wire()).unwrap()
}

#[test]
fn ordinary_success_does_not_build_a_fault_or_call_recovery() {
    let enabled = Lax::<bool>::decode(Value::Bool(false));
    let result = caught::caught(
        || enabled.require(|_| panic!("unused")),
        |_| panic!("unexpected recovery"),
    );
    assert_eq!(result, Ok(&false));
}

#[test]
fn the_complete_diagnostic_keeps_empty_and_unusual_text() {
    for class in ["KeyError", "sqlite3.OperationalError", "Vendor.오류", ""] {
        for message in ["", "  ", "한글: \0\n😃\r\n", "TypeError: bad: value"] {
            let fault = Fault::of(class, message);
            let line = if message.is_empty() {
                class.to_owned()
            } else {
                format!("{class}: {message}")
            };
            assert_eq!(
                answer(fault.class(), fault.message(), &fault.to_string()),
                answer(class, message, &line)
            );
            assert_eq!(
                format!("{fault:?}"),
                format!("Fault {{ class: {class:?}, message: {message:?} }}")
            );
            let payload = Raised {
                class,
                message: message.into(),
            };
            assert_eq!(caught::class_of(&payload), class);
        }
    }
}

#[test]
fn the_reader_decides_when_to_report_unwritable_rows() {
    let row = Value::Object(
        [
            (
                Str::lit("surrogate"),
                car_machine::compat::loads(r#""\ud800""#).unwrap(),
            ),
            (Str::lit("z"), Value::Float(f64::NEG_INFINITY)),
            (
                Str::lit("a"),
                Value::Int(Int::parse(&"9".repeat(4301)).unwrap()),
            ),
        ]
        .into_iter()
        .collect(),
    );
    let field = Lax::<bool>::decode(row);
    assert!(field.is_odd());
    for (sorted, expected) in [
        (false, json::Error::NotFinite),
        (true, json::Error::IntTooLong { digits: 4301 }),
    ] {
        let error = field
            .require(|value| {
                let reason =
                    json::to_string(value, &Options::wire().sort_keys(sorted)).unwrap_err();
                Fault::new(FaultKind::InvalidValue, reason.to_string())
            })
            .unwrap_err();
        assert_eq!(error, Fault::of("ValueError", expected.to_string()));
    }
}

#[test]
fn known_classes_round_trip_in_both_directions() {
    use FaultKind::*;
    for (class, kind) in [
        ("KeyError", MissingField),
        ("AttributeError", MissingAttribute),
        ("TypeError", WrongKind),
        ("ValueError", InvalidValue),
        ("IndexError", OutOfBounds),
        ("OverflowError", NumberOverflow),
        ("RecursionError", NestingLimit),
        ("UnicodeEncodeError", Encoding),
        ("UnicodeDecodeError", Decoding),
        ("JSONDecodeError", InvalidJson),
        ("OSError", Io),
        ("PermissionError", PermissionDenied),
        ("FileNotFoundError", FileNotFound),
        ("DatabaseError", Database),
        ("OperationalError", DatabaseOperation),
        ("RuntimeError", Runtime),
        ("StoreError", Store),
        ("StateError", State),
        ("AdapterError", Adapter),
        ("ConfigError", Configuration),
        ("SettingsError", Settings),
        ("ControlError", Control),
        ("UpgradePending", UpgradePending),
        ("RecordSchemaMismatch", RecordSchemaMismatch),
        ("StateFromNewerVersion", NewerState),
        ("EngineNotJoined", EngineNotJoined),
        ("Unreadable", Unreadable),
        ("Unavailable", Unavailable),
        ("Exception", UnexpectedPanic),
    ] {
        for message in ["", "  text:\0 한글\n", "a:b:c"] {
            let old = Fault::of(class, message);
            let typed = Fault::new(kind, message);
            assert_eq!(old.kind(), Some(kind));
            assert_eq!(old, typed);
            assert_eq!(Fault::from(class), Fault::new(kind, ""));
            let view = typed.context();
            assert_eq!(view.message().as_ptr(), typed.message().as_ptr());
            assert_eq!(view, FaultContext::from_external(class, message));
            let back = Fault::of(typed.class(), typed.message());
            assert_eq!(back, old);
            let line = if message.is_empty() {
                class.to_owned()
            } else {
                format!("{class}: {message}")
            };
            assert_eq!(
                answer(view.class(), view.message(), &view.to_string()),
                answer(class, message, &line)
            );
        }
    }
}

#[test]
fn external_text_can_be_borrowed_or_moved_without_normalization() {
    for class in [
        "sqlite3.OperationalError",
        "",
        " TypeError",
        "typeerror",
        "오류\0X",
        "StateError: detail",
    ] {
        let name = class.to_owned();
        let message = String::from("  \n\0x:y ");
        let view = FaultContext::from_external(name.as_str(), message.as_str());
        assert!(view.kind().is_none());
        assert_eq!(view.class().as_ptr(), name.as_ptr());
        assert_eq!(view.message().as_ptr(), message.as_ptr());
        let old = Fault::of(class, message.as_str());
        assert_eq!(view, old.context());
        let pointers = (name.as_ptr(), message.as_ptr());
        let owned = FaultContext::from_external(name, message);
        assert_eq!((owned.class().as_ptr(), owned.message().as_ptr()), pointers);
        assert_eq!(
            answer(owned.class(), owned.message(), &owned.to_string()),
            answer(class, "  \n\0x:y ", &format!("{class}:   \n\0x:y "))
        );
    }
}

#[test]
fn panic_prefixes_only_classify_text_and_never_consume_it() {
    for (text, class) in [
        ("StoreError: later", "StoreError"),
        ("IO2Error:detail:more", "IO2Error"),
        ("OtherException:", "OtherException"),
        ("StateFromNewerVersion: x", "Exception"),
        ("a_bError: x", "Exception"),
        ("éError: x", "Exception"),
        ("Error", "Exception"),
        ("", "Exception"),
    ] {
        let owned = text.to_owned();
        for payload in [&owned as &(dyn std::any::Any + Send), &text] {
            let view = caught::fault_of(payload);
            assert_eq!((view.class(), view.message()), (class, text));
            assert_eq!(caught::class_of(payload), class);
            assert_eq!(view.kind(), Fault::from_class(class).kind());
        }
        assert_eq!(caught::fault_of(&owned).message().as_ptr(), owned.as_ptr());
    }
    let explicit = Raised {
        class: "a_bError",
        message: "ValueError: bad".into(),
    };
    assert_eq!(
        caught::fault_of(&explicit),
        FaultContext::from_external("a_bError", "ValueError: bad")
    );
    assert_eq!(
        caught::fault_of(&explicit).message().as_ptr(),
        explicit.message.as_ptr()
    );
    assert_eq!(
        caught::fault_of(&5_u8),
        Fault::new(FaultKind::UnexpectedPanic, "").context()
    );
}

#[test]
fn ordered_messages_survive_the_fault_and_the_catcher_byte_for_byte() {
    for input in [
        r#"{"z":true,"a":"ok"}"#,
        "{}",
        r#"{"note":null}"#,
        r#"{"note":false}"#,
        r#"{"note":0}"#,
        r#"{"note":""}"#,
        r#"{"note":[]}"#,
        r#"{"note":"\udfff"}"#,
        r#"{"z":0,"a":-0.0,"wide":18446744073709551616,"tiny":5e-324}"#,
        r#"{"\u0000bytes":""}"#,
        r#"{"\u0000bytes":"00fF"}"#,
        r#"{"\u0000bytes":"f"}"#,
        r#"{"\u0000bytes":0}"#,
        r#"{"\u0000bytes":"00","x":null}"#,
    ] {
        let value = car_machine::compat::loads(input).unwrap();
        let bytes = json::to_string(&value, &Options::new()).unwrap();
        for class in ["ValueError", "外部:1"] {
            let expected = answer(class, &bytes, &format!("{class}: {bytes}"));
            let old = Raised {
                class,
                message: bytes.clone(),
            };
            let view = caught::fault_of(&old);
            let typed = Fault::of(old.class, old.message.as_str());
            assert_eq!(view, typed.context());
            assert_eq!(
                answer(view.class(), view.message(), &view.to_string()),
                expected
            );
            let back = Raised {
                class: typed.class(),
                message: view.message().into(),
            };
            assert_eq!(
                answer(back.class, &back.message, &typed.to_string()),
                expected
            );
            assert_eq!(back, old);
        }
    }
}
