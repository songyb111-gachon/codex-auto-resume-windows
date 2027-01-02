use crate::records::{changed, whole};
use crate::world::{NOW, Script};
use car_engine::py::row;
use car_machine::json::Value::{self, Float, Null};

fn follow(start: Value, submitted: Value, foreign: Option<Value>, done: Value) -> String {
    let script = Script::default();
    let followed = changed(
        whole("turn_completed", "server_5xx"),
        vec![
            ("recovery_turn_id", "recovery".into()),
            ("turn_started_at", start),
            ("submitted_at", submitted),
            ("completed_at", Float(NOW - 100_000.0)),
            ("detected_at", Float(NOW - 99_999.0)),
        ],
    );
    let mut seen = row(vec![
        ("found", true.into()),
        ("status", "completed".into()),
        ("progress", true.into()),
        ("completed_at", done),
    ]);
    if let Some(count) = foreign {
        seen.insert("foreign_user_messages".into(), count);
    }
    script.set("turn_observation", Ok(Value::Object(seen)));
    script.set("records", Ok(Value::Array(vec![Value::Object(followed)])));
    script.engine().observe_all().unwrap();
    script.said.lock().unwrap().join("\n")
}

#[test]
fn a_readable_outcome_still_wins_at_the_deadline() {
    let log = follow(
        Float(NOW - 86400.0),
        Null,
        Some(0.into()),
        Float(NOW - 500.0),
    );
    assert!(log.contains("recovered \"progress_observed\""), "{log}");
}

#[test]
fn unreadable_outcomes_expire_without_another_attempt() {
    let mut missed = Vec::new();
    for (start, submitted, count, done) in [
        (true, true, None, Null),
        (true, true, Some(Null), Null),
        (false, true, Some(0.into()), Null),
        (false, false, Some(0.into()), Null),
        (true, true, Some(0.into()), "bad".into()),
    ] {
        for age in [86399.0, 86400.0] {
            let time = Float(NOW - age);
            let log = follow(
                if start { time.clone() } else { "bad".into() },
                if submitted { time } else { Null },
                count.clone(),
                done.clone(),
            );
            if age < 86400.0 && submitted {
                assert!(log.contains("outcome_check_unavailable"), "{log}");
                assert!(!log.contains("UPDATE"), "{log}");
            } else {
                if !log.contains("outcome_unverified \"outcome_deadline\"") {
                    missed.push((start, submitted, count.clone(), done.clone(), log));
                    continue;
                }
                assert_eq!(log.matches("UPDATE").count(), 1);
                assert!(!log.contains("CLAIM"), "{log}");
            }
        }
    }
    assert!(missed.is_empty(), "{missed:?}");
}

#[test]
fn a_turn_that_kept_no_times_still_settles() {
    let log = follow(Null, Float(NOW - 60.0), Some(0.into()), Null);
    assert!(log.contains("recovered \"progress_observed\""), "{log}");
    let log = follow(Null, Float(NOW - 5.0), Some(0.into()), Null);
    assert!(!log.contains("UPDATE"), "{log}");
}

fn assert_deferred(script: Script) {
    let mut engine = script.engine();
    let result = engine.collect().and_then(|()| engine.collect());
    let log = script.said.lock().unwrap().join("\n");
    assert!(!log.contains("REGISTER("), "{log}");
    assert!(log.contains("passed_over("), "{result:?} {log}");
    // Said for the turn once, not at every look.
    let said = log.matches("detection_unavailable_no_submission").count();
    assert_eq!(said, 1, "{log}");
    result.unwrap();
}

#[test]
fn a_bad_reset_hint_defers_only_that_detection() {
    let odd = crate::Odd {
        column: "",
        value: None,
    };
    let script = crate::detection::listing(&odd, "usage_limit", vec![]);
    script.set(
        "reset_hint",
        Ok(crate::world::object(vec![("reset_at", "bad".into())])),
    );
    assert_deferred(script);
}

#[test]
fn an_unreadable_age_does_not_end_detection() {
    let odd = crate::Odd {
        column: "",
        value: None,
    };
    let script = crate::detection::listing(
        &odd,
        "unknown",
        vec![("completed_at", "bad".into()), ("admissible", true.into())],
    );
    script.set("detect", Ok(Null));
    assert_deferred(script);
}

