use super::*;
use car_engine::caught::Caught;
use car_engine::seam::{ClaimDecision, Consent};
use car_policy::plug::Guarded;

#[test]
fn disabled_session_skips_the_check_and_refuses_entry() {
    let home = Home::new("typed-guards");
    let db = Store::open(&home.0, Arc::new(Links)).unwrap();
    db.set_enabled(false, NOW).unwrap();
    let db = Rc::new(db);
    let store: Caught<dyn car_engine::Store> = Caught(Box::new(EngineStore(db.clone(), None)));
    let mut log = Vec::new();
    let answer = store.try_errand_guard(&mut || unreachable!(), &mut |permission| {
        log.push(permission);
        Value::lit("body")
    });
    assert_eq!((answer, log), (Ok(Value::lit("body")), vec![false]));
    db.set_enabled(true, NOW).unwrap();
    let failure = Fault::of("ForeignCheck", "held failed");
    let answer = store.try_errand_guard(&mut || Err(failure.clone()), &mut |_| unreachable!());
    assert_eq!(answer, Err(failure));
    db.set_enabled(false, NOW).unwrap();
    let mut calls = vec![];
    let answer = store.try_submission_consent(&"a".repeat(64), &mut |response| {
        calls.push(response);
        Value::Null
    });
    assert_eq!((answer, calls), (Ok(Value::Null), vec![Consent::Refused]));
    let row = Record::from_row(Map::new());
    let ledger = Guarded::null();
    let old = store
        .reserve_record(row.to_row(), NOW, &ledger, None)
        .unwrap();
    let new = store
        .try_reserve_record(row.as_ref(), NOW, &ledger, None)
        .unwrap();
    assert_eq!(new, ClaimDecision::from(old));
}

#[test]
fn a_failed_guard_neither_enters_nor_loses_the_store_message() {
    let home = Home::new("typed-guard-failure");
    let mut db = Store::open(&home.0, Arc::new(Links)).unwrap();
    db.close();
    let store: Caught<dyn car_engine::Store> = Caught(Box::new(EngineStore(Rc::new(db), None)));
    let mut body = |_| unreachable!();
    let id = "a".repeat(64);
    let record = Record::from_row(Map::from([("interruption_id".into(), id.as_str().into())]));
    for failure in [
        store
            .try_submission_consent(&id, &mut |_| unreachable!())
            .unwrap_err(),
        store.try_submission_guard(&id, &mut body).unwrap_err(),
        store
            .try_errand_guard(&mut || unreachable!(), &mut body)
            .unwrap_err(),
        store
            .try_record_guard(record.as_ref(), &Guarded::null(), NOW, &mut body)
            .unwrap_err(),
        store
            .try_release_claim(&id, "waiting_retry", "why", NOW, Some(NOW))
            .unwrap_err(),
        store
            .try_refund_launch(
                record.as_ref(),
                &Value::Null,
                "waiting_retry",
                "why",
                NOW,
                NOW,
            )
            .unwrap_err(),
    ] {
        assert_eq!(failure, Fault::of("StoreError", "Store is closed"));
    }
}
