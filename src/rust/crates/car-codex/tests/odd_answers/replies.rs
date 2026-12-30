//! What the App Server and the engine answer: the receipt of an added message, and the checks of an engine file.
use super::*;
use car_codex::appserver::AddAnswer;
use car_codex::transport::{Backend, add_receipt, added_queue_id};

#[test]
fn an_answer_of_the_app_server_is_read_as_it_was() {
    let mut lines = Vec::new();
    let result = object(&format!(
        r#"{{"queuedSubmissionId":"{Q}","later":{{"kept":true}}}}"#
    ));
    let mut say = |name: String, value: Value| {
        lines.push(format!("{name} id {:?}", added_queue_id(&value)));
        lines.push(format!(
            "{name} result {}",
            plain(Ok(add_receipt(AddAnswer::Result(value.clone()))))
        ));
        lines.push(format!(
            "{name} error {}",
            plain(Ok(add_receipt(AddAnswer::Error(value))))
        ));
    };
    say("whole".into(), Value::Object(result.clone()));
    for key in [
        "queuedSubmissionId",
        "id",
        "queuedSubmission",
        "item",
        "_oversize",
        "code",
    ] {
        for (name, value) in odd() {
            say(
                format!("{key}={name}"),
                Value::Object(with(&result, key, &value)),
            );
        }
    }
    let error = object(r#"{"code":-32602,"message":"no"}"#);
    for code in [
        "-32600",
        "-32601",
        "-32602",
        "-32603",
        "-32601.0",
        "\"-32601\"",
    ] {
        say(
            format!("code {code}"),
            Value::Object(with(&error, "code", &Some(json(code)))),
        );
    }
    say(
        "large code".into(),
        Value::Object(with(&error, "_oversize", &Some(Value::Bool(true)))),
    );
    for text in [
        &format!(r#"{{"queuedSubmission":{{"id":"{Q}"}}}}"#),
        &format!(r#"{{"id":5,"item":{{"id":"{Q}"}}}}"#),
        &format!(r#"{{"id":"{T}","item":{{"id":"{Q}"}}}}"#),
    ] {
        say(format!("nested {text}"), json(text));
    }
    for (name, value) in odd() {
        say(format!("bare {name}"), value.unwrap_or(Value::Null));
    }
    for answer in [AddAnswer::Timeout, AddAnswer::Ended] {
        lines.push(plain(Ok(add_receipt(answer))));
    }
    held("replies", &lines);
}

/// Refused before anything is started, with the official folder a scratch one.
#[test]
fn an_engine_that_is_not_an_official_one_is_refused_as_it_was() {
    let mut backend = Backend::new(
        Arc::new(car_codex::system::Platform::new()),
        "C:\\scratch\\home",
        "C:\\scratch\\codex.exe",
        false,
        "0.6.30",
    );
    assert!(backend.last_checks().is_none());
    let checks = backend.engine_checks();
    assert_eq!(
        show(&Value::Object(checks.clone())),
        r#"{"official_location": "FAIL", "version_runs": "UNAVAILABLE", "queue_flags": "UNAVAILABLE", "version": null, "signature": null}"#
    );
    assert_eq!(backend.last_checks(), Some(checks));
    assert_eq!(
        backend.compatible(),
        Err(car_codex::Error::Adapter("unsupported_codex_location"))
    );
    for (thread, words, code) in [
        ("x", "go on", "queue_preflight_failed"),
        (A, "", "queue_preflight_failed"),
        (A, "go on", "engine_incompatible"),
    ] {
        assert_eq!(
            plain(Ok(backend.send(thread, &Value::from(words), None))),
            format!(r#"{{"outcome": "not_started", "error_code": "{code}"}}"#)
        );
    }
    assert_eq!(backend.delete_queue("x", Q), Ok(false));
    assert_eq!(
        plain(Ok(backend.usage().expect("an answer"))),
        r#"{"available": null, "reset_at": null, "limit_type": "unknown", "reason": "usage_probe_unavailable"}"#
    );
}
