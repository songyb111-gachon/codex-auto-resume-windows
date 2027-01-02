mod twin_common;

use car_control::ownreport::{document, evidence};
use car_machine::json::{Map, Str, Value, from_str};

const VERSION: &str = "codex-cli 0.153.4";
const PRIVATE: &str = "C:\\Users\\ExampleUser\\private";

fn parse(text: &str) -> Value {
    from_str(text).unwrap()
}

fn set(value: &mut Value, name: &str, field: Value) {
    let Value::Object(object) = value else {
        panic!("expected object");
    };
    object.insert(Str::from(name), field);
}

fn child<'a>(value: &'a mut Value, name: &str) -> &'a mut Value {
    let Value::Object(object) = value else {
        panic!("expected object");
    };
    object.get_mut(name).unwrap()
}

fn gold() -> Value {
    let frozen = parse(include_str!(
        "../../../../../tests/golden/bridge/own-report.json"
    ));
    let Value::Array(cases) = document::at(&frozen, "cases") else {
        panic!("expected cases");
    };
    document::at(document::at(&cases[1], "reply"), "result").clone()
}

fn text(value: &Value) -> &str {
    let Value::Str(text) = value else {
        panic!("expected text");
    };
    text.as_str().unwrap()
}

fn report() -> Value {
    parse(text(document::at(&gold(), "text")))
}

#[test]
fn ordinary_report_and_dashboard_match_every_frozen_byte() {
    let expected = gold();
    let report = report();
    assert_eq!(
        document::check(&report).unwrap().as_bytes(),
        text(document::at(&expected, "text")).as_bytes(),
    );
    assert_eq!(
        document::encode(&document::written(&report).unwrap()).unwrap(),
        document::encode(&expected).unwrap(),
    );
}

#[test]
fn an_ordinary_home_writes_the_whole_report_to_the_dashboard_and_bundle() {
    let made = twin_common::made("ownreport-bytes");
    car_control::commands::run(
        &made.control,
        car_control::bridge::Command::Status,
        &Map::new(),
    )
    .unwrap();

    let mut expected_doc = report();
    let Value::Array(versions) = document::at(&expected_doc, "versions") else {
        panic!("expected engine versions");
    };
    let checks = document::at(document::at(&versions[0], "body"), "local_checks");
    let Value::Array(covers) = document::at(checks, "covers") else {
        panic!("expected covered checks");
    };
    let capabilities = covers.iter().map(|name| {
        (
            Str::from(text(name)),
            parse(r#"{"reason":"local_checks_passed"}"#),
        )
    });
    let mut watcher = parse(r#"{"status":"ok","engine":{"version":"codex-cli 0.153.4"}}"#);
    set(
        &mut watcher,
        "capabilities",
        Value::Object(capabilities.collect()),
    );
    *made.host.view.lock().unwrap() = watcher;

    set(
        &mut expected_doc,
        "recorded_at",
        "2026-09-21T14:13:20Z".into(),
    );
    set(&mut expected_doc, "product_version", "0.6.27-alpha".into());
    set(&mut expected_doc, "windows", Value::Null);
    set(
        child(child(&mut expected_doc, "left_out"), "unplaced"),
        "no_engine_line_before",
        0.into(),
    );
    let expected = document::written(&expected_doc).unwrap();
    let observed = made.control.own_report().unwrap();
    assert_eq!(
        document::encode(&observed).unwrap(),
        document::encode(&expected).unwrap(),
    );

    let bundle = made.control.own_report_for_bundle().unwrap();
    let bundle_expected = Value::Object(Map::from_iter([
        (
            Str::from("sha256"),
            document::at(&expected, "sha256").clone(),
        ),
        (Str::from("bytes"), document::at(&expected, "bytes").clone()),
        (Str::from("report"), expected_doc),
    ]));
    assert_eq!(
        document::encode(&bundle).unwrap(),
        document::encode(&bundle_expected).unwrap(),
    );
}

fn rejects(mut edit: impl FnMut(&mut Value)) {
    let mut report = report();
    edit(&mut report);
    assert_eq!(
        document::check(&report),
        Err(document::Fault::Error("DocumentError"))
    );
}

#[test]
fn refuses_an_engine_path() {
    rejects(|report| set(child(report, "engine"), "current", Value::from(PRIVATE)));
}

#[test]
fn refuses_a_name_in_the_source() {
    rejects(|report| set(child(report, "engine"), "from", Value::from("Avery")));
}

#[test]
fn refuses_a_path_in_the_windows_build() {
    rejects(|report| set(report, "windows", Value::from(PRIVATE)));
}

#[test]
fn refuses_a_name_in_the_product_version() {
    rejects(|report| set(report, "product_version", Value::from("Avery")));
}

#[test]
fn refuses_a_name_in_the_timestamp() {
    rejects(|report| set(report, "recorded_at", Value::from("Avery")));
}

#[test]
fn refuses_an_overlong_count() {
    rejects(|report| set(child(report, "left_out"), "hidden", Value::from(1_000_001)));
}

#[test]
fn refuses_an_unknown_envelope_field() {
    rejects(|report| set(report, "extra", Value::from(PRIVATE)));
}

fn body(row: Value, watcher: Value) -> String {
    let Value::Object(row) = &row else {
        panic!("expected row");
    };
    let found = evidence::body(
        VERSION,
        std::slice::from_ref(row),
        &[],
        Some(&watcher),
        &[None],
    )
    .unwrap();
    document::encode(&found).unwrap()
}

#[test]
fn every_unproved_record_word_is_hidden_in_the_whole_body() {
    let expected = parse(
        r#"{"detected_at":1700000000,"category":"other","state":"other","last_error":"other","recovery_turn_status":"other"}"#,
    );
    let empty = parse("{}");
    let expected = body(expected, empty.clone());
    for odd in [
        Value::from(PRIVATE),
        Value::from("Avery"),
        Value::Bool(true),
        Value::from("x".repeat(4096).as_str()),
        car_machine::compat::loads(r#""\ud800""#).unwrap(),
    ] {
        let mut row = parse(r#"{"detected_at":1700000000}"#);
        for name in ["category", "state", "last_error", "recovery_turn_status"] {
            set(&mut row, name, odd.clone());
        }
        let mut watcher = parse(r#"{"engine_present": {}}"#);
        set(child(&mut watcher, "engine_present"), "reason", odd);
        assert_eq!(body(row, watcher), expected);
    }
    assert_eq!(
        body(parse(r#"{"detected_at":1700000000}"#), empty.clone()),
        body(
            parse(
                r#"{"detected_at":1700000000,"category":null,"state":null,"last_error":null,"recovery_turn_status":null}"#
            ),
            empty
        ),
    );
}
