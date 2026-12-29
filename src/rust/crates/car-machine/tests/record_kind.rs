use car_machine::domain::record::{Field, RecordKind, RecordRef};
use car_machine::json;

#[test]
fn routing_and_claims_follow_key_presence_even_for_null_or_malformed_cells() {
    for (wire, kind, claim) in [
        (r#"{}"#, RecordKind::Recovery, false),
        (r#"{"record_id":"a"}"#, RecordKind::Outgoing, false),
        (
            r#"{"record_id":"a","phase":null}"#,
            RecordKind::Outgoing,
            true,
        ),
        (
            r#"{"record_id":"a","phase":null,"interruption_id":null}"#,
            RecordKind::Recovery,
            false,
        ),
        (
            r#"{"record_id":null,"phase":0}"#,
            RecordKind::Outgoing,
            true,
        ),
        (
            r#"{"phase":"ready","record_id":{}}"#,
            RecordKind::Outgoing,
            true,
        ),
        (r#"{"phase":true}"#, RecordKind::Recovery, false),
    ] {
        let raw = json::from_str(wire).unwrap();
        let view = RecordRef::from_value(&raw).unwrap();
        assert_eq!(view.kind(), kind, "{wire}");
        assert_eq!(view.owns_claim(), claim, "{wire}");
        for (key, field) in [("record_id", view.record_id()), ("phase", view.phase())] {
            match view.to_row().get(key) {
                None => assert_eq!(field, Field::Missing),
                Some(json::Value::Null) => assert_eq!(field, Field::Null),
                Some(json::Value::Str(s)) => assert_eq!(field, Field::Present(s)),
                Some(other) => assert!(matches!(field, Field::Odd(v) if std::ptr::eq(v, other))),
            }
        }
        assert!(std::ptr::eq(view.as_value(), &raw));
    }
}
