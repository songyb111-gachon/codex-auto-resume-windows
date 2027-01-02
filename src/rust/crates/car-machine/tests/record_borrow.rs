use car_machine::domain::newtypes::{HomeKey, InterruptionId, ThreadId, TurnId};
use car_machine::domain::record::{
    Field, IdRef, ListedRef, NumberRef, PendingRef, Record, RecordRef, Timestamp,
};
use car_machine::domain::states::RecordState;
use car_machine::json::{self, Error, Int, Options, Str, Value};
use car_machine::vocab_gen::domain_vocabulary::FailureCategory;
use std::ptr;

fn check_row(raw: Value) -> Record {
    let expected = json::to_string(&raw, &Options::new());
    let wire = json::to_string(&raw, &Options::wire());
    let original = RecordRef::from_value(&raw).unwrap();
    assert!(ptr::eq(&raw, original.as_value()));
    let first = original.to_row().first().map(|(_, v)| ptr::from_ref(v));
    let record = Record::from_row(raw.into_object().unwrap());
    let view = record.as_ref();
    assert_eq!(first, view.to_row().first().map(|(_, v)| ptr::from_ref(v)));
    assert!(ptr::eq(record.as_value(), view.as_value()));
    assert!(ptr::eq(record.to_row(), view.to_row()));
    assert_eq!(json::to_string(view.as_value(), &Options::new()), expected);
    assert_eq!(json::to_string(view.as_value(), &Options::wire()), wire);
    let returned = Value::Object(record.into_row());
    assert_eq!(json::to_string(&returned, &Options::new()), expected);
    assert_eq!(json::to_string(&returned, &Options::wire()), wire);
    Record::from_row(returned.into_object().unwrap())
}

#[test]
fn a_normal_look_lends_the_same_row_and_identifiers() {
    let record = check_row(
        json::from_str(
            r#"{
        "unknown":[{"b":1,"a":2}],"thread_id":"0a1b2c3d-0001-7000-8000-000000000001",
        "interruption_id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "turn_id":"turn","home_key":"","state":"waiting_reset","attempt_count":2,
        "category":"server_5xx","queue_id":null,"submitted_at":null,"detected_at":123.25,
        "marker":"proof","recovery_client_id":"client","parent_interruption_id":"parent",
        "recovery_turn_id":"later","next_retry_at":125,"reset_at":130.0,
        "first_queued_at":121.0,"turn_started_at":122.0,"outcome_at":123.0
    }"#,
        )
        .unwrap(),
    );
    let row = record.as_ref();
    let id: IdRef<'_, InterruptionId> = row.id().required().unwrap();
    let thread: IdRef<'_, ThreadId> = row.thread_id().required().unwrap();
    let turn: IdRef<'_, TurnId> = row.turn_id().optional().unwrap().unwrap();
    let home: IdRef<'_, HomeKey> = row.home_key().required().unwrap();
    for (key, text) in [
        ("interruption_id", id.as_text()),
        ("thread_id", thread.as_text()),
        ("turn_id", turn.as_text()),
        ("home_key", home.as_text()),
        (
            "parent_interruption_id",
            row.parent_id().required().unwrap().as_text(),
        ),
        (
            "recovery_turn_id",
            row.recovery_turn_id().required().unwrap().as_text(),
        ),
        ("marker", row.marker().required().unwrap()),
        (
            "recovery_client_id",
            row.recovery_client_id().required().unwrap(),
        ),
    ] {
        assert!(
            matches!(record.field(key), Value::Str(s) if ptr::eq(s, text)),
            "{key}"
        );
    }
    assert_eq!(row.state(), Field::Present(RecordState::WaitingReset));
    assert_eq!(row.attempts(), Field::Present(2));
    assert_eq!(row.category(), Field::Present(FailureCategory::Server5xx));
    assert_eq!(row.queue_id(), Field::Null);
    assert_eq!(row.timestamp(Timestamp::Submitted), Field::Null);
    for (reading, expected) in [
        (Timestamp::Detected, 123.25),
        (Timestamp::Reset, 130.0),
        (Timestamp::FirstQueued, 121.0),
        (Timestamp::TurnStarted, 122.0),
        (Timestamp::Outcome, 123.0),
    ] {
        assert_eq!(
            row.timestamp(reading),
            Field::Present(NumberRef::Float(expected))
        );
    }
    assert_eq!(
        row.timestamp(Timestamp::NextRetry),
        Field::Present(NumberRef::Int(&Int::from(125)))
    );
}

