//! A send from its claim to what came of it: the last look, the words, the receipt, and the claim given back.
use crate::records::{changed, ready, whole};
use crate::world::{KEY, NOW, Script, object};
use crate::{Odd, Table, told};
use car_engine::Row;
use car_engine::py::row;
use car_machine::domain::ids::continuation_client_id;
use car_machine::json::Value::{self, Null};
use car_policy::classify::gates::Vector;
use car_policy::plug::Alternative;
use std::collections::BTreeMap;

/// `due` is the waiting record, `claim` the reserved one, `after` what the store holds once the send is made.
fn sending(odd: &Odd, due: Row, claimed: Vec<(&str, Value)>, after: Vec<(&str, Value)>) -> Script {
    let script = ready(odd, due.clone());
    let claim = changed(
        due,
        vec![
            ("state", "submitting".into()),
            ("submitted_at", Value::Float(NOW)),
            ("last_claim_at", Value::Float(NOW)),
            ("attempt_count", 1.into()),
            ("retry_count", 0.into()),
        ],
    );
    let claim = changed(claim, claimed);
    *script.later.lock().unwrap() = Some(odd.put("claim", claim.clone()));
    *script.sent.lock().unwrap() = Some(odd.put("after", changed(claim, after)));
    script
}

fn attempted(script: Script, due: &Row) -> (Script, car_machine::pyval::Py<String>) {
    let answer = script.engine().attempt(due);
    (script, told(answer))
}

#[test]
fn a_claim_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let columns = [
        "row.recovery_client_id",
        "row.marker",
        "row.category",
        "row.last_error",
        "claim.interruption_id",
        "claim.thread_id",
        "claim.state",
        "claim.queue_id",
        "claim.marker",
        "claim.recovery_client_id",
        "claim.cancel_requested",
        "claim.not_before",
        "claim.submitted_at",
        "claim.gate_eval",
        "claim.home_key",
        "presence.history",
        "presence.queue",
        "theirs",
        "held",
        "available",
    ];
    let own = continuation_client_id(KEY);
    let gates = r#"{"thread_available":["PASS","ok"]}"#;
    for (title, before, claimed) in [
        ("sent with its marker", vec![], vec![]),
        (
            "sent once more with its marker",
            vec![("recovery_client_id", own.as_str().into())],
            vec![("recovery_client_id", Null)],
        ),
        (
            "sent without its marker",
            vec![],
            vec![("recovery_client_id", own.as_str().into())],
        ),
        (
            "sent with its words known",
            vec![],
            vec![("gate_eval", gates.into())],
        ),
        (
            "sent after one more look",
            vec![],
            vec![("gate_eval", gates.into())],
        ),
    ] {
        table.case(title, &columns, |odd| {
            let due = changed(whole("waiting_retry", "server_5xx"), before.clone());
            let mut script = sending(odd, due.clone(), claimed.clone(), vec![]);
            script.fingerprints = title == "sent with its words known";
            script.prepares = title == "sent after one more look";
            let seen = row(vec![("history", false.into()), ("queue", false.into())]);
            script.set("marker_presence", odd.answer("presence", seen));
            script.set("foreign_queued", odd.whole("theirs", 0.into()));
            let usage = object(vec![(
                "available",
                odd.whole("available", true.into()).unwrap_or(Null),
            )]);
            script.set("usage", Ok(usage));
            let held = odd.whole("held", "loaded".into());
            script.next("loaded", vec![Ok("loaded".into()), held.clone(), held]);
            if title == "sent without its marker" {
                let words = [("delivery", Alternative::ClientId)];
                *script.plug.lock().unwrap() = Some(BTreeMap::from(words));
                script.set("plug channel", Ok(true.into()));
            }
            attempted(script, &odd.put("row", due))
        });
    }
    table.holds("claims.txt", include_str!("claims.txt"));
}