#[test]
fn an_undated_failure_does_not_hide_the_next_snapshot() {
    check_snapshots("");
    check_snapshots("folder");
}

#[test]
fn a_failure_without_a_folder_key_does_not_end_the_look() {
    let odd = crate::Odd {
        column: "",
        value: None,
    };
    let mut script =
        crate::detection::listing(&odd, "server_5xx", vec![("completed_at", "bad".into())]);
    script.home = "folder".into();
    assert_deferred(script);
}

#[test]
fn an_unkeyable_offer_does_not_end_the_look() {
    let odd = crate::Odd {
        column: "",
        value: None,
    };
    let mut script = crate::detection::listing(
        &odd,
        "unknown",
        vec![("completed_at", "bad".into()), ("admissible", true.into())],
    );
    script.home = "folder".into();
    script.set("detect", Ok(Null));
    assert_deferred(script);
}

fn check_snapshots(home: &str) {
    let odd = crate::Odd {
        column: "",
        value: None,
    };
    let mut script = crate::detection::listing(&odd, "unknown", vec![]);
    script.home = home.into();
    script.set("detect", Ok(Null));
    script.set("corroborates", Ok(true.into()));
    let failure = |thread: &str, at| {
        Value::Object(changed(
            whole("waiting_retry", "unknown"),
            vec![
                ("thread_id", thread.into()),
                ("interruption_id", thread.into()),
                ("completed_at", at),
                (
                    "shape",
                    car_policy::classify::failures::shape(&"weeklyLimitReached".into(), &Null),
                ),
            ],
        ))
    };
    script.set(
        "latest_failures",
        Ok(Value::Array(vec![
            failure("first", "bad".into()),
            failure("second", Float(NOW - 40.0)),
        ])),
    );
    script.set(
        "failure_snapshot",
        Ok(crate::world::object(vec![
            ("limit_type", "codex:primary".into()),
            ("reset_at", Float(NOW + 100.0)),
        ])),
    );
    let result = script.engine().collect();
    let log = script.said.lock().unwrap().join("\n");
    assert!(!log.contains("failure_snapshot(first,"), "{log}");
    assert!(log.contains("failure_snapshot(second,"), "{result:?} {log}");
    assert_eq!(log.matches("REGISTER(").count(), 1, "{log}");
    let said = log.matches("detection_unavailable_no_submission").count();
    assert_eq!(said, 1, "{log}");
    result.unwrap();
}

#[test]
fn an_unreadable_record_leaves_only_its_own_request_pending() {
    use crate::world::{KEY, object};
    let script = Script::default();
    script.set("settings", Ok(object(vec![("enabled", false.into())])));
    script.set(
        "usage_checks_asked",
        Ok(object(vec![("damaged", Float(NOW)), (KEY, Float(NOW))])),
    );
    script
        .current
        .lock()
        .unwrap()
        .replace(whole("waiting_reset", "usage_limit"));
    script.set(
        "get other",
        Err(car_machine::lax::FaultKind::WrongKind.class()),
    );
    script.engine().tick().unwrap();
    let log = script.said.lock().unwrap().join("\n");
    assert!(log.contains("get(damaged)"), "{log}");
    assert!(!log.contains("USAGE_TAKEN(damaged)"));
    assert!(
        log.contains(&format!("USAGE_NOT_CHECKED({KEY},paused)")),
        "{log}"
    );
}

#[test]
fn the_last_retry_delay_still_applies_at_the_counter_limit() {
    let delay = |count: i64| {
        let script = Script {
            settings: row(vec![("retry_timing", "custom".into())]),
            ..Script::default()
        };
        let parent = changed(
            whole("resumed", "server_5xx"),
            vec![
                ("recovery_turn_id", "turn".into()),
                ("recovery_attempts", count.into()),
            ],
        );
        script.set("claimed", Ok(Value::Array(vec![Value::Object(parent)])));
        script
            .engine()
            .detection_wait("server_5xx", "thread", "turn", None, &Null)
    };
    let ordinary = delay(10).unwrap();
    assert_eq!(delay(i64::MAX), Ok(ordinary));
}

