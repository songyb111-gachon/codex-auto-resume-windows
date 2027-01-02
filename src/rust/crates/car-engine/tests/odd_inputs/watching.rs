//! What the watch makes of a continuation that may be in Codex: the receipt, the item in the queue, the withdrawal.
use crate::records::{changed, ready, whole};
use crate::world::{KEY, NOW, Script, object};
use crate::{Odd, Table, classed, told};
use car_engine::Row;
use car_engine::py::row;
use car_machine::json::Value::{self, Null};
use car_machine::pyval::Py;
use std::collections::BTreeMap;

const ROW: &[&str] = &[
    "row.interruption_id",
    "row.thread_id",
    "row.turn_id",
    "row.ordinal",
    "row.state",
    "row.marker",
    "row.recovery_client_id",
    "row.queue_id",
    "row.submitted_at",
    "row.first_queued_at",
    "row.next_retry_at",
    "row.last_error",
    "row.gate_eval",
    "row.cancel_requested",
    "row.withdraw_reason",
    "row.withdraw_deleted",
    "row.withdrawn_at",
    "row.withdraw_failures",
    "session.enabled",
    "session.observe_only",
];

/// The gates of a claim: how it left, and the digest of its words where `words` names one.
fn gates(route: &str, resent: &str, words: &str) -> Value {
    format!(
        r#"{{"thread_available":["PASS","{route}"],"submission_safe":["PASS","{resent}"]{words}}}"#
    )
    .as_str()
    .into()
}

fn sent(state: &str, seconds: f64, set: Vec<(&str, Value)>) -> Row {
    let row = changed(
        whole(state, "server_5xx"),
        vec![
            ("submitted_at", Value::Float(NOW - seconds)),
            ("last_claim_at", Value::Float(NOW - seconds)),
            ("attempt_count", 1.into()),
            ("gate_eval", gates("ok", "ok", "")),
            ("withdrawn_at", Null),
            ("withdraw_failures", 0.into()),
        ],
    );
    changed(row, set)
}

fn list(rows: Vec<Value>) -> Value {
    Value::Array(rows)
}

fn none() -> Value {
    list(Vec::new())
}

fn receipt(odd: &Odd) -> Value {
    let found = row(vec![
        ("ordinal", 9.into()),
        ("turn_id", "ours".into()),
        ("client_id", Null),
        ("first_unset", false.into()),
        ("starts_turn", true.into()),
        ("status", "inProgress".into()),
    ]);
    Value::Object(odd.put("found", found))
}

fn item(odd: &Odd) -> Value {
    let item = row(vec![
        ("id", "queue".into()),
        ("client_id", "client".into()),
        ("words_hash", "sent".into()),
        ("read_only", false.into()),
    ]);
    Value::Object(odd.put("item", item))
}

fn turn(odd: &Odd, group: &str, kind: &str, id: &str, at: i64) -> Value {
    let turn = row(vec![
        ("turn_id", id.into()),
        ("kind", kind.into()),
        ("ordinal", at.into()),
    ]);
    Value::Object(odd.put(group, turn))
}

/// `due` is what the look starts from and what the store still holds when it is read again.
fn watched(odd: &Odd, due: Row) -> Script {
    let script = ready(odd, due.clone());
    script.set(
        "records",
        Ok(list(vec![Value::Object(odd.put("row", due))])),
    );
    script.set("marker_rows", Ok(none()));
    script.set("queued_rows", Ok(none()));
    script.set("later_turns", Ok(none()));
    script.set("CORRELATE", Ok(true.into()));
    script.set("RELEASE_WITHDRAWN", Ok(true.into()));
    script.set("DELETE_QUEUE", Ok(true.into()));
    let known = row(vec![("exists", false.into()), ("has_marker", true.into())]);
    script.set("queue_row", odd.answer("known", known));
    script
}

fn look(script: Script) -> (Script, Py<String>) {
    let answer = script.engine().watch();
    (script, told(answer))
}

