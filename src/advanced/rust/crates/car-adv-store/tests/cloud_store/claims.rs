use super::*;
use crate::state::{arming::Move, seam::Tokens};
use car_adv_policy::cloud_failure::Decision;
use car_machine::json::Value;

#[path = "support.rs"]
mod support;
use support::*;

fn proof<'a>(item: &'a Occurrence<'a>) -> ClaimAdmission<'a> {
    ClaimAdmission {
        item,
        since: (AT - 60) as f64,
        generation: 1,
        failure: Decision::OrdinaryLimit,
        returned_at: Some(AT + 45),
    }
}

fn core(state: &AdvancedState) -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE interruptions(thread_id,state,queue_id,submitted_at,last_claim_at,attempt_count)").unwrap();
    assert!(state.attach(&db).unwrap());
    db
}
#[test]
fn writers_and_interrupted_claim() {
    let home = Home::new("claim");
    let state = home.offered();
    let unavailable = home.open();
    let other = home.offered();
    let scope = scope();
    let item = occurrence(&scope);
    let id = item.id().unwrap();
    arm(&state);
    state.observe_cloud(&item, AT).unwrap();
    let mut a = core(&state);
    let mut b = core(&other);
    let evidence = proof(&item);
    let tx = a.transaction().unwrap();
    assert!(
        !unavailable
            .claim_cloud(&tx, &item, &evidence, AT + 50)
            .unwrap()
    );
    assert!(
        !state
            .claim_record(&tx, &Value::from(id.as_str()), &Value::from(AT + 50), true)
            .unwrap()
    );
    assert!(!state.claim_cloud(&tx, &item, &evidence, AT + 44).unwrap());
    assert!(state.claim_cloud(&tx, &item, &evidence, AT + 50).unwrap());
    b.busy_timeout(std::time::Duration::ZERO).unwrap();
    let competing = b.transaction().unwrap();
    assert!(
        matches!(other.claim_cloud(&competing,&item,&evidence,AT+50), Err(crate::state::Error::Sqlite(error)) if error.sqlite_error_code()==Some(rusqlite::ErrorCode::DatabaseBusy))
    );
    competing.rollback().unwrap();
    tx.rollback().unwrap();
    let tx = b.transaction().unwrap();
    assert!(other.claim_cloud(&tx, &item, &evidence, AT + 50).unwrap());
    tx.commit().unwrap();
    let tx = a.transaction().unwrap();
    assert!(!state.claim_cloud(&tx, &item, &evidence, AT + 1000).unwrap());
    tx.rollback().unwrap();
    assert!(!state.cancel_cloud(&id, AT + 51).unwrap());
    assert!(
        !state
            .move_record(
                &Value::from(id.as_str()),
                &Value::lit("waiting"),
                &Value::from(AT + 60)
            )
            .unwrap()
    );
    state.close();
    assert_eq!(state.recover_cloud(AT + 60).unwrap(), 1);
    assert_eq!(state.recover_cloud(AT + 61).unwrap(), 0);
    assert_eq!(
        state.observe_cloud(&item, AT + 62).unwrap(),
        Admission::Duplicate
    );
    assert_eq!(
        state.cloud_rows(&scope).unwrap(),
        [Recovery {
            id,
            thread: THREAD.into(),
            failed_at: AT - 30,
            blocked_at: AT - 40,
            reset_at: Some(AT + 30),
            state: Stage::SubmissionUnknown,
            claimed_at: Some(AT + 50),
            ended_at: Some(AT + 60)
        }]
    );
    assert_eq!(
        a.query_row(
            "SELECT claims,state,(SELECT count(*) FROM advanced.spend) FROM advanced.records",
            [],
            |r| Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?
            ))
        )
        .unwrap(),
        (1, "finished".into(), 1)
    );
}

#[test]
fn a_reset_alone_cannot_spend() {
    let home = Home::new("no-proof");
    let state = home.offered();
    arm(&state);
    let scope = scope();
    let item = occurrence(&scope);
    assert_eq!(
        state.observe_cloud(&item, AT).unwrap(),
        Admission::Added(item.id().unwrap())
    );
    let mut db = core(&state);
    let tx = db.transaction().unwrap();
    let claim = |admission: &ClaimAdmission<'_>, now| {
        state.claim_cloud(&tx, &item, admission, now).unwrap()
    };
    let other = Occurrence {
        turn: "another",
        ..item
    };
    for bad in [
        ClaimAdmission {
            failure: Decision::InsufficientEvidence,
            ..proof(&item)
        },
        ClaimAdmission {
            failure: Decision::LimitByTime,
            ..proof(&item)
        },
        ClaimAdmission {
            returned_at: None,
            ..proof(&item)
        },
        ClaimAdmission {
            generation: 0,
            ..proof(&item)
        },
        ClaimAdmission {
            since: 1.0,
            ..proof(&item)
        },
        ClaimAdmission {
            returned_at: Some(AT + 51),
            ..proof(&item)
        },
        ClaimAdmission {
            returned_at: Some(AT + 44),
            ..proof(&item)
        },
        proof(&other),
    ] {
        assert!(!claim(&bad, AT + 50));
    }
    assert!(!claim(&proof(&item), AT + 76));
    assert_eq!(
        tx.query_row(
            "SELECT claims,state,(SELECT count(*) FROM advanced.spend) FROM advanced.records",
            [],
            |r| r.get::<_, i64>(0).and_then(|n| Ok((
                n,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?
            )))
        )
        .unwrap(),
        (0, "waiting".into(), 0)
    );
    assert!(claim(&proof(&item), AT + 75));
}
