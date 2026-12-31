//! Detection and freshness: what Codex recorded, read into a record, and whether Codex can be read at all.
use crate::records::{changed, ready, whole};
use crate::world::{KEY, NOW, Script, object};
use crate::{Odd, Table, classed, told, value};
use car_engine::py::row;
use car_engine::{Engine, Row};
use car_machine::json::Value::{self, Null};
use car_policy::classify::failures;
use car_policy::plug::Alternative;
use std::collections::BTreeMap;

const FOUND: &[&str] = &[
    "found.interruption_id",
    "found.thread_id",
    "found.turn_id",
    "found.completed_at",
    "found.started_at",
    "found.ordinal",
    "found.category",
    "found.retry_after",
];
const PARENT: &[&str] = &[
    "parent.interruption_id",
    "parent.home_key",
    "parent.state",
    "parent.last_error",
    "parent.marker",
    "parent.recovery_turn_id",
    "parent.recovery_attempts",
    "parent.cancel_requested",
    "parent.user_joined",
    "parent.submitted_at",
];

pub(super) fn listing(odd: &Odd, category: &str, turn: Vec<(&str, Value)>) -> Script {
    let failure = changed(whole("waiting_retry", category), turn);
    let script = ready(odd, failure.clone());
    script.current.lock().unwrap().take();
    *script.later.lock().unwrap() = Some(odd.put("registered", whole("waiting_retry", category)));
    script.set(
        "latest_failures",
        Ok(Value::Array(vec![Value::Object(failure.clone())])),
    );
    script.set("detect", odd.answer("found", failure.clone()));
    script.set("admissible", odd.answer("found", failure));
    script.set("turn_progress", Ok(false.into()));
    script.set("REGISTER", Ok(true.into()));
    script
}

fn collect(script: Script) -> (Script, car_machine::pyval::Py<String>) {
    let answer = script.engine().collect();
    (script, told(answer))
}

#[test]
fn detection_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let session = &[
        "session.enabled",
        "session.observe_only",
        "session.armed_at",
    ];
    table.case("a server failure", &[&session[..], FOUND].concat(), |odd| {
        collect(listing(odd, "server_5xx", vec![]))
    });
    let hint = [
        "hint",
        "hint.reset_at",
        "hint.limit_type",
        "hint.uncertain",
        "registered.state",
        "registered.last_error",
        "registered.hold",
        "registered.reset_at",
        "registered.category",
    ];
    table.case("a usage limit", &[&FOUND[..7], &hint].concat(), |odd| {
        let script = listing(odd, "usage_limit", vec![]);
        let known = row(vec![
            ("reset_at", 1_790_000_100.into()),
            ("limit_type", "codex:primary".into()),
            ("uncertain", true.into()),
        ]);
        script.set("reset_hint", odd.answer("hint", known));
        collect(script)
    });
    table.case(
        "registered as stopped",
        &[
            "registered.last_error",
            "registered.interruption_id",
            "registered.budget_resets",
        ],
        |odd| {
            let script = listing(odd, "server_5xx", vec![]);
            let stopped = whole("terminal_failure", "server_5xx");
            *script.later.lock().unwrap() = Some(odd.put("registered", stopped));
            collect(script)
        },
    );
    table.case(
        "guards on a new record",
        &["facts", "facts.print", "facts.tokens", "found.retry_after"],
        |odd| {
            let mut script = listing(odd, "server_5xx", vec![]);
            script.settings = row(vec![
                ("task_changed_guard", "hold".into()),
                ("context_guard", "above_100k".into()),
                ("retry_timing", "custom".into()),
                ("retry_jitter", true.into()),
            ]);
            let facts = row(vec![("print", "odd".into()), ("tokens", 200_000.into())]);
            script.set("task_facts", odd.answer("facts", facts));
            collect(script)
        },
    );
    for (title, state) in [
        ("after a record in flight", "submission_unknown"),
        ("after a stopped record", "resumed"),
    ] {
        let seen = [
            "seen",
            "seen.found",
            "seen.foreign_user_messages",
            "seen.progress_before_foreign",
        ];
        let progress = [
            "progress",
            "progress.assistant_reply",
            "progress.later_completed",
            "parent.no_progress_count",
            "parent.ordinal",
            "parent.turn_id",
        ];
        table.case(title, &[PARENT, &seen, &progress].concat(), |odd| {
            let script = listing(
                odd,
                "server_5xx",
                vec![
                    ("interruption_id", "child".into()),
                    ("turn_id", "child".into()),
                ],
            );
            let parent = changed(
                whole(state, "server_5xx"),
                vec![("submitted_at", Value::Float(NOW - 60.0))],
            );
            let second = changed(
                parent.clone(),
                vec![
                    ("interruption_id", "second".into()),
                    ("recovery_turn_id", "other".into()),
                    ("no_progress_count", 2.into()),
                    ("ordinal", 3.into()),
                ],
            );
            let parent = odd.put("parent", parent);
            script.set("chain_parent", Ok(Value::Object(parent.clone())));
            script.set(
                "claimed",
                Ok(Value::Array(vec![
                    Value::Object(second),
                    Value::Object(parent),
                ])),
            );
            let marker = if state == "resumed" {
                "none"
            } else {
                "[marker]"
            };
            script.set("turn_markers", Ok(Value::Array(vec![marker.into()])));
            let seen = row(vec![
                ("found", true.into()),
                ("foreign_user_messages", 2.into()),
            ]);
            script.set("turn_observation", odd.answer("seen", seen));
            script.set("progress", odd.answer("progress", Row::new()));
            collect(script)
        });
    }
    table.holds("detection.txt", include_str!("detection.txt"));
}

