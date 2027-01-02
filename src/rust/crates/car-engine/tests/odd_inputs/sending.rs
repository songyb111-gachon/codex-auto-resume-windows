//! A record that falls due: the guards, the relaxations, the waits it may end in, and the routes past the app.
use crate::records::{changed, ready, whole};
use crate::world::{NOW, Script, object};
use crate::{Table, classed, told, value};
use car_engine::Row;
use car_engine::py::row;
use car_machine::json::Value::{self, Null};
use car_policy::plug::Alternative;
use std::collections::BTreeMap;

const ROW: &[&str] = &[
    "row.interruption_id",
    "row.thread_id",
    "row.state",
    "row.category",
    "row.home_key",
    "row.hold",
    "row.cancel_requested",
    "row.next_retry_at",
    "row.reset_at",
    "row.not_before",
    "row.objection_at",
    "row.usage_probe_at",
    "row.last_error",
    "row.gate_eval",
    "row.task_print",
    "row.detected_at",
    "row.chain_origin_id",
    "row.marker",
    "row.attempt_count",
    "row.recovery_attempts",
];

fn attempt(script: Script, due: &Row) -> (Script, car_machine::pyval::Py<String>) {
    let answer = script.engine().attempt(due);
    (script, told(answer))
}

fn answering(script: &Script, words: &[(&'static str, Alternative)]) {
    *script.plug.lock().unwrap() = Some(BTreeMap::from_iter(words.iter().copied()));
}

#[test]
fn a_due_record_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let session = ["session.enabled", "session.observe_only"];
    table.case("a server failure", &[ROW, &session].concat(), |odd| {
        let due = whole("waiting_retry", "server_5xx");
        attempt(ready(odd, due.clone()), &odd.put("row", due))
    });
    table.case(
        "observe only",
        &["row.hold", "row.last_error", "row.interruption_id"],
        |odd| {
            let due = whole("waiting_retry", "server_5xx");
            let script = ready(odd, due.clone());
            let watching = vec![("enabled", true.into()), ("observe_only", true.into())];
            script.set("settings", Ok(object(watching)));
            script.set("WOULD_SEND", Ok(true.into()));
            attempt(script, &odd.put("row", due))
        },
    );
    for (title, mode) in [
        ("the task changed, held", "hold"),
        ("the task changed, told", "tell"),
    ] {
        table.case(
            title,
            &[
                "row.task_print",
                "row.interruption_id",
                "facts",
                "facts.print",
                "row.thread_id",
            ],
            |odd| {
                let print = "a".repeat(64);
                let due = changed(
                    whole("waiting_retry", "server_5xx"),
                    vec![("task_print", print.as_str().into())],
                );
                let mut script = ready(odd, due.clone());
                script.settings = row(vec![("task_changed_guard", mode.into())]);
                script.set("HOLD_CHANGED", Ok(true.into()));
                let now = row(vec![("print", "b".repeat(64).as_str().into())]);
                script.set("task_facts", odd.answer("facts", now));
                attempt(script, &odd.put("row", due))
            },
        );
    }
    table.case(
        "an objection window",
        &[
            "row.objection_at",
            "row.not_before",
            "row.objection_until",
            "row.state",
            "row.last_error",
            "tier",
        ],
        |odd| {
            let due = whole("waiting_retry", "server_5xx");
            let script = ready(odd, due.clone());
            script.set("thread_tier", odd.whole("tier", "objection_window".into()));
            script.set("OBJECTION", Ok(true.into()));
            attempt(script, &odd.put("row", due))
        },
    );
    table.case(
        "postponed by a person",
        &[
            "row.not_before",
            "row.gate_eval",
            "row.last_error",
            "row.state",
            "row.objection_until",
            "row.usage_probe_at",
        ],
        |odd| {
            let due = changed(
                whole("waiting_retry", "server_5xx"),
                vec![
                    ("not_before", Value::Float(NOW + 600.0)),
                    ("usage_probe_at", Value::Float(NOW - 9.0)),
                ],
            );
            attempt(ready(odd, due.clone()), &odd.put("row", due))
        },
    );
    let refusals: [(&str, &str, &[&str]); 7] = [
        (
            "attempt_budget",
            "daily_submission_cap",
            &["claims", "row.thread_id"],
        ),
        (
            "attempt_budget",
            "thread_submission_cooldown",
            &["row.state"],
        ),
        (
            "attempt_budget",
            "capacity_window",
            &["row.state", "row.last_error"],
        ),
        (
            "no_progress_budget",
            "no_progress",
            &[
                "row.state",
                "row.last_error",
                "row.budget_resets",
                "row.attempt_count",
            ],
        ),
        ("schedule", "waiting_reset", &["row.reset_at"]),
        (
            "submission_safe",
            "other_recovery_in_flight",
            &["row.state"],
        ),
        ("submission_safe", "held", &["row.state", "row.last_error"]),
    ];
    for (gate, reason, columns) in refusals {
        table.case(
            &format!("the claim refused at {gate}, {reason}"),
            columns,
            |odd| {
                let due = whole("waiting_retry", "server_5xx");
                let script = ready(odd, due.clone());
                script.set("CLAIM", Ok(Value::Array(vec![gate.into(), reason.into()])));
                // The first look at the claims finds none; the refusal reads them again.
                if odd.column == "claims" {
                    let claims = Value::Array(vec![
                        Value::Float(NOW - 86_000.0),
                        odd.value.clone().unwrap_or(Null),
                        Value::Float(NOW - 86_100.0),
                    ]);
                    script.set("recent_claims", Ok(claims));
                }
                attempt(script, &odd.put("row", due))
            },
        );
    }
    table.holds("due.txt", include_str!("due.txt"));
}

#[test]
fn a_relaxed_record_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let chain = [
        "row.category",
        "row.state",
        "row.last_error",
        "row.interruption_id",
        "row.chain_origin_id",
        "row.detected_at",
        "row.reset_at",
        "origin.detected_at",
    ];
    for (title, category, word) in [
        ("capacity again", "server_5xx", Alternative::Capacity),
        (
            "a verified reset",
            "usage_limit",
            Alternative::VerifiedReset,
        ),
        ("an unknown failure admitted", "unknown", Alternative::Admit),
        ("held at its failure", "server_5xx", Alternative::Hold),
        ("an unknown failure held", "unknown", Alternative::Hold),
    ] {
        table.case(title, &chain, |odd| {
            let due = changed(
                whole("waiting_retry", category),
                vec![
                    ("chain_origin_id", "origin".into()),
                    ("reset_at", Value::Float(NOW - 100.0)),
                ],
            );
            let script = ready(odd, due.clone());
            answering(&script, &[("gate", word)]);
            let origin = changed(due.clone(), vec![("interruption_id", "origin".into())]);
            script.set("get other", Ok(Value::Object(odd.put("origin", origin))));
            attempt(script, &odd.put("row", due))
        });
    }
    table.case(
        "an unknown failure with no plug",
        &["row.category", "row.state"],
        |odd| {
            let due = whole("waiting_retry", "unknown");
            attempt(ready(odd, due.clone()), &odd.put("row", due))
        },
    );
    let waits = [
        "row.state",
        "row.category",
        "row.interruption_id",
        "row.reset_at",
        "row.next_retry_at",
        "row.not_before",
        "row.hold",
        "row.usage_probe_at",
        "row.attempt_count",
        "row.recovery_attempts",
    ];
    for (title, word) in [
        ("usage looked at early", Alternative::Early),
        ("a person's Send now before the reset", Alternative::SendNow),
        ("held at its schedule", Alternative::Hold),
    ] {
        table.case(title, &waits, |odd| {
            let due = changed(
                whole("waiting_reset", "usage_limit"),
                vec![
                    ("reset_at", Value::Float(NOW + 900.0)),
                    ("next_retry_at", Value::Float(NOW + 930.0)),
                    ("recovery_attempts", 99.into()),
                ],
            );
            let script = ready(odd, due.clone());
            answering(&script, &[("schedule", word)]);
            script.set("early_check_asked", Ok(true.into()));
            attempt(script, &odd.put("row", due))
        });
    }
    table.case("a person's Send now", &waits, |odd| {
        let due = changed(
            whole("waiting_retry", "server_5xx"),
            vec![
                ("next_retry_at", Value::Float(NOW + 930.0)),
                ("not_before", Value::Float(NOW + 930.0)),
            ],
        );
        let script = ready(odd, due.clone());
        answering(&script, &[("schedule", Alternative::SendNow)]);
        attempt(script, &odd.put("row", due))
    });
    table.case(
        "early, and none is left",
        &["row.interruption_id", "row.usage_probe_at"],
        |odd| {
            let due = changed(
                whole("waiting_reset", "usage_limit"),
                vec![("next_retry_at", Value::Float(NOW + 930.0))],
            );
            let script = ready(odd, due.clone());
            answering(&script, &[("schedule", Alternative::Early)]);
            script.set("loaded", Ok("notLoaded".into()));
            attempt(script, &odd.put("row", due))
        },
    );
    table.holds("relaxed.txt", include_str!("relaxed.txt"));
}

