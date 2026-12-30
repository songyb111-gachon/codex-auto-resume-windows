use super::{proxy, reported_version, store::Call};
use car_machine::compat::loads;
use car_machine::json::{Map, Value};
use car_machine::lax::FaultKind;

fn fields(source: &str) -> Map {
    loads(source).unwrap().into_object().unwrap()
}

#[test]
fn a_positional_null_masks_the_keyword() {
    let request =
        fields(r#"{"args":[null,true],"kwargs":{"key":"fallback","now":42,"count":false}}"#);
    let call = Call::of(&request);
    assert_eq!(call.get(0, "key"), Some(&Value::Null));
    assert_eq!(
        call.text(0, "key").unwrap_err().message(),
        "key is required"
    );
    assert_eq!(call.text(2, "key").unwrap(), "fallback");
    assert_eq!(call.get(2, "absent"), None);
    assert_eq!(
        call.number(1, "now").unwrap_err().message(),
        "now must be a number"
    );
    assert_eq!(
        call.guard_number(0, "now").unwrap_err().message(),
        "now must be a number"
    );
    assert_eq!(call.number(2, "now").unwrap(), 42.0);
    assert_eq!(call.int_or(1, "count", 9), 1);
    assert_eq!(call.int_or(2, "count", 9), 0);
    assert_eq!(call.int_or(0, "count", 9), 9);
}

#[test]
fn an_answer_is_converted_only_after_its_exception() {
    assert_eq!(proxy::exception(&fields(r#"{"raise":null}"#)), None);
    assert_eq!(
        proxy::exception(&fields(r#"{"raise":"ValueError","value":42}"#)),
        Some("ValueError")
    );
    assert_eq!(
        proxy::exception(&fields(r#"{"raise":"SomeTestError"}"#)),
        Some("SomeTestError")
    );
    assert_eq!(
        proxy::exception(&fields(r#"{"raise":"\ud800"}"#)),
        Some("Exception")
    );
    assert_eq!(proxy::integer(Err("SomeTestError")), Err("SomeTestError"));
    assert_eq!(proxy::integer(Ok(Value::Bool(true))), Ok(1));
    assert_eq!(proxy::integer(Ok(Value::Float(-2.8))), Ok(-2));
    assert_eq!(
        proxy::integer(Ok(Value::from("2"))),
        Err(FaultKind::WrongKind.class())
    );
    assert_eq!(proxy::opt_map(Ok(Value::Null)), Ok(None));
    assert!(proxy::map(Ok(Value::Null)).is_err());
    assert!(proxy::maps(Ok(loads("[{},null]").unwrap())).is_err());
}

#[test]
fn a_report_requires_both_a_good_status_and_a_found_engine() {
    for (status, found, version, expected) in [
        ("ok", "true", r#""1.2.3""#, Some("1.2.3")),
        ("ok", "1", r#""1.2.3""#, Some("1.2.3")),
        ("stale", "true", r#""1.2.3""#, None),
        ("ok", "[]", r#""1.2.3""#, None),
        ("ok", "true", "123", None),
    ] {
        let view = loads(&format!(
            r#"{{"status":"{status}","engine":{{"found":{found},"version":{version}}}}}"#
        ))
        .unwrap();
        assert_eq!(reported_version(&view), expected);
    }
}

#[test]
fn the_store_and_classifier_read_different_gate_shapes() {
    let request = fields(r#"{"args":[{"consent":["allow","yes","extra"]}]}"#);
    let call = Call::of(&request);
    let value = call.get(0, "gates").unwrap();
    let store = call.gates(0, "gates").unwrap();
    let classify = super::vector(value);
    assert_eq!(
        store.get("consent"),
        Some(&("allow".to_owned(), "yes".to_owned()))
    );
    assert_eq!(classify.get("consent"), None);
}

#[test]
fn mixed_lists_keep_matching_items_in_order() {
    let raw = loads(r#"[["a",1,null,{},"b","\ud800","a"],false,{"k":1}]"#)
        .unwrap()
        .into_array()
        .unwrap();
    let args = super::Args(&raw);
    assert_eq!(args.words(0), ["a", "b", "a"]);
    assert_eq!(args.strings(0), ["a", "b", "a"]);
    assert_eq!(args.rows(0), [Map::new()]);
    assert!(args.words(1).is_empty());
    assert!(args.rows(2).is_empty());
    assert_eq!(args.object(2), Some(&fields(r#"{"k":1}"#)));
    assert_eq!(args.object(3), None);
}
