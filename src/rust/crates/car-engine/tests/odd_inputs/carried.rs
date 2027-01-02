//! A record of the edition's own: its gates, its one send, and the watch over it until it has ended.
use crate::records::ready;
use crate::world::{NOW, Script, object};
use crate::{Odd, Table};
use car_engine::Row;
use car_engine::py::row;
use car_machine::domain::ids::{continuation_client_id, short_marker};
use car_machine::json::Value::{self, Null};
use car_machine::pyval::Py;
use car_policy::plug::Alternative;
use std::collections::BTreeMap;

const THREAD: &str = "0a1b2c3d-0001-7000-8000-000000000001";
const QUEUE: &str = "22222222-2222-4222-8222-222222222222";

const RECORD: &[&str] = &[
    "record",
    "record.record_id",
    "record.thread_id",
    "record.marker",
    "record.state",
    "record.words",
    "record.purpose",
    "record.ordinal",
    "record.queue_id",
    "record.sent_at",
    "record.withdraw",
    "record.pause_keeps",
];

fn id() -> String {
    "b".repeat(64)
}

fn record(purpose: &str, state: &str, set: Vec<(&str, Value)>) -> Row {
    let waits = state == "waiting";
    let record = row(vec![
        ("record_id", id().as_str().into()),
        ("thread_id", THREAD.into()),
        ("marker", short_marker(&id()).as_str().into()),
        ("state", state.into()),
        ("words", if waits { "hello".into() } else { Null }),
        ("purpose", purpose.into()),
        (
            "ordinal",
            if purpose == "message" { Null } else { 4.into() },
        ),
        ("queue_id", Null),
        (
            "sent_at",
            if waits {
                Null
            } else {
                Value::Float(NOW - 20.0)
            },
        ),
        ("withdraw", false.into()),
        ("pause_keeps", false.into()),
    ]);
    crate::records::changed(record, set)
}

fn handed(odd: &Odd, record: Row) -> Script {
    let script = ready(odd, Row::new());
    let record = odd.answer("record", record).unwrap_or(Null);
    script.set("plug records", Ok(Value::Array(vec![record])));
    script.set("DELETE_QUEUE", odd.whole("deleted", true.into()));
    script.set("marker_rows", Ok(Value::Array(Vec::new())));
    script.set("queued_rows", Ok(Value::Array(Vec::new())));
    *script.plug.lock().unwrap() = Some(BTreeMap::new());
    script
}

/// One look at what the plug hands over, and one at what the engine still follows.
fn looked(script: Script) -> (Script, Py<String>) {
    let mut engine = script.engine();
    engine.plug_records(NOW);
    script.note("-- once more".into());
    engine.paused_records();
    (script, Ok("done".into()))
}

#[path = "receipt_retry.rs"]
mod receipt_retry;
#[path = "withdrawal.rs"]
mod withdrawal;

fn item(odd: &Odd, hash: &str) -> Value {
    let client = continuation_client_id(&id());
    let item = row(vec![
        ("id", QUEUE.into()),
        ("client_id", client.as_str().into()),
        ("words_hash", hash.into()),
        ("read_only", false.into()),
    ]);
    Value::Object(odd.put("item", item))
}

#[test]
fn a_waiting_record_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let columns = [
        RECORD,
        &[
            "session",
            "session.enabled",
            "session.observe_only",
            "latest",
            "latest.turn_id",
            "latest.ordinal",
            "latest.status",
            "app",
            "loaded",
            "usage",
            "usage.available",
            "claimed",
            "presence",
            "presence.history",
            "presence.queue",
            "theirs",
            "answer",
            "answer.outcome",
            "answer.error_code",
            "answer.queue_id",
        ],
    ]
    .concat();
    for (title, purpose, status) in [
        ("a person's message", "message", "completed"),
        (
            "a person's message, looked at twice",
            "message",
            "completed",
        ),
        ("a message for the plug's channel", "message", "completed"),
        ("a channel for no message", "continuation", "completed"),
        ("a continuation", "continuation", "completed"),
        ("a wrap-up", "wrap_up", "inProgress"),
        ("a message that never started", "message", "completed"),
        ("a message whose words are kept", "message", "completed"),
    ] {
        table.case(title, &columns, |odd| {
            let mut script = handed(odd, record(purpose, "waiting", vec![]));
            script.prepares = title.ends_with("twice");
            script.fingerprints = title.ends_with("kept");
            let latest = row(vec![
                ("turn_id", "turn".into()),
                ("ordinal", 4.into()),
                ("status", status.into()),
            ]);
            script.set("latest", odd.answer("latest", latest));
            script.set("app_identity", odd.whole("app", "app".into()));
            script.set("loaded", odd.whole("loaded", "loaded".into()));
            let usage = row(vec![("available", true.into())]);
            script.set("usage", odd.answer("usage", usage));
            script.set("CLAIM_RECORD", odd.whole("claimed", Null));
            let seen = row(vec![("history", false.into()), ("queue", false.into())]);
            script.set("marker_presence", odd.answer("presence", seen));
            script.set("foreign_queued", odd.whole("theirs", 0.into()));
            let outcome = if title.ends_with("started") {
                "not_started"
            } else {
                "accepted"
            };
            let answer = row(vec![
                ("outcome", outcome.into()),
                ("error_code", "queue_consent_refused".into()),
                ("queue_id", QUEUE.into()),
            ]);
            script.set("send", odd.answer("answer", answer));
            if title.contains("channel") {
                let words = [("delivery", Alternative::ClientId)];
                *script.plug.lock().unwrap() = Some(BTreeMap::from(words));
                script.set("plug channel", Ok(true.into()));
            }
            looked(script)
        });
    }
    table.holds("handed.txt", include_str!("handed.txt"));
}

