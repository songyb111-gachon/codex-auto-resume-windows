use super::*;

#[test]
fn pause_requires_matching_words_on_the_second_read() {
    let odd = Odd {
        column: "",
        value: None,
    };
    let kept = "a".repeat(64);
    for (case, second) in [
        ("marker gone", Ok(Value::Array(vec![]))),
        (
            "words never kept",
            Ok(Value::Array(vec![item(&odd, &kept)])),
        ),
        (
            "multiple texts",
            Ok(Value::Array(vec![object(vec![
                ("id", QUEUE.into()),
                ("words_hash", Null),
            ])])),
        ),
        ("unreadable", Err("SourceError")),
        ("unchanged", Ok(Value::Array(vec![item(&odd, &kept)]))),
    ] {
        let mut script = handed(
            &odd,
            record(
                "continuation",
                "in_flight",
                vec![("queue_id", QUEUE.into())],
            ),
        );
        script.fingerprints = true;
        let known = if case == "words never kept" {
            Null
        } else {
            kept.as_str().into()
        };
        script.set("digest", Ok(known));
        script.set(
            "queue_row",
            Ok(object(vec![
                ("exists", true.into()),
                ("has_marker", true.into()),
            ])),
        );
        script.set("queued_rows", second);
        script.set("settings", Ok(object(vec![("enabled", false.into())])));
        script.engine().plug_records(NOW);
        let calls = script.said.lock().unwrap().join(" ");
        assert!(calls.contains("queued_rows"), "{calls}");
        assert_eq!(
            calls.contains("DELETE_QUEUE"),
            ["unchanged", "words never kept"].contains(&case),
            "{case}: {calls}"
        );
        // One that left the queue between the two reads may be running: the next look says which.
        assert_eq!(
            calls.contains("handed_over"),
            case == "multiple texts",
            "{case}: {calls}"
        );
    }
}