#[test]
fn a_receipt_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let columns = [
        ROW,
        &[
            "found.ordinal",
            "found.turn_id",
            "found.client_id",
            "found.first_unset",
            "found.starts_turn",
            "found.status",
            "turn.turn_id",
            "turn.kind",
            "turn.ordinal",
            "known",
            "known.exists",
            "item.id",
            "item.read_only",
        ],
    ]
    .concat();
    for (title, state, age, set) in [
        ("the turn it started", "queued", 20.0, vec![]),
        (
            "a turn a person began",
            "submitting",
            20.0,
            vec![("recovery_client_id", "client".into())],
        ),
        ("behind a person's turn", "queued", 20.0, vec![]),
        (
            "of a paused withdrawal",
            "withdrawn_unconfirmed",
            20.0,
            vec![
                ("withdraw_reason", "paused".into()),
                ("withdraw_deleted", 1.into()),
                ("withdrawn_at", Value::Float(NOW - 10.0)),
            ],
        ),
        (
            "of a withdrawal a person's turn asked for",
            "withdrawn_unconfirmed",
            20.0,
            vec![
                ("withdraw_reason", "superseded_by_user".into()),
                ("withdraw_deleted", 1.into()),
                ("withdrawn_at", Value::Float(NOW - 10.0)),
            ],
        ),
        (
            "nobody recorded yet",
            "queued",
            90_000.0,
            vec![("queue_id", "queue".into())],
        ),
        (
            "the store refuses",
            "submission_unknown",
            90_000.0,
            vec![
                ("queue_id", "queue".into()),
                ("last_error", "ambiguous_receipt".into()),
                ("next_retry_at", Value::Float(NOW + 500.0)),
            ],
        ),
        (
            "and a stop with the item still there",
            "queued",
            20.0,
            vec![("cancel_requested", 1.into())],
        ),
        ("twice", "queued", 20.0, vec![]),
        (
            "twice again",
            "submission_unknown",
            90_000.0,
            vec![
                ("queue_id", "queue".into()),
                ("last_error", "duplicate_marker".into()),
            ],
        ),
    ] {
        table.case(title, &columns, |odd| {
            let script = watched(odd, sent(state, age, set.clone()));
            let mut found = vec![receipt(odd)];
            let mut turns = vec![turn(odd, "turn", "ours", "ours", 9)];
            match title {
                "a turn a person began" => {
                    let began = receipt(odd).into_object().unwrap_or_default();
                    let began = changed(began, vec![("starts_turn", false.into())]);
                    found = vec![Value::Object(odd.put("found", began))];
                }
                "behind a person's turn" => {
                    turns = vec![
                        turn(odd, "turn", "foreign", "theirs", 7),
                        turn(odd, "", "ours", "ours", 9),
                    ]
                }
                "nobody recorded yet" => {
                    let unset = receipt(odd).into_object().unwrap_or_default();
                    let unset = changed(unset, vec![("first_unset", true.into())]);
                    found = vec![Value::Object(odd.put("found", unset))];
                }
                "the store refuses" => script.set("CORRELATE", Ok(false.into())),
                "and a stop with the item still there" => {
                    script.set("queued_rows", Ok(list(vec![item(odd)])))
                }
                "twice" | "twice again" => {
                    found.push(receipt(odd));
                    script.set("queued_rows", Ok(list(vec![item(odd), item(odd)])));
                    script.set("DELETE_QUEUE", Ok(false.into()));
                }
                _ => {}
            }
            script.set("marker_rows", Ok(list(found)));
            script.set("later_turns", Ok(list(turns)));
            look(script)
        });
    }
    table.holds("receipts.txt", include_str!("receipts.txt"));
}