#[test]
fn a_receipt_of_a_send_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let columns = [
        "answer",
        "answer.outcome",
        "answer.error_code",
        "answer.queue_id",
        "answer.receipt_detail",
        "answer.exit_code",
        "claim.submitted_at",
        "claim.interruption_id",
        "claim.thread_id",
        "after.interruption_id",
        "after.thread_id",
        "after.state",
        "after.cancel_requested",
        "after.first_queued_at",
        "after.retry_count",
        "after.recovery_attempts",
        "after.category",
        "after.submitted_at",
        "after.queue_id",
    ];
    for (title, outcome, code, category) in [
        ("accepted", "accepted", "", "server_5xx"),
        ("never started", "not_started", "", "server_5xx"),
        (
            "never started, at a limit",
            "not_started",
            "",
            "usage_limit",
        ),
        (
            "refused by consent",
            "not_started",
            "queue_consent_refused",
            "server_5xx",
        ),
        ("refused here", "not_started", "local_refusal", "server_5xx"),
        (
            "refused by the engine",
            "not_started",
            "engine_incompatible",
            "server_5xx",
        ),
        (
            "unconfirmed",
            "unknown",
            "queue_response_unconfirmed",
            "server_5xx",
        ),
        (
            "unconfirmed, for the plug",
            "unknown",
            "queue_response_unconfirmed",
            "server_5xx",
        ),
    ] {
        table.case(title, &columns, |odd| {
            let due = whole("waiting_retry", category);
            let script = sending(odd, due.clone(), vec![], vec![]);
            let answer = row(vec![
                ("outcome", outcome.into()),
                ("error_code", code.into()),
                ("queue_id", "queue".into()),
                ("receipt_detail", "nonzero_exit".into()),
                ("exit_code", 3.into()),
            ]);
            script.set("send", odd.answer("answer", answer));
            if title.ends_with("for the plug") {
                *script.plug.lock().unwrap() = Some(BTreeMap::new());
            }
            attempted(script, &due)
        });
    }
    table.holds("sent.txt", include_str!("sent.txt"));
}

#[test]
fn a_second_send_answers_odd_columns_as_before() {
    let mut table = Table::default();
    let columns = [
        "row.interruption_id",
        "row.thread_id",
        "row.state",
        "row.submitted_at",
        "row.gate_eval",
        "row.recovery_client_id",
        "row.cancel_requested",
        "claim.state",
        "claim.queue_id",
        "claim.gate_eval",
        "claim.cancel_requested",
        "claim.marker",
        "after.state",
        "after.queue_id",
        "answer.outcome",
        "answer.error_code",
        "answer.queue_id",
        "available",
        "held",
    ];
    let resent = r#"{"submission_safe":["PASS","resend"]}"#;
    for (title, outcome, code) in [
        ("sent again", "accepted", ""),
        ("sent again, never started", "not_started", ""),
        ("sent again, refused here", "not_started", "local_refusal"),
        ("sent again, unconfirmed", "unknown", ""),
        ("stopped after the claim", "accepted", ""),
    ] {
        table.case(title, &columns, |odd| {
            let due = changed(
                whole("submission_unknown", "server_5xx"),
                vec![
                    ("submitted_at", Value::Float(NOW - 1800.0)),
                    ("last_error", "no_receipt_do_not_resend".into()),
                ],
            );
            let mut claimed = vec![("gate_eval", resent.into())];
            if title == "stopped after the claim" {
                claimed.push(("cancel_requested", 1.into()));
            }
            let script = sending(odd, due.clone(), claimed, vec![]);
            let answer = row(vec![
                ("outcome", outcome.into()),
                ("error_code", code.into()),
                ("queue_id", "queue".into()),
            ]);
            script.set("send", odd.answer("answer", answer));
            script.set("loaded", odd.whole("held", "loaded".into()));
            let usage = odd.whole("available", true.into()).unwrap_or(Null);
            script.set("usage", Ok(object(vec![("available", usage)])));
            *script.plug.lock().unwrap() = Some(BTreeMap::new());
            let mut engine = script.engine();
            let limits = engine.limits();
            let gates = &mut Vector::default();
            let app = "app".into();
            let due = odd.put("row", due);
            let answer = engine.dispatch(&due, &app, gates, &limits, None, None, true, false);
            (script, told(answer))
        });
    }
    table.holds("again.txt", include_str!("again.txt"));
}

#[test]
fn words_for_this_time_answer_odd_values_as_before() {
    let mut table = Table::default();
    let columns = [
        "words",
        "kept",
        "removed",
        "row.category",
        "row.last_error",
        "row.interruption_id",
        "claim.interruption_id",
        "claim.thread_id",
        "claim.state",
        "after.state",
        "answer.outcome",
    ];
    for (title, outcome) in [("taken along", "accepted"), ("put back", "not_started")] {
        table.case(title, &columns, |odd| {
            let due = whole("waiting_retry", "server_5xx");
            let script = sending(odd, due.clone(), vec![], vec![]);
            script.set("words", odd.whole("words", "Mind the tests.".into()));
            script.set("unchanged", odd.whole("kept", true.into()));
            script.set("REMOVE_WORDS", odd.whole("removed", true.into()));
            let answer = row(vec![("outcome", outcome.into())]);
            script.set("send", odd.answer("answer", answer));
            attempted(script, &odd.put("row", due))
        });
    }
    table.holds("words.txt", include_str!("words.txt"));
}
