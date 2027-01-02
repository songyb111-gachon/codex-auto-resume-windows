use car_machine::domain::newtypes::UnixSeconds;
use car_machine::domain::record::{Field, OutgoingPatch, Record, RecordPatch};
use car_machine::domain::states::RecordState;
use car_machine::json::{self, Options, Str, Value};

fn record(input: &str) -> Record {
    Record::from_row(json::from_str(input).unwrap().into_object().unwrap())
}

#[test]
fn replacements_keep_the_first_position_and_move_only_the_new_text() {
    let mut row = record(
        r#"{"interruption_id":"recovery","z":[{"extra":0}],"state":"submitting","words":"held","a":-0.0}"#,
    );
    let Value::Array(items) = row.field("z") else {
        panic!()
    };
    let address = items.as_ptr();
    let queue = Str::new("0a1b2c3d-0001-7000-8000-000000000001");
    let receipt = queue.as_str().unwrap().as_ptr();
    let mut target = row.recovery_mut().unwrap();
    let client = target.client_id().unwrap();
    target.apply_patch([
        RecordPatch::QueueId(None),
        RecordPatch::State(RecordState::SubmissionUnknown),
        RecordPatch::ClientId(Some(client)),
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
        format!(
            r#"{{"interruption_id": "recovery", "z": [{{"extra": 0}}], "state": "queued", "words": "held", "a": -0.0, "queue_id": "0a1b2c3d-0001-7000-8000-000000000001", "recovery_client_id": "{}"}}"#,
            car_machine::domain::ids::continuation_client_id("recovery")
        )
    );
}

#[test]
fn the_send_updates_preserve_intermediate_reads_and_the_final_order() {
    let mut row =
        record(r#"{"record_id":"message","state":"ready","words":"held","queue_id":"prior"}"#);
    row.outgoing_mut()
        .unwrap()
        .apply_patch([OutgoingPatch::QueueId(None)]);
    assert_eq!(
        json::to_string(row.as_value(), &Options::wire()).unwrap(),
        r#"{"record_id": "message", "state": "ready", "words": "held", "queue_id": null}"#
    );
    row.outgoing_mut()
        .unwrap()
        .apply_patch([OutgoingPatch::InFlight]);
    assert_eq!(
        json::to_string(row.as_value(), &Options::wire()).unwrap(),
        r#"{"record_id": "message", "state": "in_flight", "words": "held", "queue_id": null}"#
    );
    row.outgoing_mut().unwrap().apply_patch([
        OutgoingPatch::ClearWords,
        OutgoingPatch::SentAt(UnixSeconds(123.0)),
        OutgoingPatch::Withdraw(false),
    ]);
    assert_eq!(
        json::to_string(&Value::Object(row.into_row()), &Options::wire()).unwrap(),
        r#"{"record_id": "message", "state": "in_flight", "words": null, "queue_id": null, "sent_at": 123.0, "withdraw": false}"#
    );
}

#[test]
fn each_proof_replaces_only_its_own_column() {
    use car_machine::domain::ids::continuation_client_id;
    let mut row = record(
        r#"{"recovery_client_id":null,"interruption_id":"a","record_id":"b","state":"queued"}"#,
    );
    assert!(row.outgoing_mut().is_none());
    let mut recovery = row.recovery_mut().unwrap();
    let id = recovery.client_id().unwrap();
    recovery.apply_patch([RecordPatch::ClientId(Some(id))]);
    let a = continuation_client_id("a");
    assert_eq!(
        row.as_ref()
            .recovery_client_id()
            .required()
            .unwrap()
            .as_str(),
        Some(a.as_str())
    );
    assert_eq!(
        json::to_string(row.as_value(), &Options::wire()).unwrap(),
        format!(
            r#"{{"recovery_client_id": "{a}", "interruption_id": "a", "record_id": "b", "state": "queued"}}"#
        )
    );
    let mut row = record(r#"{"record_id":"b","client_id":null,"phase":null}"#);
    assert!(row.recovery_mut().is_none());
    let mut message = row.outgoing_mut().unwrap();
    let id = message.client_id().unwrap();
    message.apply_patch([OutgoingPatch::ClientId(Some(id))]);
    let b = continuation_client_id("b");
    assert_eq!(
        json::to_string(row.as_value(), &Options::wire()).unwrap(),
        format!(r#"{{"record_id": "b", "client_id": "{b}", "phase": null}}"#)
    );
    assert_eq!(row.as_ref().recovery_client_id(), Field::Missing);
    row.outgoing_mut()
        .unwrap()
        .apply_patch([OutgoingPatch::ClientId(None)]);
    assert_eq!(row.as_ref().client_id(), Field::Null);
}
