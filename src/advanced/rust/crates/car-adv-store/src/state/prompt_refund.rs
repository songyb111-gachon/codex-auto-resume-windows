use super::*;

#[test]
fn replacement_refunds_only_the_unsent_claim() {
    use crate::ledger::{Answer, ClaimLedger};
    let home = scratch("image");
    let s = &home.0;
    let when = When {
        home: string("local"),
        ..times(3)
    };
    let id = int(s
        .add_prompt(
            &string(THREAD),
            &string("repeat"),
            &string("recurring"),
            &when,
        )
        .unwrap());
    assert!(occur(s, &id));
    s.writing(|db| {
        super::super::sql::exec(
            db,
            "INSERT INTO arming(capability,state,since,actor) VALUES ('prompt_queue','armed',?,'dashboard')",
            &[Value::Float(NOW)],
        )?;
        s.record_spend(
            db,
            "main",
            &string("prompt_queue"),
            &string(THREAD),
            &Value::Null,
            &Value::Float(NOW - 3600.),
        )
    })
    .unwrap();
    let key = string(&"b".repeat(64));
    let mut core = rusqlite::Connection::open_in_memory().unwrap();
    core.execute_batch("CREATE TABLE interruptions(thread_id,state,queue_id,attempt_count,submitted_at,last_claim_at)").unwrap();
    assert!(s.attach(&core).unwrap());
    let claim = core.transaction().unwrap();
    let row = [
        ("record_id".into(), key.clone()),
        ("thread_id".into(), string(THREAD)),
        ("phase".into(), string("claim")),
    ];
    assert_eq!(
        ClaimLedger { state: s }
            .record_in(&claim, &row.into_iter().collect(), NOW, || Some(
                "local".into()
            ))
            .unwrap(),
        Answer::Defer
    );
    claim.commit().unwrap();
    s.prompt_moved(
        &key,
        &string("waiting"),
        &Value::Null,
        &Value::Null,
        &string("usage"),
        &string("usage_recheck_failed"),
    )
    .unwrap();
    moved(s, "released");
    let rows = s.records_on(&string(THREAD)).unwrap();
    assert_eq!(rows[0]["state"], string("waiting"));
    assert_eq!(rows[0]["claims"], int(0));
    assert_eq!(rows[0]["claimed_at"], Value::Null);
    assert_eq!(s.prompt(&id).unwrap().unwrap()["sent_count"], int(0));
    let units = |since: f64| {
        s.writing(|db| {
            super::super::sql::number(
                db,
                "SELECT count(*) FROM spend WHERE at>=?",
                &[Value::Float(since)],
            )
        })
        .unwrap()
    };
    assert_eq!(units(NOW), 0);
    assert_eq!(units(0.), 1);
}