#[test]
fn an_item_in_the_queue_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let columns = [
        ROW,
        &[
            "item.id",
            "item.client_id",
            "item.words_hash",
            "item.read_only",
            "turn.turn_id",
            "turn.kind",
            "loaded",
            "theirs",
            "deleted",
        ],
    ]
    .concat();
    let hash = r#","words_hash":"sent""#;
    for (title, state, age, set) in [
        ("stays", "queued", 20.0, vec![]),
        ("seen for the first time", "submitting", 20.0, vec![]),
        ("while a turn is unknown", "queued", 500.0, vec![]),
        ("behind a person's turn", "queued", 20.0, vec![]),
        ("too long", "queued", 500.0, vec![]),
        (
            "of a paused engine",
            "queued",
            20.0,
            vec![("queue_id", "queue".into())],
        ),
        (
            "resent, while observing",
            "queued",
            20.0,
            vec![("gate_eval", gates("ok", "resend", hash))],
        ),
        (
            "unknown, of a paused engine",
            "submission_unknown",
            500.0,
            vec![("queue_id", "queue".into())],
        ),
        (
            "edited by a person",
            "queued",
            20.0,
            vec![("gate_eval", gates("ok", "ok", hash))],
        ),
        (
            "sent for its opening",
            "queued",
            500.0,
            vec![("gate_eval", gates("plugged", "ok", ""))],
        ),
        (
            "sent to a session",
            "queued",
            500.0,
            vec![("gate_eval", gates("session", "ok", ""))],
        ),
        ("beside a second one", "queued", 20.0, vec![]),
        (
            "that will not go",
            "queued",
            20.0,
            vec![("cancel_requested", 1.into())],
        ),
        (
            "that would not go five times",
            "queued",
            20.0,
            vec![
                ("cancel_requested", 1.into()),
                ("withdraw_failures", 4.into()),
            ],
        ),
        (
            "tried a moment ago",
            "queued",
            20.0,
            vec![
                ("cancel_requested", 1.into()),
                ("withdraw_failures", 1.into()),
                ("queue_id", "queue".into()),
                ("next_retry_at", Value::Float(NOW + 5.0)),
            ],
        ),
        (
            "gone by itself",
            "queued",
            20.0,
            vec![("cancel_requested", 1.into())],
        ),
    ] {
        table.case(title, &columns, |odd| {
            let mut script = watched(odd, sent(state, age, set.clone()));
            script.fingerprints = matches!(title, "edited by a person" | "resent, while observing");
            let mut queued = vec![item(odd)];
            if odd.column.starts_with("session.") {
                // The switches are the case's odd column.
            } else if title.ends_with("paused engine") {
                script.set("settings", Ok(object(vec![("enabled", false.into())])));
            } else if title.ends_with("observing") {
                let on = vec![("enabled", true.into()), ("observe_only", true.into())];
                script.set("settings", Ok(object(on)));
            }
            script.set("loaded", odd.whole("loaded", "loaded".into()));
            script.set("foreign_queued", odd.whole("theirs", 0.into()));
            let gone = !matches!(
                title,
                "that will not go" | "that would not go five times" | "gone by itself"
            );
            script.set("DELETE_QUEUE", odd.whole("deleted", gone.into()));
            match title {
                "while a turn is unknown" => {
                    let turns = vec![turn(odd, "turn", "undetermined", "theirs", 7)];
                    script.set("later_turns", Ok(list(turns)));
                }
                "behind a person's turn" => {
                    let turns = vec![turn(odd, "turn", "foreign", "theirs", 7)];
                    script.set("later_turns", Ok(list(turns)));
                }
                "edited by a person" => {
                    let edited = item(odd).into_object().unwrap_or_default();
                    let edited = changed(edited, vec![("words_hash", "theirs".into())]);
                    queued = vec![Value::Object(odd.put("item", edited))];
                }
                "beside a second one" => queued.push(object(vec![("id", "second".into())])),
                "gone by itself" => script.next("queued_rows", vec![Ok(list(queued.clone()))]),
                "sent for its opening" | "sent to a session" => {
                    *script.plug.lock().unwrap() = Some(BTreeMap::new());
                }
                _ => {}
            }
            if title != "gone by itself" {
                script.set("queued_rows", Ok(list(queued)));
            }
            look(script)
        });
    }
    table.holds("queued.txt", include_str!("queued.txt"));
}