#[test]
fn a_failure_put_to_the_plug_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let chain = [
        "failure.shape",
        "failure.admissible",
        "parent.interruption_id",
        "parent.category",
        "parent.recovery_attempts",
        "parent.chain_continuations",
        "parent.detected_at",
        "parent.chain_origin_id",
        "parent.parent_interruption_id",
        "parent.no_progress_count",
        "origin.detected_at",
        "origin.category",
        "origin.interruption_id",
        "origin.parent_interruption_id",
    ];
    for (title, category, word, columns) in [
        (
            "capacity",
            "server_5xx",
            Alternative::Capacity,
            &[&chain[..], FOUND].concat(),
        ),
        (
            "admitted",
            "unknown",
            Alternative::Admit,
            &[&chain[..], FOUND].concat(),
        ),
        (
            "not taken up",
            "unknown",
            Alternative::Hold,
            &chain[..2].to_vec(),
        ),
    ] {
        table.case(title, columns, |odd| {
            let info = if category == "unknown" {
                "someNewCode"
            } else {
                "serverOverloaded"
            };
            let mut failure = changed(
                whole("waiting_retry", category),
                vec![
                    ("interruption_id", "child".into()),
                    ("shape", failures::shape(&info.into(), &Null)),
                    ("admissible", true.into()),
                ],
            );
            let script = listing(odd, category, vec![("interruption_id", "child".into())]);
            failure = odd.put("failure", failure);
            script.set(
                "latest_failures",
                Ok(Value::Array(vec![Value::Object(failure)])),
            );
            if category == "unknown" {
                script.set("detect", Ok(Null));
            }
            *script.plug.lock().unwrap() = Some(BTreeMap::from([("admission", word)]));
            let parent = changed(
                whole("resumed", category),
                vec![
                    ("chain_origin_id", "origin".into()),
                    ("parent_interruption_id", "origin".into()),
                    ("recovery_attempts", 1.into()),
                ],
            );
            script.set("chain_parent", Ok(Value::Object(odd.put("parent", parent))));
            let origin = changed(
                whole("resumed", "timeout"),
                vec![
                    ("interruption_id", "origin".into()),
                    ("chain_origin_id", "origin".into()),
                ],
            );
            // The record under detection is read by the same call: only after its registration is it there.
            let origin = odd.put("origin", origin);
            script.set("get other", Ok(Value::Object(origin)));
            let mut engine = script.engine();
            let parent = script.answers.lock().unwrap()["chain_parent"]
                .clone()
                .unwrap();
            let parent = parent.into_object().unwrap();
            let started = engine.chain_started_at(&parent);
            let kinds = classed(engine.chain_categories(&parent));
            script.answers.lock().unwrap().remove("get other");
            let answer = engine.collect();
            let words = format!("{:?} {kinds:?}", value(started));
            (script, told(answer).map(|done| format!("{done} {words}")))
        });
    }
    table.holds("put_to_the_plug.txt", include_str!("put_to_the_plug.txt"));
}