#[test]
fn a_record_in_flight_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let columns = [
        RECORD,
        &[
            "session.enabled",
            "known",
            "known.exists",
            "known.has_marker",
            "known.read_only",
            "item.id",
            "item.client_id",
            "item.words_hash",
            "item.read_only",
            "deleted",
            "digest",
            "taken",
            "switch",
            "history",
        ],
    ]
    .concat();
    let kept = "a".repeat(64);
    let at = |seconds: f64| ("sent_at", Value::Float(NOW - seconds));
    let queue = || ("queue_id", Value::from(QUEUE));
    let back = || ("withdraw", Value::Bool(true));
    for (title, purpose, set) in [
        ("held by Codex", "message", vec![queue()]),
        ("held, its receipt lost", "message", vec![]),
        (
            "held, its receipt and its marker lost",
            "message",
            vec![back()],
        ),
        ("taken back", "message", vec![queue(), back()]),
        ("taken back, its receipt lost", "message", vec![back()]),
        (
            "taken back, its words known",
            "message",
            vec![queue(), back()],
        ),
        (
            "taken back, its history shut",
            "message",
            vec![queue(), back()],
        ),
        ("taken back in a pause", "continuation", vec![queue()]),
        (
            "kept through a pause",
            "message",
            vec![queue(), ("pause_keeps", true.into())],
        ),
        ("a wrap-up that arrived", "wrap_up", vec![queue()]),
        ("gone within the day", "message", vec![queue()]),
        ("gone for a day", "message", vec![queue(), at(90_000.0)]),
        (
            "gone, and deleted by the last watcher",
            "message",
            vec![queue()],
        ),
        ("before an installation", "message", vec![queue()]),
        (
            "before an installation, its receipt lost",
            "message",
            vec![],
        ),
    ] {
        table.case(title, &columns, |odd| {
            let mut script = handed(odd, record(purpose, "in_flight", set.clone()));
            script.fingerprints = title.ends_with("known") || title.contains("installation");
            let gone = title.starts_with("gone") || title.ends_with("arrived");
            let known = row(vec![
                ("exists", (!gone).into()),
                ("has_marker", true.into()),
                ("read_only", false.into()),
            ]);
            script.set("queue_row", odd.answer("known", known));
            if !gone {
                script.set("queued_rows", Ok(Value::Array(vec![item(odd, &kept)])));
            }
            script.set("digest", odd.whole("digest", kept.as_str().into()));
            script.set("thread_enabled", odd.whole("switch", true.into()));
            let mut history = odd.whole("history", Value::Array(Vec::new()));
            if title.ends_with("arrived") {
                history = odd.whole("history", Value::Array(vec![object(vec![])]));
            } else if title.ends_with("shut") {
                history = Err("SourceError");
            }
            script.set("marker_rows", history);
            if title.ends_with("last watcher") {
                let proof = format!("{QUEUE}/paused");
                script.set("deleted digest", odd.whole("taken", proof.as_str().into()));
            }
            if title.contains("marker lost") {
                let words = [("delivery", Alternative::ClientId)];
                *script.plug.lock().unwrap() = Some(BTreeMap::from(words));
            }
            if title.contains("a pause") && !odd.column.starts_with("session") {
                script.set("settings", Ok(object(vec![("enabled", false.into())])));
            }
            if title.starts_with("before") {
                let soon = std::time::Instant::now() + std::time::Duration::from_secs(60);
                let mut engine = script.engine();
                let ended = engine.finish_records(soon);
                return (script, Ok(format!("{ended}")));
            }
            looked(script)
        });
    }
    table.holds("flying.txt", include_str!("flying.txt"));
}