#[test]
fn a_withdrawn_item_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let columns = [
        ROW,
        &[
            "item.id",
            "item.read_only",
            "fresh",
            "again.state",
            "again.queue_id",
            "again.submitted_at",
            "again.attempt_count",
            "again.withdraw_reason",
            "again.withdrawn_at",
            "again.cancel_requested",
            "again.marker",
        ],
    ]
    .concat();
    for (title, reason, ago) in [
        ("within its window", "paused", 10.0),
        ("after a pause", "paused", 500.0),
        ("after a stop", "cancel", 500.0),
        ("beside a second one", "duplicate_owner", 500.0),
        ("behind the history", "paused", 500.0),
        ("with a history that was behind", "projection_stale", 500.0),
        ("not deleted by us", "paused", 500.0),
        ("the store keeps it", "paused", 500.0),
        ("sent to a session", "not_delivered_on_open", 500.0),
        ("back in the queue", "paused", 500.0),
        ("back after a stop", "cancel", 500.0),
        ("back and it will not go", "paused", 500.0),
    ] {
        table.case(title, &columns, |odd| {
            let mut set = vec![
                ("withdraw_reason", reason.into()),
                ("withdraw_deleted", 1.into()),
                ("withdrawn_at", Value::Float(NOW - ago)),
                ("last_error", reason.into()),
                ("queue_id", "queue".into()),
            ];
            match title {
                "not deleted by us" => set[1].1 = 0.into(),
                "sent to a session" => {
                    set[3].1 = "session_expired".into();
                    let owner = r#","session_owner":["held",7]"#;
                    set.push(("gate_eval", gates("session", "ok", owner)));
                }
                _ => {}
            }
            let due = sent("withdrawn_unconfirmed", ago + 50.0, set);
            let script = watched(odd, due.clone());
            let fresh = odd.whole("fresh", (title != "behind the history").into());
            script.set(
                "projection",
                fresh.map(|fresh| object(vec![("fresh", fresh)])),
            );
            if title == "the store keeps it" {
                script.set("RELEASE_WITHDRAWN", Ok(false.into()));
            }
            if title.starts_with("back") {
                script.set("queued_rows", Ok(list(vec![item(odd)])));
                script.set(
                    "DELETE_QUEUE",
                    Ok((title != "back and it will not go").into()),
                );
                if odd.column.starts_with("again.") {
                    // What another writer left while the dispatch lock was free.
                    let first = Ok(Value::Object(due.clone()));
                    script.next("get", vec![first.clone(), first]);
                    script.set("get again", Ok(Value::Object(odd.put("again", due))));
                }
            }
            look(script)
        });
    }
    table.holds("withdrawn.txt", include_str!("withdrawn.txt"));
}

#[test]
fn an_uncertain_send_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let columns = [
        ROW,
        &[
            "row.detected_at",
            "known",
            "known.exists",
            "known.has_marker",
            "history",
            "queue",
            "switch",
            "item.id",
        ],
    ]
    .concat();
    for (title, state, age, set) in [
        ("within the delivery window", "submitting", 20.0, vec![]),
        ("past the delivery window", "queued", 500.0, vec![]),
        (
            "with an item no longer listed",
            "queued",
            500.0,
            vec![("queue_id", "queue".into())],
        ),
        (
            "whose item a person took over",
            "queued",
            20.0,
            vec![("queue_id", "queue".into())],
        ),
        ("looked for once more", "submission_unknown", 500.0, vec![]),
        (
            "looked for with its item",
            "submission_unknown",
            500.0,
            vec![
                ("queue_id", "queue".into()),
                ("last_error", "withdraw_unconfirmed".into()),
            ],
        ),
        (
            "not due, after a stop",
            "submission_unknown",
            500.0,
            vec![
                ("next_retry_at", Value::Float(NOW + 500.0)),
                ("withdraw_reason", "paused_unknown".into()),
            ],
        ),
        (
            "not due, of a paused engine",
            "submission_unknown",
            500.0,
            vec![("next_retry_at", Value::Float(NOW + 500.0))],
        ),
        ("too old to follow", "submission_unknown", 90_000.0, vec![]),
        ("with no history", "submission_unknown", 500.0, vec![]),
        (
            "with no history, back in the queue",
            "withdrawn_unconfirmed",
            500.0,
            vec![
                ("queue_id", "queue".into()),
                ("withdraw_reason", "paused".into()),
                ("withdrawn_at", Value::Float(NOW - 60.0)),
            ],
        ),
        (
            "with no history, stopped and unlisted",
            "submission_unknown",
            500.0,
            vec![
                ("queue_id", "queue".into()),
                ("last_error", "withdraw_unconfirmed".into()),
            ],
        ),
        (
            "with no history, stopped",
            "queued",
            20.0,
            vec![("cancel_requested", 1.into())],
        ),
    ] {
        table.case(title, &columns, |odd| {
            let script = watched(odd, sent(state, age, set.clone()));
            if title.ends_with("paused engine") && !odd.column.starts_with("session.") {
                script.set("settings", Ok(object(vec![("enabled", false.into())])));
            }
            if title == "whose item a person took over" {
                let known = row(vec![("exists", true.into()), ("has_marker", false.into())]);
                script.set("queue_row", odd.answer("known", known));
            }
            if matches!(
                title,
                "with no history, back in the queue"
                    | "with no history, stopped"
                    | "not due, after a stop"
            ) {
                script.set("queued_rows", Ok(list(vec![item(odd)])));
            }
            if title.starts_with("with no history") {
                script.set("marker_rows", Err("SourceError"));
            } else {
                script.set("marker_rows", odd.whole("history", none()));
            }
            if odd.column == "queue" {
                script.set("queued_rows", odd.whole("queue", none()));
            }
            script.set("thread_enabled", odd.whole("switch", true.into()));
            let mut engine = script.engine();
            let needed = classed(engine.watch_needed());
            let answer = engine
                .watch()
                .and_then(|()| engine.between_polls())
                .map(|()| format!("{needed:?}"));
            (script, classed(answer))
        });
    }
    table.holds("uncertain.txt", include_str!("uncertain.txt"));
}

