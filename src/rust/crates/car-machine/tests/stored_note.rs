use car_machine::domain::public::note::{
    AllWaitNote, Blocked, Field, LayoutVersion, SelfCheckNote, StoredNote, UnknownError,
    UnknownLabel, UpdatedFrom, WarningReceipts,
};
use car_machine::domain::public::{self_check_note, self_check_note_with_label};
use car_machine::json::{self, NULL, Options, Value};

fn wire(value: &Value) -> String {
    json::to_string(
        value,
        &Options::wire().ensure_ascii(true).separators(",", ":"),
    )
    .unwrap()
}

#[test]
fn ordinary_and_labelled_bytes() {
    let plain = self_check_note(&5.into(), &NULL, &NULL, &NULL, &NULL).unwrap();
    assert_eq!(
        wire(&plain),
        r#"{"format":"codex-auto-resume/selfcheck/1","started_at":5.0,"blocked":null,"unknown_error":null,"layout_untested":null,"updated_from":null}"#
    );
    let labelled = self_check_note_with_label(
        &"-0".into(),
        &"detection_blocked:engine_missing".into(),
        &json::from_str(r#"{"code":"x","count":1}"#).unwrap(),
        &"1.2".into(),
        &"1.0".into(),
        &false.into(),
    )
    .unwrap();
    assert_eq!(
        wire(&labelled),
        r#"{"format":"codex-auto-resume/selfcheck/1","started_at":-0.0,"blocked":"detection_blocked:engine_missing","unknown_error":{"code":"x","count":1},"layout_untested":"1.2","updated_from":"1.0","unknown_label":false}"#
    );
}

#[test]
fn only_the_start_is_fallible() {
    for (start, error) in [
        (Value::Null, "TypeError"),
        ("?".into(), "ValueError"),
        (json::from_str(&"9".repeat(400)).unwrap(), "OverflowError"),
    ] {
        assert_eq!(
            self_check_note_with_label(&start, &NULL, &NULL, &NULL, &NULL, &NULL),
            Err(error)
        );
    }
}

#[test]
fn the_start_and_detail_errors_keep_their_order() {
    use car_machine::json::{Error, Int};
    let huge = Value::Int(Int::parse(&"9".repeat(4301)).unwrap());
    let infinite = Value::Float(f64::NEG_INFINITY);
    let surrogate = car_machine::compat::loads(r#""\ud800""#).unwrap();
    let result = self_check_note(&NULL, &NULL, &surrogate, &infinite, &huge);
    assert_eq!(result, Err("TypeError"));
    let old = self_check_note(&0.into(), &NULL, &surrogate, &infinite, &huge).unwrap();
    let stored = StoredNote::read(&old).unwrap();
    let options = Options::wire();
    assert_eq!(
        json::to_string(stored.as_value(), &options),
        Err(Error::NotFinite)
    );
    assert_eq!(
        json::to_string(stored.field(Field::UnknownError).unwrap(), &options),
        Err(Error::Surrogate)
    );
    assert_eq!(
        json::to_string(stored.field(Field::UpdatedFrom).unwrap(), &options),
        Err(Error::IntTooLong { digits: 4301 })
    );
}

#[test]
fn typed_versions_keep_their_roles() {
    let layout = Value::from("1.2");
    let update = Value::from("1.0");
    let note = SelfCheckNote::new(5.0)
        .updated_from(UpdatedFrom::new(&update).unwrap())
        .layout_untested(LayoutVersion::new(&layout).unwrap())
        .to_value();
    assert_eq!(
        wire(&note),
        wire(&self_check_note(&5.into(), &NULL, &NULL, &layout, &update).unwrap())
    );
    assert!(StoredNote::read(&NULL).is_none());
    assert!(LayoutVersion::new(&false.into()).is_none());
}

#[test]
fn typed_writer_orders_extensions_and_round_trips() {
    let error = json::from_str(r#"{"code":"x","count":2}"#).unwrap();
    let label = json::from_str(r#"{"kind":"originator","word":"x","count":2}"#).unwrap();
    let wait = json::from_str(r#"{"since":3}"#).unwrap();
    let receipts = json::from_str(r#"["one"]"#).unwrap();
    let word = "recovery_blocked:locks_unread";
    let base = SelfCheckNote::new(3.0)
        .blocked(Blocked::parse(word).unwrap())
        .unknown_error(UnknownError::new(&error).unwrap())
        .unknown_label(UnknownLabel::new(&label).unwrap());
    let legacy =
        self_check_note_with_label(&3.into(), &word.into(), &error, &NULL, &NULL, &label).unwrap();
    assert_eq!(wire(&base.to_value()), wire(&legacy));
    let full = base
        .all_wait(AllWaitNote::new(&wait).unwrap())
        .warning_receipts(WarningReceipts::new(&receipts).unwrap())
        .to_value();
    let Value::Object(map) = &full else { panic!() };
    assert_eq!(
        map.keys().map(|k| k.as_str().unwrap()).collect::<Vec<_>>(),
        [
            "format",
            "started_at",
            "blocked",
            "unknown_error",
            "layout_untested",
            "updated_from",
            "unknown_label",
            "warning_receipts",
            "all_wait"
        ]
    );
    let prefix = wire(&legacy);
    let expected = format!(
        r#"{},"warning_receipts":["one"],"all_wait":{{"since":3}}}}"#,
        prefix.strip_suffix('}').unwrap()
    );
    let stored = StoredNote::read(&full).unwrap();
    assert_eq!(wire(stored.as_value()), expected);
    assert_eq!(stored.field(Field::AllWait), Some(&wait));
    assert_eq!(stored.field(Field::WarningReceipts), Some(&receipts));
    assert!(Blocked::parse("other").is_none());
    assert!(UnknownLabel::new(&receipts).is_none());
    assert!(WarningReceipts::new(&label).is_none());
}

#[test]
fn odd_cells_remain_in_place() {
    for raw in [
        "null",
        "false",
        "0",
        "-0.0",
        "5e-324",
        "18446744073709551616",
        r#""""#,
        r#""\udfff""#,
        "[]",
        "{}",
        r#"{"\u0000bytes":"00fF"}"#,
        r#"{"\u0000bytes":"f"}"#,
        r#"{"\u0000bytes":0}"#,
        r#"{"\u0000bytes":"00","x":null}"#,
    ] {
        let cell = car_machine::compat::loads(raw).unwrap();
        let old =
            self_check_note_with_label(&true.into(), &cell, &cell, &cell, &cell, &cell).unwrap();
        let suffix = if raw == "null" {
            String::new()
        } else {
            format!(r#","unknown_label":{raw}"#)
        };
        assert_eq!(
            wire(&old),
            format!(
                r#"{{"format":"codex-auto-resume/selfcheck/1","started_at":1.0,"blocked":null,"unknown_error":{raw},"layout_untested":{raw},"updated_from":{raw}{suffix}}}"#
            )
        );
        let reordered = format!(
            r#"{{"z":1,"all_wait":{raw},"started_at":{raw},"warning_receipts":{raw},"unknown_label":{raw},"a":2}}"#
        );
        for input in [old, car_machine::compat::loads(&reordered).unwrap()] {
            let note = StoredNote::read(&input).unwrap();
            assert!(std::ptr::eq(note.as_value(), &input));
            assert_eq!(wire(note.as_value()), wire(&input));
            if note.field(Field::Format).is_none() {
                assert_eq!(note.field(Field::UnknownLabel), Some(&cell));
                assert_eq!(note.field(Field::Blocked), None);
            }
        }
    }
}