#[test]
fn a_usage_wait_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let columns = [
        "row.reset_at",
        "row.usage_probe_at",
        "row.usage_unavailable_seconds",
        "row.category",
        "row.last_error",
        "reading",
        "reading.available",
        "reading.reset_at",
        "reading.windows",
        "window.reset_at",
        "window.used_percent",
        "window",
    ];
    for (title, known, whole_reset) in [
        ("no reset is known", Null, Null),
        ("a reset is behind", Value::Float(NOW - 300_000.0), Null),
        (
            "a later reset is read",
            Value::Float(NOW - 50.0),
            Value::Float(NOW + 700.0),
        ),
    ] {
        table.case(title, &columns, |odd| {
            let due = changed(
                whole("waiting_poll", "usage_limit"),
                vec![
                    ("reset_at", known.clone()),
                    ("usage_probe_at", Value::Float(NOW - 60.0)),
                ],
            );
            let script = ready(odd, due.clone());
            let window = row(vec![
                ("reset_at", Value::Float(NOW + 300.0)),
                ("used_percent", 100.into()),
            ]);
            let windows = match odd.answer("window", window) {
                // A reset no window names leaves the row's own.
                Ok(window) if odd.column.starts_with("window") => vec![window],
                _ => Vec::new(),
            };
            let reading = row(vec![
                ("available", false.into()),
                ("reset_at", whole_reset.clone()),
                ("windows", Value::Array(windows)),
            ]);
            script.set("usage", odd.answer("reading", reading));
            attempt(script, &odd.put("row", due))
        });
    }
    table.case(
        "offline",
        &["row.usage_probe_at", "row.interruption_id", "network"],
        |odd| {
            let due = whole("waiting_retry", "server_5xx");
            let mut script = ready(odd, due.clone());
            script.settings = row(vec![("wait_for_network", true.into())]);
            script.set("connectivity", odd.whole("network", false.into()));
            attempt(script, &odd.put("row", due))
        },
    );
    table.holds("usage_wait.txt", include_str!("usage_wait.txt"));
}