#[test]
fn a_failure_with_a_new_tag_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let columns = [
        "failure.shape",
        "failure.completed_at",
        "failure.interruption_id",
        "failure.thread_id",
        "failure.turn_id",
        "snapshot",
        "snapshot.limit_type",
        "snapshot.reset_at",
        "reading",
        "reading.limit_type",
        "reading.available",
        "reading.windows",
    ];
    for (title, limit) in [
        ("a window spent by the snapshot", "codex:primary"),
        ("a window high in the snapshot", "codex:primary_hint"),
    ] {
        table.case(title, &columns, |odd| {
            let failure = changed(
                whole("waiting_retry", "unknown"),
                vec![(
                    "shape",
                    failures::shape(&"weeklyLimitReached".into(), &Null),
                )],
            );
            let script = listing(odd, "unknown", vec![]);
            let failure = odd.put("failure", failure);
            script.set(
                "latest_failures",
                Ok(Value::Array(vec![Value::Object(failure)])),
            );
            script.set("detect", Ok(Null));
            script.set("corroborates", Ok(true.into()));
            let snapshot = row(vec![
                ("limit_type", limit.into()),
                ("reset_at", 1_790_000_100.into()),
            ]);
            script.set("failure_snapshot", odd.answer("snapshot", snapshot));
            let window = object(vec![
                ("bucket", "codex".into()),
                ("used_percent", 100.into()),
                ("reset_at", Null),
            ]);
            let reading = row(vec![
                ("available", false.into()),
                ("limit_type", "codex:secondary".into()),
                ("windows", Value::Array(vec![window])),
            ]);
            script.set("usage", odd.answer("reading", reading));
            collect(script)
        });
    }
    table.case(
        "failed turns passed over",
        &[
            "read",
            "read.passed",
            "read.seen",
            "entry.reason",
            "entry.category",
            "entry.turn_id",
            "entry.thread_id",
            "entry.completed_at",
            "entry.kind",
        ],
        |odd| {
            let script = ready(odd, whole("waiting_retry", "server_5xx"));
            let entry = |turn: &str, at: f64| {
                row(vec![
                    ("thread_id", "thread".into()),
                    ("turn_id", turn.into()),
                    ("reason", "not_recovered".into()),
                    ("category", "terminal_auth".into()),
                    ("kind", "auth".into()),
                    ("completed_at", Value::Float(at)),
                ])
            };
            let passed = vec![
                Value::Object(entry("first", 5.0)),
                Value::Object(odd.put("entry", entry("second", 6.0))),
                Null,
            ];
            let read = row(vec![("passed", Value::Array(passed)), ("seen", 3.into())]);
            script.set("passed_over", odd.answer("read", read));
            let mut engine = script.engine();
            let twice = engine.collect().and_then(|()| engine.collect());
            (script, told(twice))
        },
    );
    table.holds("new_tag.txt", include_str!("new_tag.txt"));
}

fn asked(odd: &Odd, script: &Script) {
    script.set(
        "usage_checks_asked",
        odd.answer("asked", row(vec![(KEY, Value::Float(NOW))])),
    );
    script.set(
        "usage_check_asked",
        odd.whole("click", Value::Float(NOW - 5.0)),
    );
}

