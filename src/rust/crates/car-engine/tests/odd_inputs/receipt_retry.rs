use super::*;

#[test]
fn pause_retries_an_unreadable_receipt_before_withdrawing() {
    let odd = Odd {
        column: "",
        value: None,
    };
    let mut script = handed(
        &odd,
        record(
            "continuation",
            "in_flight",
            vec![("queue_id", QUEUE.into())],
        ),
    );
    script.fingerprints = true;
    script.set(
        "queue_row",
        Ok(object(vec![
            ("exists", true.into()),
            ("has_marker", true.into()),
        ])),
    );
    script.set(
        "queued_rows",
        Ok(Value::Array(vec![item(&odd, &"b".repeat(64))])),
    );
    script.set("settings", Ok(object(vec![("enabled", false.into())])));
    script.set("digest", Err("StoreError"));
    let mut engine = script.engine();
    for _ in 0..2 {
        engine.plug_records(NOW);
        let calls = script.said.lock().unwrap().join(" ");
        assert!(!calls.contains("DELETE_QUEUE"), "{calls}");
        assert!(!calls.contains("handed_over"), "{calls}");
    }
    script.set("digest", Ok("a".repeat(64).as_str().into()));
    engine.plug_records(NOW);
    let calls = script.said.lock().unwrap().join(" ");
    assert!(calls.contains("handed_over"), "{calls}");
    assert!(!calls.contains("DELETE_QUEUE"), "{calls}");
}