#[test]
fn a_route_past_the_app_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let claim = [
        "claim.state",
        "claim.interruption_id",
        "claim.thread_id",
        "claim.marker",
        "claim.cancel_requested",
        "claim.recovery_client_id",
        "claim.submitted_at",
        "claim.category",
    ];
    let columns = [
        "app",
        "loaded",
        "holder",
        "row.thread_id",
        "row.interruption_id",
        "row.recovery_client_id",
        "row.marker",
        "resumed",
        "resumed.outcome",
        "resumed.turn_id",
        "resumed.error_code",
    ];
    let ran = "019f0000-0000-7000-8000-000000000001";
    for (title, outcome, app, delivery) in [
        ("a plugged route accepted", "accepted", "app".into(), None),
        (
            "a plugged route ran the turn",
            "ran",
            "app".into(),
            Some(Alternative::Silent),
        ),
        ("a plugged route not started", "not_started", Null, None),
    ] {
        table.case(title, &[&columns[..], &claim].concat(), |odd| {
            let due = whole("waiting_retry", "server_5xx");
            let script = ready(odd, due.clone());
            let mut words = vec![("unloaded", Alternative::Hold)];
            words.extend(delivery.map(|word| ("delivery", word)));
            answering(&script, &words);
            script.set("app_identity", odd.whole("app", app.clone()));
            script.set("loaded", odd.whole("loaded", "notLoaded".into()));
            script.set("holder", odd.whole("holder", "none".into()));
            script.set("CORRELATE", Ok(true.into()));
            let answer = row(vec![
                ("outcome", outcome.into()),
                ("turn_id", ran.into()),
                ("error_code", "engine_incompatible".into()),
            ]);
            script.set("RESUME", odd.answer("resumed", answer));
            let sent = changed(
                whole("submitting", "server_5xx"),
                vec![("submitted_at", Value::Float(NOW))],
            );
            *script.later.lock().unwrap() = Some(odd.put("claim", sent));
            attempt(script, &odd.put("row", due))
        });
    }
    for (title, loaded, word) in [
        (
            "queued for when it is opened",
            "notLoaded",
            Alternative::QueueForOpen,
        ),
        (
            "sent to the session that holds it",
            "elsewhere",
            Alternative::ToSession,
        ),
    ] {
        let columns = [
            "holding",
            "loaded",
            "row.thread_id",
            "claim.gate_eval",
            "claim.submitted_at",
            "claim.thread_id",
        ];
        table.case(title, &columns, |odd| {
            let due = whole("waiting_retry", "server_5xx");
            let script = ready(odd, due.clone());
            answering(&script, &[("unloaded", word)]);
            script.set("loaded", odd.whole("loaded", loaded.into()));
            let held = Value::Array(vec![7.into(), Value::Float(1.5), "1.2.3".into()]);
            script.set("session_holder", odd.whole("holding", held));
            let sent = changed(
                whole("submitting", "server_5xx"),
                vec![
                    ("submitted_at", Value::Float(NOW)),
                    (
                        "gate_eval",
                        r#"{"thread_available":["pass","session"]}"#.into(),
                    ),
                ],
            );
            *script.later.lock().unwrap() = Some(odd.put("claim", sent));
            attempt(script, &odd.put("row", due))
        });
    }
    table.holds("routes.txt", include_str!("routes.txt"));
}