#[test]
fn freshness_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let limited = |odd: &Odd| {
        let limit = changed(
            whole("waiting_reset", "usage_limit"),
            vec![
                ("reset_at", Value::Float(NOW + 900.0)),
                ("next_retry_at", Value::Float(NOW + 930.0)),
            ],
        );
        let script = ready(odd, limit.clone());
        asked(odd, &script);
        script.set(
            "usage",
            odd.answer("reading", row(vec![("available", true.into())])),
        );
        let next = changed(
            limit.clone(),
            vec![("reset_at", Null), ("next_retry_at", Value::Float(NOW))],
        );
        script.set("USAGE_ANSWERED", odd.answer("answered", next));
        (script, odd.put("row", limit))
    };
    table.case(
        "Retry now asks for usage",
        &[
            "click",
            "reading",
            "reading.available",
            "answered",
            "answered.reset_at",
            "answered.category",
            "row.category",
            "row.completed_at",
            "row.usage_probe_at",
            "row.reset_at",
            "row.interruption_id",
            "row.thread_id",
            "session.enabled",
            "session.observe_only",
        ],
        |odd| {
            let (script, limit) = limited(odd);
            let mut engine = script.engine();
            engine.set_usage_cache(Some((NOW - 20.0, Null)));
            script.said.lock().unwrap().clear();
            let answer = engine.attempt(&limit);
            (script, told(answer))
        },
    );
    table.case(
        "Retry now reads usage again",
        &["reading", "reading.available"],
        |odd| {
            let (script, limit) = limited(odd);
            let mut engine = script.engine();
            engine.set_usage_cache(Some((NOW - 40.0, Null)));
            script.said.lock().unwrap().clear();
            let answer = engine.attempt(&limit);
            (script, told(answer))
        },
    );
    table.case(
        "requests left at the end of a paused tick",
        &[
            "asked",
            "row.home_key",
            "row.category",
            "row.thread_id",
            "row.interruption_id",
            "session.enabled",
        ],
        |odd| {
            let (script, _) = limited(odd);
            let paused = changed(whole("waiting_reset", "usage_limit"), vec![]);
            script
                .current
                .lock()
                .unwrap()
                .replace(odd.put("row", paused));
            if odd.column != "session.enabled" {
                script.set("settings", Ok(object(vec![("enabled", false.into())])));
            }
            let answer = script.engine().tick();
            (script, told(answer))
        },
    );
    table.case(
        "withdrawals behind the projection",
        &[
            "row.withdraw_deleted",
            "row.withdraw_reason",
            "row.thread_id",
            "row.interruption_id",
            "row.state",
        ],
        |odd| {
            let script = ready(odd, Row::new());
            let taken = changed(
                whole("withdrawn_unconfirmed", "server_5xx"),
                vec![
                    ("withdraw_deleted", 1.into()),
                    ("withdraw_reason", "window_ended".into()),
                ],
            );
            let rows = vec![Value::Object(odd.put("row", taken))];
            script.set("records", Ok(Value::Array(rows)));
            script.set("projection", Ok(object(vec![("fresh", false.into())])));
            let answer = script.engine().observe_projections();
            (script, told(answer))
        },
    );
    for (title, next) in [
        ("fell due asleep", NOW - 5000.0),
        ("fell due since", NOW - 5.0),
    ] {
        table.case(
            title,
            &[
                "row.next_retry_at",
                "row.reset_at",
                "row.not_before",
                "row.interruption_id",
                "row.state",
                "row.hold",
                "row.cancel_requested",
                "held",
            ],
            |odd| {
                let mut script = ready(odd, Row::new());
                script.settings = row(vec![("ask_after_sleep_minutes", "m30".into())]);
                let due = changed(
                    whole("waiting_retry", "server_5xx"),
                    vec![("next_retry_at", Value::Float(next))],
                );
                let rows = vec![Value::Object(odd.put("row", due))];
                script.set("records", Ok(Value::Array(rows)));
                script.set("retried_at", Ok(true.into()));
                script.set("HOLD_WAITING", odd.whole("held", 1.into()));
                let answer = script
                    .engine()
                    .after_sleep(NOW - 9000.0, 8900.0, NOW - 100.0);
                (script, classed(answer.map(|held| held.to_string())))
            },
        );
    }
    table.case(
        "what may still run",
        &[
            "status",
            "status.booted_at",
            "found",
            "found.history",
            "found.running",
            "found.queued",
        ],
        |odd| {
            let script = Script::default();
            let status = row(vec![("booted_at", Value::Float(9.0))]);
            script.set("watcher_status", odd.answer("status", status));
            let found = row(vec![
                ("history", true.into()),
                ("running", 1.into()),
                ("queued", 0.into()),
                ("other", 5.into()),
            ]);
            script.set("activity", odd.answer("found", found));
            let found = script.engine().activity(&["thread".into()]);
            (script, value(Ok(Value::Object(found))))
        },
    );
    for (title, category, home) in [
        ("still the latest", "server_5xx", ""),
        ("still the latest of another home", "server_5xx", "home"),
        ("still the latest unknown", "unknown", ""),
        ("still the latest corroborated", "usage_limit", ""),
    ] {
        table.case(
            title,
            &[
                "row.interruption_id",
                "row.category",
                "row.home_key",
                "row.thread_id",
                "row.limit_type",
                "found",
                "found.interruption_id",
                "found.thread_id",
                "found.completed_at",
            ],
            |odd| {
                let mut kept = whole("waiting_retry", category);
                if category == "usage_limit" {
                    let hint = failures::corroborated_hint(&Null, "codex:primary");
                    kept.insert("limit_type".into(), hint["limit_type"].clone());
                }
                let mut script = ready(odd, kept.clone());
                script.home = home.into();
                kept.insert("home_key".into(), home.into());
                script.set("detect", odd.answer("found", kept.clone()));
                script.set("admissible", odd.answer("found", kept.clone()));
                let engine: Engine = script.engine();
                let answer = engine.valid_interruption(&odd.put("row", kept));
                (script, classed(answer.map(|still| still.to_string())))
            },
        );
    }
    table.case(
        "why it is superseded",
        &[
            "progress",
            "progress.later_turn",
            "row.thread_id",
            "row.ordinal",
            "row.turn_id",
        ],
        |odd| {
            let script = Script::default();
            let later = row(vec![("later_turn", true.into())]);
            script.set("progress", odd.answer("progress", later));
            let kept = odd.put("row", whole("waiting_retry", "server_5xx"));
            let why = script.engine().supersede_reason(&kept);
            (script, Ok(format!("{why:?}")))
        },
    );
    table.case(
        "no app, and whether it is loaded",
        &["look", "named", "app", "loaded"],
        |odd| {
            let script = Script::default();
            script.set("app_look", odd.whole("look", "unmatched".into()));
            let named = "app_server_unmatched_engine_untrusted";
            script.set("app_unmatched_reason", odd.whole("named", named.into()));
            script.set("app_identity", odd.whole("app", "app".into()));
            script.set("loaded", odd.whole("loaded", "loaded".into()));
            let mut engine = script.engine();
            let reason = engine.no_app_reason();
            let loaded = value(engine.loaded("thread"));
            (script, Ok(format!("{reason} {loaded:?}")))
        },
    );
    table.holds("freshness.txt", include_str!("freshness.txt"));
}