#[test]
fn an_installation_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let columns = [
        ROW,
        &[
            "item.id",
            "item.words_hash",
            "item.read_only",
            "known.exists",
            "known.has_marker",
            "found.turn_id",
            "after.state",
            "after.withdraw_deleted",
        ],
    ]
    .concat();
    let hash = r#","words_hash":"sent""#;
    for (title, state, set) in [
        ("takes the item back", "queued", vec![]),
        ("takes an uncertain one back", "submission_unknown", vec![]),
        (
            "finds nothing",
            "submission_unknown",
            vec![("queue_id", "queue".into())],
        ),
        (
            "finds it withdrawn",
            "withdrawn_unconfirmed",
            vec![("withdraw_deleted", 1.into())],
        ),
        ("finds the turn", "queued", vec![]),
        (
            "finds it back",
            "withdrawn_unconfirmed",
            vec![
                ("withdraw_deleted", 1.into()),
                ("withdraw_reason", "paused".into()),
            ],
        ),
    ] {
        table.case(title, &columns, |odd| {
            let due = changed(
                sent(state, 90_000.0, set.clone()),
                vec![("gate_eval", gates("ok", "ok", hash))],
            );
            let mut script = watched(odd, due.clone());
            script.fingerprints = true;
            if title.starts_with("takes") || title == "finds it back" {
                let queued = || Ok(list(vec![item(odd)]));
                script.next("queued_rows", vec![queued(), queued()]);
            }
            if title.starts_with("takes") {
                let kept = Ok(Value::Object(odd.put("row", due.clone())));
                script.next("get", vec![kept.clone(), kept]);
                let after = changed(
                    due.clone(),
                    vec![
                        ("state", "withdrawn_unconfirmed".into()),
                        ("withdraw_deleted", 1.into()),
                    ],
                );
                script.set("get again", Ok(Value::Object(odd.put("after", after))));
            }
            if title == "finds the turn" {
                script.set("marker_rows", Ok(list(vec![receipt(odd)])));
                let turns = vec![turn(odd, "", "ours", "ours", 9)];
                script.set("later_turns", Ok(list(turns)));
            }
            let row = odd.put("row", due);
            let clear = car_scheduler::watch::handover(&mut script.engine(), &row);
            let worded = car_scheduler::watch::fingerprinted(&row);
            (script, clear.map(|clear| format!("{clear} {worded}")))
        });
    }
    assert_eq!(KEY.len(), 64);
    table.holds("installed.txt", include_str!("installed.txt"));
}