#[test]
fn projections_borrow_only_the_columns_selected_by_the_store() {
    let pending = json::from_str(r#"{"state":"queued","last_error":null,"queue_id":"q"}"#)
        .unwrap()
        .into_object()
        .unwrap();
    let code = PendingRef::from_row(&pending);
    assert_eq!(code.state(), Field::Present(RecordState::Queued));
    assert_eq!(code.last_error(), Field::Null);
    assert_eq!(code.queue_id(), Field::Present(&Str::lit("q")));
    assert!(ptr::eq(code.to_row(), &pending));

    let listed = json::from_str(
        r#"{
        "interruption_id":"i","home_key":"","thread_id":"t","state":"failed",
        "last_error":"e","category":"timeout","gate_eval":[]
    }"#,
    )
    .unwrap()
    .into_object()
    .unwrap();
    let item = ListedRef::from_row(&listed);
    assert_eq!(item.id().required().unwrap().as_text(), &Str::lit("i"));
    assert_eq!(item.home_key().required().unwrap().as_text(), &Str::lit(""));
    assert_eq!(
        item.thread_id().required().unwrap().as_text(),
        &Str::lit("t")
    );
    assert_eq!(item.state(), Field::Present(RecordState::Failed));
    assert_eq!(item.last_error(), Field::Present(&Str::lit("e")));
    assert_eq!(item.category(), Field::Present(FailureCategory::Timeout));
    assert!(matches!(item.gate_eval(), Field::Odd(v) if ptr::eq(v, &listed["gate_eval"])));
    assert!(ptr::eq(item.to_row(), &listed));
}

#[test]
fn only_the_outer_object_is_checked_at_intake() {
    for cell in ["null", "false", "0", "[]", r#""text""#] {
        assert!(RecordRef::from_value(&json::from_str(cell).unwrap()).is_none());
    }
    let record = check_row(
        json::from_str(
            r#"{"state":"WAITING_RESET","queue_id":null,"attempt_count":true,"category":"other"}"#,
        )
        .unwrap(),
    );
    let row = record.as_ref();
    assert_eq!(row.thread_id(), Field::Missing);
    assert!(row.thread_id().required().is_err());
    assert_eq!(row.queue_id(), Field::Null);
    assert_eq!(row.queue_id().optional(), Ok(None));
    assert_eq!(row.turn_id().optional(), Ok(None));
    assert_eq!(row.state(), Field::Odd(record.field("state")));
    assert_eq!(row.attempts(), Field::Odd(record.field("attempt_count")));
    assert_eq!(row.category(), Field::Odd(record.field("category")));
}

#[test]
fn every_odd_family_preserves_order_and_the_original_cells() {
    for input in [
        "null",
        "true",
        "false",
        "0",
        "-1",
        "-0.0",
        "5e-324",
        "18446744073709551616",
        r#""""#,
        r#""\udfff""#,
        "[]",
        "[null]",
        "{}",
        r#"{"z":0,"a":0.0}"#,
        r#"{"\u0000bytes":""}"#,
        r#"{"\u0000bytes":"00fF"}"#,
        r#"{"\u0000bytes":"f"}"#,
        r#"{"\u0000bytes":0}"#,
        r#"{"\u0000bytes":"00","x":null}"#,
    ] {
        let cell = car_machine::compat::loads(input).unwrap();
        let raw = ["z", "queue_id", "attempt_count", "submitted_at", "a"]
            .map(|key| (Str::lit(key), cell.clone()))
            .into_iter()
            .collect();
        let record = check_row(Value::Object(raw));
        let view = record.as_ref();
        match record.field("queue_id") {
            Value::Str(s) => assert_eq!(view.queue_id(), Field::Present(s)),
            Value::Null => assert_eq!(view.queue_id(), Field::Null),
            other => assert!(ptr::eq(view.queue_id().optional().unwrap_err(), other)),
        }
        match record.field("submitted_at") {
            Value::Int(n) => assert!(
                matches!(view.timestamp(Timestamp::Submitted), Field::Present(NumberRef::Int(i)) if ptr::eq(n, i))
            ),
            Value::Float(n) => assert!(
                matches!(view.timestamp(Timestamp::Submitted), Field::Present(NumberRef::Float(x)) if x.to_bits() == n.to_bits())
            ),
            Value::Null => assert_eq!(view.timestamp(Timestamp::Submitted), Field::Null),
            other => assert_eq!(view.timestamp(Timestamp::Submitted), Field::Odd(other)),
        }
        assert_eq!(
            view.attempts().required().ok().as_ref(),
            record.attempts().typed()
        );
    }
}

#[test]
fn writer_errors_keep_their_original_priority() {
    let raw = Value::Object(
        [
            (
                Str::lit("turn_id"),
                car_machine::compat::loads(r#""\ud800""#).unwrap(),
            ),
            (Str::lit("submitted_at"), Value::Float(f64::NEG_INFINITY)),
            (
                Str::lit("attempt_count"),
                Value::Int(Int::parse(&"9".repeat(4301)).unwrap()),
            ),
        ]
        .into_iter()
        .collect(),
    );
    let record = check_row(raw);
    let view = record.as_ref();
    assert!(
        view.turn_id()
            .required()
            .unwrap()
            .as_text()
            .as_str()
            .is_none()
    );
    assert_eq!(
        view.timestamp(Timestamp::Submitted),
        Field::Present(NumberRef::Float(f64::NEG_INFINITY))
    );
    assert_eq!(view.attempts(), Field::Odd(record.field("attempt_count")));
    assert_eq!(
        json::to_string(view.as_value(), &Options::wire()),
        Err(Error::NotFinite)
    );
    assert_eq!(
        json::to_string(view.as_value(), &Options::wire().sort_keys(true)),
        Err(Error::IntTooLong { digits: 4301 })
    );
}
