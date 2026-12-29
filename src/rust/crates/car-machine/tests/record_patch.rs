use car_machine::domain::newtypes::UnixSeconds;
use car_machine::domain::record::{Field, Record, RecordPatch};
use car_machine::domain::states::RecordState;
use car_machine::json::{self, Options, Str, Value};

fn record(input: &str) -> Record {
    Record::from_row(json::from_str(input).unwrap().into_object().unwrap())
}

#[test]
fn replacements_keep_the_first_position_and_move_only_the_new_text() {
    let mut row = record(r#"{"z":[{"extra":0}],"state":"submitting","words":"held","a":-0.0}"#);
    let Value::Array(items) = row.field("z") else {
        panic!()
    };
    let address = items.as_ptr();
    let queue = Str::new("0a1b2c3d-0001-7000-8000-000000000001");
    let receipt = queue.as_str().unwrap().as_ptr();
    row.apply_patch([
        RecordPatch::QueueId(None),
        RecordPatch::State(RecordState::SubmissionUnknown),
        RecordPatch::ClientId(Some(Str::lit("client"))),
        RecordPatch::QueueId(Some(queue)),
        RecordPatch::State(RecordState::Queued),
    ]);
    let view = row.as_ref();
    assert_eq!(view.state(), Field::Present(RecordState::Queued));
    assert_eq!(
        view.queue_id()
            .required()
            .unwrap()
            .as_str()
            .unwrap()
            .as_ptr(),
        receipt
    );
    assert!(matches!(row.field("z"), Value::Array(items) if items.as_ptr() == address));
    assert_eq!(
        json::to_string(view.as_value(), &Options::wire()).unwrap(),
        r#"{"z": [{"extra": 0}], "state": "queued", "words": "held", "a": -0.0, "queue_id": "0a1b2c3d-0001-7000-8000-000000000001", "client_id": "client"}"#
    );
}

#[test]
fn the_send_updates_preserve_intermediate_reads_and_the_final_order() {
    let mut row = record(r#"{"state":"ready","words":"held","queue_id":"prior"}"#);
    row.apply_patch([RecordPatch::QueueId(None)]);
    assert_eq!(
        json::to_string(row.as_value(), &Options::wire()).unwrap(),
        r#"{"state": "ready", "words": "held", "queue_id": null}"#
    );
    row.apply_patch([RecordPatch::InFlight]);
    assert_eq!(
        json::to_string(row.as_value(), &Options::wire()).unwrap(),
        r#"{"state": "in_flight", "words": "held", "queue_id": null}"#
    );
    row.apply_patch([
        RecordPatch::ClearWords,
        RecordPatch::SentAt(UnixSeconds(123.0)),
        RecordPatch::Withdraw(false),
    ]);
    assert_eq!(
        json::to_string(&Value::Object(row.into_row()), &Options::wire()).unwrap(),
        r#"{"state": "in_flight", "words": null, "queue_id": null, "sent_at": 123.0, "withdraw": false}"#
    );
}