#[test]
fn a_legacy_count_at_the_limit_still_reaches_registration() {
    let odd = crate::Odd {
        column: "",
        value: None,
    };
    for (count, expected) in [(3, 4), (i64::MAX - 1, i64::MAX), (i64::MAX, i64::MAX)] {
        let child = changed(
            whole("waiting_retry", "server_5xx"),
            vec![
                ("interruption_id", "child".into()),
                ("turn_id", "child".into()),
            ],
        );
        let script = crate::records::ready(&odd, child.clone());
        script.current.lock().unwrap().take();
        script.set(
            "latest_failures",
            Ok(Value::Array(vec![Value::Object(child.clone())])),
        );
        script.set("detect", Ok(Value::Object(child)));
        script.set("turn_progress", Ok(false.into()));
        let parent = changed(
            whole("resumed", "server_5xx"),
            vec![
                ("no_progress_count", count.into()),
                ("recovery_turn_id", "other".into()),
            ],
        );
        script.set("claimed", Ok(Value::Array(vec![Value::Object(parent)])));
        script.set("progress", Ok(Value::Object(Default::default())));
        script.engine().collect().unwrap();
        let log = script.said.lock().unwrap().join("\n");
        assert!(
            log.contains(&format!("legacy_carry: Int({expected})")),
            "{log}"
        );
    }
}

#[test]
fn a_bad_claim_time_does_not_hide_a_duplicate() {
    let check = |claimed: Value, submitted: Value| {
        let script = Script::default();
        *script.plug.lock().unwrap() = Some(Default::default());
        let sent = |id: &str, claimed, submitted| {
            Value::Object(changed(
                whole("turn_started", "server_5xx"),
                vec![
                    ("interruption_id", id.into()),
                    ("thread_id", id.into()),
                    (
                        "gate_eval",
                        r#"{"submission_safe":["PASS","resend"]}"#.into(),
                    ),
                    ("last_claim_at", claimed),
                    ("submitted_at", submitted),
                ],
            ))
        };
        let recent = Float(NOW - 30.0);
        script.set(
            "records",
            Ok(Value::Array(vec![
                sent("first", claimed, submitted),
                sent("second", recent.clone(), recent),
            ])),
        );
        script.set(
            "marker_rows",
            Ok(Value::Array(vec![Value::Object(Default::default()); 2])),
        );
        script.engine().watch_resent().unwrap();
        let log = script.said.lock().unwrap().join("\n");
        assert!(log.contains("UPDATE(second,"), "{log}");
        (
            log.contains("UPDATE(first,"),
            log.contains("reconciliation_unavailable"),
        )
    };
    let day = 86_400.0;
    for (claimed, submitted, found, said) in [
        (Float(NOW - 30.0), Null, true, false),
        (Float(NOW - 2.0 * day), Null, false, false),
        ("bad".into(), Float(NOW - 30.0), true, false),
        (Null, Float(NOW - 30.0), true, false),
        ("bad".into(), Float(NOW - 2.0 * day), false, false),
        ("bad".into(), "bad".into(), false, true),
    ] {
        let seen = check(claimed.clone(), submitted.clone());
        assert_eq!(seen, (found, said), "{claimed:?} {submitted:?}");
    }
}

#[test]
fn a_bad_completion_time_costs_only_its_own_notice() {
    let failure = |id: &str, done: Value| {
        car_scheduler::TurnRow::from_row(changed(
            whole("terminal_failure", "terminal_auth"),
            vec![("interruption_id", id.into()), ("completed_at", done)],
        ))
    };
    let notices = |done, home: &str| {
        let script = Script {
            home: home.into(),
            settings: row(vec![
                ("notifications", true.into()),
                ("notify_needs_you", true.into()),
                ("notify_needs_you_auth", true.into()),
                ("stall_after", "m30".into()),
            ]),
            ..Script::default()
        };
        script.set("NOTICE", Ok(true.into()));
        script.set("stalled_turns", Ok(Value::Array(vec![])));
        let failures = [
            failure("first", Float(NOW - 40.0)),
            failure("middle", done),
            failure("last", Float(NOW - 20.0)),
        ];
        script.engine().tell_needs_you(&failures, NOW - 5000.0);
        script.said.lock().unwrap().join("\n")
    };
    let ordinary = notices(Null, "");
    assert!(
        ordinary.contains("NOTICE(first,thread,terminal_auth)"),
        "{ordinary}"
    );
    assert!(
        ordinary.contains("NOTICE(last,thread,terminal_auth)"),
        "{ordinary}"
    );
    assert!(ordinary.contains("stalled_turns()"), "{ordinary}");
    assert_eq!(ordinary.matches("NOTICE(").count(), 2);
    assert_eq!(ordinary.matches("needs_you_unavailable").count(), 1);
    assert_eq!(notices("bad".into(), ""), ordinary);
    let huge = car_machine::json::from_str(&"9".repeat(400)).unwrap();
    assert_eq!(notices(huge, "folder"), notices(Null, "folder"));
}

