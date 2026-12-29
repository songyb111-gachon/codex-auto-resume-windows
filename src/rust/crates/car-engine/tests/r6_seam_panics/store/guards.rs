use super::*;
use car_engine::seam::{ClaimDecision, Consent};
use car_machine::lax::DatabaseCause;

fn fixture() -> Script {
    Script {
        row: Ok(None),
        reads: Default::default(),
    }
}

#[test]
fn typed_provider_can_borrow_the_callers_frame() {
    let calls = Rc::default();
    let store: Caught<dyn Store> = Caught(Box::new(Batch(Break::Error, Rc::clone(&calls))));
    let mut visits = vec![];
    let reply = store.try_submission_consent("item", &mut |decision| {
        visits.push(decision);
        Value::lit("done")
    });
    assert_eq!(
        (reply, visits, calls.take()),
        (
            Ok(Value::lit("done")),
            vec![Consent::Busy],
            vec![String::from("item")]
        )
    );
}

#[test]
fn busy_is_distinct_and_only_a_grant_can_enter() {
    let script = fixture();
    let store: &dyn Store = &script;
    for (id, consent) in [
        ("yes", Consent::Granted),
        ("no", Consent::Refused),
        ("busy", Consent::Busy),
    ] {
        let mut decisions = Vec::new();
        let reply = store.try_submission_consent(id, &mut |c| {
            decisions.push(c);
            Value::from("reply")
        });
        assert_eq!(
            (reply, decisions),
            (Ok(Value::from("reply")), vec![consent])
        );
        let mut permissions = Vec::new();
        let reply = store.try_submission_guard(id, &mut |permitted| {
            permissions.push(permitted);
            Value::Null
        });
        assert_eq!((reply, permissions), (Ok(Value::Null), vec![id == "yes"]));
        assert_eq!(script.reads.take(), ["consent", "consent"]);
    }
}

#[test]
fn errand_failure_retains_source_and_never_enters_body() {
    let store: Caught<dyn Store> = Caught(Box::new(fixture()));
    let mut order = vec![];
    let expected = Fault::database(
        DatabaseCause::Constraint,
        std::io::Error::other("constraint"),
    );
    let result = store.try_errand_guard(
        &mut || {
            order.push("held");
            Err(expected.clone())
        },
        &mut |_| unreachable!(),
    );
    assert_eq!(order, ["held"]);
    let fault = result.unwrap_err();
    assert_eq!(fault, expected);
    assert_eq!(
        std::error::Error::source(&fault).unwrap().to_string(),
        "constraint"
    );
    for held in [true, false] {
        let mut calls = 0;
        let result = store.try_errand_guard(&mut || Ok(held), &mut |allowed| {
            calls += 1;
            Value::Bool(allowed)
        });
        assert_eq!((result, calls), (Ok(Value::Bool(!held)), 1));
    }
}

#[test]
fn refund_restores_exactly_the_original_seven_columns() {
    let mut script = fixture();
    let mut row = Row::from([
        ("interruption_id".into(), Value::lit("item")),
        ("gate_eval_at".into(), Value::Bool(false)),
        ("state".into(), Value::lit("unrecognized")),
        ("cancel_requested".into(), Value::Bool(true)),
        ("last_error".into(), Value::Array(vec![])),
        ("attempt_count".into(), Value::Float(-1.5)),
        ("submitted_at".into(), Value::Null),
        ("last_claim_at".into(), Value::from(3_i64)),
    ]);
    let fields = [
        "state",
        "last_error",
        "submitted_at",
        "last_claim_at",
        "attempt_count",
        "gate_eval",
        "gate_eval_at",
    ];
    script.row = Ok(Some(
        fields
            .into_iter()
            .map(|k| (k.into(), row.get(k).cloned().unwrap_or(Value::Null)))
            .collect(),
    ));
    let before = Record::from_row(std::mem::take(&mut row));
    for target in ["submission_unknown", "waiting_retry"] {
        let old = script.refund_launch(before.to_row(), &Value::Null, target, "why", 1., 2.);
        let calls = script.reads.take();
        let new = script.try_refund_launch(before.as_ref(), &Value::Null, target, "why", 1., 2.);
        assert_eq!(new, old.map_err(Fault::from_class));
        assert_eq!(calls, script.reads.take());
        assert_eq!(
            calls,
            [if target == "submission_unknown" {
                "update"
            } else {
                "release"
            }]
        );
    }
    assert_eq!(
        script.try_release_claim("item", "waiting_retry", "why", 1., Some(2.)),
        Ok(false)
    );
    assert_eq!(script.reads.take(), ["release"]);
}

pub(crate) fn check_guards(claim: &Claim) {
    let script = fixture();
    let store: &dyn Store = &script;
    let ledger = Guarded::null();
    for id in ["grant", "gate", "reason", "neither", "both", "broken"] {
        let old = store.reserve_detailed(id, 1., claim);
        let detailed = store.try_reserve_detailed(id, 1., claim);
        let ledgered = store.try_reserve_ledgered(id, 1., claim, &ledger);
        assert_eq!(script.reads.take(), ["detailed"; 3]);
        assert_eq!(detailed, ledgered);
        assert_eq!(detailed.map(Claimed::from), old.map_err(Fault::from_class));
        if id == "grant" {
            assert_eq!(ledgered, Ok(ClaimDecision::Granted));
        }
    }
    let world = World {
        channel: true,
        ..World::default()
    };
    let caught: Caught<dyn Store> = Caught(Box::new(world.clone()));
    for row in answers().into_iter().flatten().flatten() {
        let before = Record::from_row(row);
        let old = caught.reserve_record(before.to_row(), 1., &ledger, None);
        let new = caught.try_reserve_record(before.as_ref(), 1., &ledger, None);
        assert_eq!(new.map(Claimed::from), old.map_err(Fault::from_class));
        assert_eq!(world.calls.take(), ["reserve_record"; 2]);
        let old = caught.record_guard(before.to_row(), &ledger, 1., &mut Value::Bool);
        let calls = world.calls.take();
        let new = caught.try_record_guard(before.as_ref(), &ledger, 1., &mut Value::Bool);
        assert_eq!(new, old.map_err(Fault::from_class));
        assert_eq!(calls, world.calls.take());
    }
    let world = World {
        explode: true,
        ..World::default()
    };
    let caught: Caught<dyn Store> = Caught(Box::new(world.clone()));
    let record = Record::from_row(Row::new());
    let panic = Fault::from_class("Exception");
    let mut body = |_| unreachable!();
    for fault in [
        caught
            .try_submission_consent("id", &mut |_| unreachable!())
            .unwrap_err(),
        caught.try_submission_guard("id", &mut body).unwrap_err(),
        caught.try_reserve_detailed("id", 1., claim).unwrap_err(),
        caught
            .try_reserve_ledgered("id", 1., claim, &ledger)
            .unwrap_err(),
        caught
            .try_reserve_record(record.as_ref(), 1., &ledger, None)
            .unwrap_err(),
        caught
            .try_record_guard(record.as_ref(), &ledger, 1., &mut body)
            .unwrap_err(),
        caught
            .try_errand_guard(&mut || unreachable!(), &mut body)
            .unwrap_err(),
        caught
            .try_release_claim("id", "state", "why", 1., None)
            .unwrap_err(),
    ] {
        assert_eq!(fault, panic);
    }
}