#[test]
fn a_wait_to_be_opened_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let gates = |word: &str| format!(r#"{{"thread_available":["PASS","{word}"]}}"#);
    let columns = [
        "row.state",
        "row.queue_id",
        "row.gate_eval",
        "row.interruption_id",
        "row.thread_id",
        "row.first_queued_at",
        "row.submitted_at",
        "row.cancel_requested",
        "loaded",
        "session.enabled",
        "session.observe_only",
    ];
    table.case("queued until it is opened", &columns, |odd| {
        let queued = changed(
            whole("queued", "server_5xx"),
            vec![
                ("queue_id", "queue".into()),
                ("gate_eval", gates("plugged").as_str().into()),
                ("submitted_at", Value::Float(NOW - 60.0)),
            ],
        );
        let script = ready(odd, queued.clone());
        answering(&script, &[("unloaded", Alternative::QueueForOpen)]);
        let queued = odd.put("row", queued);
        script.set(
            "records",
            Ok(Value::Array(vec![Value::Object(queued.clone())])),
        );
        let mut engine = script.engine();
        let loaded = odd.whole("loaded", "notLoaded".into()).unwrap_or(Null);
        let for_open = classed(car_engine::Engine::for_open(&queued));
        let why = classed(engine.open_reason(&queued, &loaded, NOW));
        let kept = classed(engine.observe_projections());
        let rests = classed(engine.for_open_rests(&queued));
        (
            script,
            Ok(format!("{for_open:?} {why:?} {kept:?} {rests:?}")),
        )
    });
    let columns = [
        "row.state",
        "row.gate_eval",
        "row.interruption_id",
        "row.thread_id",
        "row.submitted_at",
        "loaded",
        "holding",
        "holder",
    ];
    for (title, plugged, ago) in [
        ("sent to a session", true, 10.0),
        ("sent to a session long ago", true, 90_000.0),
        ("sent to a session, the plug gone", false, 90_000.0),
    ] {
        table.case(title, &columns, |odd| {
            let sent = changed(
                whole("queued", "server_5xx"),
                vec![
                    ("gate_eval", gates("session").as_str().into()),
                    ("submitted_at", Value::Float(NOW - ago)),
                ],
            );
            let script = ready(odd, sent.clone());
            if plugged {
                answering(&script, &[]);
            }
            let held = Value::Array(vec![7.into(), Value::Float(1.5)]);
            script.set("session_holder", odd.whole("holding", held));
            script.set("holder", odd.whole("holder", "none".into()));
            let sent = odd.put("row", sent);
            let loaded = odd.whole("loaded", "elsewhere".into()).unwrap_or(Null);
            let why = script.engine().session_reason(&sent, &loaded, NOW);
            let ours = car_engine::Engine::to_session(&sent);
            (script, Ok(format!("{ours} {why:?}")))
        });
    }
    table.holds("opened.txt", include_str!("opened.txt"));
}

#[test]
fn a_detection_wait_answers_odd_delays_as_before() {
    let mut table = Table::default();
    table.case(
        "a delay Codex named",
        &[
            "after",
            "claimed.recovery_attempts",
            "claimed.recovery_turn_id",
        ],
        |odd| {
            let script = Script {
                settings: row(vec![("retry_timing", "custom".into())]),
                ..Script::default()
            };
            let before = changed(
                whole("resumed", "server_5xx"),
                vec![
                    ("recovery_turn_id", "turn".into()),
                    ("recovery_attempts", 2.into()),
                ],
            );
            script.set(
                "claimed",
                Ok(Value::Array(vec![Value::Object(
                    odd.put("claimed", before),
                )])),
            );
            let after = odd.whole("after", 1200.into()).unwrap_or(Null);
            let wait = script
                .engine()
                .detection_wait("server_5xx", "thread", "turn", None, &after);
            (script, value(wait.map(Value::Float)))
        },
    );
    table.holds("delays.txt", include_str!("delays.txt"));
}