fn wake(column: &str, damaged: bool, retry: f64) -> (Result<i64, &'static str>, String) {
    let script = Script {
        settings: row(vec![("ask_after_sleep_minutes", "m30".into())]),
        ..Script::default()
    };
    let due = |key: &str| {
        changed(
            whole("waiting_retry", "server_5xx"),
            vec![
                ("interruption_id", key.into()),
                ("next_retry_at", Float(retry)),
            ],
        )
    };
    let mut first = due("first");
    first.shift_remove(column);
    if damaged {
        first.insert(column.into(), "bad".into());
    }
    script.set(
        "records",
        Ok(Value::Array(vec![
            Value::Object(first),
            Value::Object(due("second")),
        ])),
    );
    script.set("retried_at", Ok(true.into()));
    script.set("HOLD_WAITING", Ok(1.into()));
    let held = script
        .engine()
        .after_sleep(NOW - 9000.0, 8900.0, NOW - 100.0);
    let held = held.map_err(|fault| fault.class());
    (held, script.said.lock().unwrap().join("\n"))
}

#[test]
fn wake_checks_damaged_times_like_missing_times_and_holds_the_other_record() {
    for retry in [NOW - 5000.0, NOW - 5.0] {
        for column in ["reset_at", "not_before", "next_retry_at"] {
            let ordinary = wake(column, false, retry);
            assert_eq!(ordinary.0, Ok(1));
            let keys = if column == "next_retry_at" {
                "second"
            } else {
                "first+second"
            };
            assert!(
                ordinary
                    .1
                    .contains(&format!("HOLD_WAITING({keys},after_sleep)")),
                "{ordinary:?}"
            );
            assert_eq!(wake(column, true, retry), ordinary, "{column}");
        }
    }
}

#[test]
fn a_takeover_that_cannot_be_read_holds_the_next_failure_and_is_said_once() {
    let odd = crate::Odd {
        column: "",
        value: None,
    };
    for (state, error) in [
        ("outcome_unverified", "outcome_deadline"),
        ("outcome_unverified", "stale_turn_row"),
        ("queued", "ambiguous_receipt"),
    ] {
        for (count, registered, said) in [(None, 0, 1), (Some(2), 1, 0), (Some(0), 1, 0)] {
            let child = vec![
                ("interruption_id", "child".into()),
                ("turn_id", "child".into()),
            ];
            let script = crate::detection::listing(&odd, "server_5xx", child);
            let parent = changed(
                whole(state, "server_5xx"),
                vec![
                    ("submitted_at", Float(NOW - 90_000.0)),
                    ("last_error", error.into()),
                ],
            );
            script.set("chain_parent", Ok(Value::Object(parent)));
            let mut seen = row(vec![("found", true.into())]);
            if let Some(count) = count {
                seen.insert("foreign_user_messages".into(), count.into());
            }
            script.set("turn_observation", Ok(Value::Object(seen)));
            let mut engine = script.engine();
            engine.collect().unwrap();
            if registered == 0 {
                engine.collect().unwrap();
            }
            let log = script.said.lock().unwrap().join("\n");
            assert_eq!(log.matches("REGISTER(").count(), registered, "{log}");
            assert_eq!(
                log.matches("outcome_check_unavailable").count(),
                said,
                "{log}"
            );
            assert_eq!(
                log.contains("user_joined"),
                count == Some(2),
                "{state} {error} {log}"
            );
        }
    }
}
