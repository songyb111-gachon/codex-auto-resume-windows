#![cfg(test)]

use super::*;
use crate::ledger::{Answer, ClaimLedger, held_by_records};
use car_machine::json::Map;
use rusqlite::Connection;

fn key() -> Value {
    string(&"b".repeat(64))
}

struct Plug(AdvancedState);
impl car_policy::plug::Plug for Plug {
    fn claim_ledger(
        &self,
        ledger: &mut dyn car_policy::plug::Ledger,
        record: &Value,
        now: f64,
        _: &[car_policy::plug::Point],
    ) -> car_policy::plug::Hook<car_policy::plug::Alternative> {
        use car_policy::plug::{Alternative, Answer as Decision};
        let mut result = Decision::Is(Alternative::Hold);
        ledger.lend(&mut |lent| {
            let db = lent.downcast_ref::<Connection>().unwrap();
            let Value::Object(fields) = record else {
                return;
            };
            if (ClaimLedger { state: &self.0 })
                .record_in(db, fields, now, || Some("local".into()))
                .unwrap()
                == Answer::Defer
            {
                result = Decision::Defer;
            }
        });
        Ok(result)
    }
}

#[test]
fn launch_is_durable_before_the_backend_can_accept() {
    use car_policy::plug::Guarded;
    let home = scheduled("durable");
    let core = car_store::session::Store::open(&home.1, Arc::new(Fixed)).unwrap();
    core.set_enabled(true, NOW).unwrap();
    let s = &home.0;
    let other = AdvancedState::new(
        s.paths.clone(),
        Arc::clone(&s.registry),
        Box::new(|| NOW),
        Arc::new(Fixed),
    );
    let plug = Guarded::new(Box::new(Plug(other)));
    let row = Map::from_iter([
        ("record_id".into(), key()),
        ("thread_id".into(), string(THREAD)),
        ("turn_idle".into(), Value::Bool(true)),
    ]);
    assert!(core.reserve_record(&row, NOW, &plug, None).unwrap().0);
    let reader = Connection::open(&s.path).unwrap();
    let mut started = false;
    let crash = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _: () = core
            .record_guard(&row, &plug, NOW, |allowed| {
                started = allowed;
                panic!("interrupted after the start")
            })
            .unwrap();
    }));
    assert!(crash.is_err() && started);
    let at: Option<f64> = reader
        .query_row("SELECT launching_at FROM prompts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(at, Some(NOW));
    assert!(
        !core
            .record_guard(&row, &plug, NOW, |allowed| allowed)
            .unwrap()
    );
    assert_eq!(
        s.release_unlaunched_prompts(&int(600), &Value::Float(NOW + 1000.))
            .unwrap(),
        0
    );
}

fn scheduled(name: &str) -> Scratch {
    let home = scratch(name);
    let s = &home.0;
    let id = s
        .add_prompt(
            &string(THREAD),
            &string("scheduled"),
            &string("at_time"),
            &When {
                at: Value::Float(NOW),
                home: string("local"),
                ..When::default()
            },
        )
        .unwrap();
    assert!(occur(s, &int(id)));
    s.writing(|db| {
        db.execute("INSERT OR REPLACE INTO arming(capability,state,since,actor) VALUES('prompt_queue','armed',?,'person')",[NOW])?;
        Ok(())
    }).unwrap();
    home
}

fn db(s: &AdvancedState) -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE interruptions(thread_id,state,queue_id,attempt_count,submitted_at,last_claim_at)").unwrap();
    assert!(s.attach(&db).unwrap());
    db
}

fn phase(s: &AdvancedState, phase: &str, at: f64) -> Answer {
    ask(s, key(), phase, at)
}

fn ask(s: &AdvancedState, id: Value, phase: &str, at: f64) -> Answer {
    let mut db = db(s);
    let tx = db.transaction().unwrap();
    let row = Map::from_iter([
        ("record_id".into(), id),
        ("thread_id".into(), string(THREAD)),
        ("phase".into(), string(phase)),
        ("turn_idle".into(), Value::Bool(true)),
    ]);
    let result = ClaimLedger { state: s }
        .record_in(&tx, &row, at, || Some("local".into()))
        .unwrap();
    tx.commit().unwrap();
    result
}

fn release(s: &AdvancedState, at: f64) {
    s.prompt_moved(
        &key(),
        &string("released"),
        &Value::Float(at),
        &Value::Null,
        &Value::Null,
        &Value::Null,
    )
    .unwrap()
    .unwrap();
    s.close();
}

fn holds(s: &AdvancedState, at: f64) -> bool {
    held_by_records(&db(s), &string(THREAD), at, &[], 5).unwrap()
}

#[test]
fn a_failed_return_keeps_both_the_stamp_and_the_debit() {
    let home = scheduled("rollback");
    let s = &home.0;
    assert_eq!(phase(s, "claim", NOW), Answer::Defer);
    assert_eq!(phase(s, "launch", NOW + 1.), Answer::Defer);
    db(s)
        .execute_batch(
            "CREATE TRIGGER advanced.refuse BEFORE UPDATE ON records
        WHEN NEW.state='waiting' BEGIN SELECT RAISE(IGNORE); END;",
        )
        .unwrap();
    assert!(
        s.prompt_moved(
            &key(),
            &string("released"),
            &Value::Float(NOW + 10.),
            &Value::Null,
            &Value::Null,
            &Value::Null,
        )
        .is_err()
    );
    s.close();
    assert!(holds(s, NOW + 1000.));
    assert_eq!(phase(s, "launch", NOW + 1000.), Answer::Hold);
    assert_eq!(
        db(s)
            .query_row("SELECT count(*) FROM advanced.spend", [], |r| r
                .get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[test]
fn chat_and_a_scheduled_message_share_a_streak() {
    let home = scheduled("alternate");
    let s = &home.0;
    let chat = string(&"c".repeat(64));
    s.add_chat(&string(THREAD), &string("chat"), &chat, &Value::Null)
        .unwrap();
    db(s).execute("INSERT OR REPLACE INTO advanced.arming(capability,state,since,actor) VALUES('codex_chat','armed',?,'person')",[NOW]).unwrap();
    assert_eq!(phase(s, "claim", NOW), Answer::Defer);
    release(s, NOW + 1.);
    assert_eq!(ask(s, chat.clone(), "claim", NOW + 60.), Answer::Hold);
    assert_eq!(ask(s, chat.clone(), "claim", NOW + 61.), Answer::Defer);
    s.chat_moved(
        &chat,
        &string("released"),
        &Value::Null,
        &Value::Float(NOW + 64.),
    )
    .unwrap()
    .unwrap();
    assert_eq!(phase(s, "claim", NOW + 183.), Answer::Hold);
    assert_eq!(phase(s, "claim", NOW + 184.), Answer::Defer);
    release(s, NOW + 185.);
    assert!(holds(s, NOW + 424.));
    assert!(!holds(s, NOW + 425.));
}

#[test]
fn four_previous_debits_leave_one_place_after_a_return() {
    let home = scheduled("four");
    let s = &home.0;
    let db = db(s);
    db.execute("INSERT INTO advanced.records(record_id,capability,thread_id,state,created_at,claimed_at,claims,finished_at)
        VALUES(?,'prompt_queue',?,'finished',?3,?3,4,?3)",rusqlite::params!["c".repeat(64),THREAD,NOW-901.]).unwrap();
    assert_eq!(phase(s, "claim", NOW), Answer::Defer);
    release(s, NOW + 1.);
    assert!(!holds(s, NOW + 61.));
    assert_eq!(old_totals(s), (4, Some(NOW - 901.)));
    assert_eq!(phase(s, "claim", NOW + 61.), Answer::Defer);
    moved(s, "unproven");
    assert!(holds(s, NOW + 1000.));
}

#[test]
fn an_older_waiting_claim_and_a_failed_start_remain_paid() {
    let home = scheduled("legacy");
    let s = &home.0;
    db(s)
        .execute("UPDATE advanced.records SET claimed_at=?,claims=1", [NOW])
        .unwrap();
    assert_eq!(phase(s, "claim", NOW + 60.), Answer::Hold);
    assert_eq!(phase(s, "claim", NOW + 900.), Answer::Defer);
    release(s, NOW + 910.);
    assert_eq!(old_totals(s), (1, Some(NOW)));
    assert!(!holds(s, NOW + 970.));
    assert!(held_by_records(&db(s), &string(THREAD), NOW + 970., &[], 1).unwrap());
    assert_eq!(phase(s, "claim", NOW + 970.), Answer::Defer);
    moved(s, "not_started");
    assert!(holds(s, NOW + 1500.));
}

#[test]
fn scheduled_returns_start_the_wait_at_the_guard_refusal() {
    for (name, start, elapsed, late) in [("first", 102., 10., 1040.), ("second", 99., 45., 1227.)] {
        let home = scheduled(name);
        let s = &home.0;
        let claim = NOW + start;
        let back = claim + elapsed;
        assert_eq!(phase(s, "claim", claim), Answer::Defer);
        release(s, back);
        assert!(holds(s, back + 59.));
        assert_eq!(phase(s, "claim", back + 59.), Answer::Hold);
        assert!(!holds(s, back + 60.));
        assert_eq!(phase(s, "claim", back + 60.), Answer::Defer);
        assert_eq!(phase(s, "launch", back + 61.), Answer::Defer);
        moved(s, "sent");
        assert_eq!(phase(s, "claim", NOW + late), Answer::Hold);
    }
}

#[test]
fn repeated_returns_survive_reopening_without_spending_the_day() {
    let home = scheduled("repeated");
    let s = &home.0;
    let mut at = NOW;
    for delay in [60., 120., 240., 480., 900., 900.] {
        assert_eq!(phase(s, "claim", at), Answer::Defer);
        release(s, at + 10.);
        at += delay + 10.;
        assert!(holds(s, at - 1.));
        assert!(!holds(s, at));
        let counts = s
            .spent(&string("prompt_queue"), &string(THREAD), &Value::Float(at))
            .unwrap();
        for name in ["conversation_day", "capability_day", "global_hour"] {
            assert_eq!(get(&counts, name), &int(0), "{name}");
        }
    }
    assert_eq!(phase(s, "claim", at), Answer::Defer);
    assert_eq!(phase(s, "launch", at), Answer::Defer);
    assert_eq!(phase(s, "launch", at), Answer::Hold);
}

fn old_totals(s: &AdvancedState) -> (i64, Option<f64>) {
    db(s)
        .query_row(
            "SELECT coalesce(sum(max(claims,1)),0),max(claimed_at) FROM advanced.records WHERE claimed_at>?",
            [NOW - 86400.],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap()
}

#[test]
fn old_readers_charge_in_flight_and_uncertain_but_keep_the_last_daily_slot() {
    let home = scheduled("older");
    let s = &home.0;
    assert_eq!(phase(s, "claim", NOW), Answer::Defer);
    assert_eq!(old_totals(s), (1, Some(NOW)));
    release(s, NOW + 10.);
    assert_eq!(old_totals(s), (0, None));
    assert_eq!(phase(s, "claim", NOW + 70.), Answer::Defer);
    assert_eq!(phase(s, "launch", NOW + 71.), Answer::Defer);
    moved(s, "unproven");
    assert_eq!(old_totals(s), (1, Some(NOW + 70.)));
}

#[test]
fn restart_never_refunds_an_in_flight_or_uncertain_send() {
    for (name, launch) in [("claimed", false), ("launched", true)] {
        let home = scheduled(name);
        let s = &home.0;
        assert_eq!(phase(s, "claim", NOW), Answer::Defer);
        if launch {
            assert_eq!(phase(s, "launch", NOW), Answer::Defer);
        }
        s.close();
        assert!(holds(s, NOW + 901.));
        assert_eq!(phase(s, "claim", NOW + 901.), Answer::Hold);
        let n = s
            .release_unlaunched_prompts(&int(600), &Value::Float(NOW + 600.))
            .unwrap();
        assert_eq!(n, i64::from(!launch));
        if launch {
            moved(s, "unproven");
        }
        assert!(holds(s, NOW + 899.));
        assert!(!holds(s, NOW + 900.));
        assert_eq!(
            get(
                &s.spent(
                    &string("prompt_queue"),
                    &string(THREAD),
                    &Value::Float(NOW + 900.)
                )
                .unwrap(),
                "conversation_day"
            ),
            &int(1)
        );
        assert_eq!(
            phase(s, "claim", NOW + 900.),
            if launch { Answer::Hold } else { Answer::Defer }
        );
    }
}

#[test]
fn every_phase_requires_the_one_live_assignment_and_the_home_it_names() {
    let home = scheduled("home_checks");
    let s = &home.0;
    let db = db(s);
    let ledger = ClaimLedger { state: s };
    let note = |id: i64, path: &str| super::super::prompt_save::note(&int(id), path);
    let check = |phase, current: Option<&str>| {
        let row = Map::from_iter([
            ("record_id".into(), key()),
            ("thread_id".into(), string(THREAD)),
            ("phase".into(), string(phase)),
            ("turn_idle".into(), Value::Bool(true)),
        ]);
        let tx = db.unchecked_transaction().unwrap();
        let answer = ledger
            .record_in(&tx, &row, NOW, || current.map(str::to_owned))
            .unwrap();
        tx.commit().unwrap();
        answer
    };
    for phase in ["claim", "launch", "confirm"] {
        for path in [None, Some(""), Some("foreign")] {
            assert_eq!(check(phase, path), Answer::Hold);
        }
        let write = |statement: &str| db.execute_batch(statement).unwrap();
        let (own, foreign) = (note(1, "local"), note(1, "foreign"));
        let (missing, back) = (
            "DELETE FROM advanced.options WHERE choice LIKE 'home:1:%'",
            format!("INSERT INTO advanced.options VALUES('prompt_queue','{own}',1)"),
        );
        // Unreadable, missing, another's, or two of them: none of these is an assignment to this home.
        for changed in [
            "UPDATE advanced.options SET choice='home:1:changed' WHERE choice LIKE 'home:1:%'"
                .into(),
            "UPDATE advanced.options SET value=2 WHERE choice LIKE 'home:1:%'".into(),
            missing.to_owned(),
            format!("UPDATE advanced.options SET choice='{foreign}' WHERE choice LIKE 'home:1:%'"),
            format!("INSERT INTO advanced.options VALUES('prompt_queue','{foreign}',1)"),
        ] {
            write(&changed);
            assert_eq!(
                check(phase, Some("local")),
                Answer::Hold,
                "{phase}: {changed}"
            );
            write(missing);
            write(&back);
        }
        assert_eq!(check(phase, Some("local")), Answer::Defer);
    }
    release(s, NOW + 1.);
    assert_eq!(old_totals(s), (0, None));
    assert_eq!(
        s.records_on(&string(THREAD)).unwrap()[0]["state"],
        string("waiting")
    );
}

#[test]
fn a_changed_executable_refunds_once_and_keeps_the_retry_delay() {
    let home = scheduled("changed_exe");
    let s = &home.0;
    assert_eq!(phase(s, "claim", NOW), Answer::Defer);
    s.prompt_moved(
        &key(),
        &string("waiting"),
        &Value::Float(NOW + 1.),
        &Value::Null,
        &string("usage"),
        &string("usage_recheck_failed"),
    )
    .unwrap();
    assert_eq!(old_totals(s), (1, Some(NOW)));
    release(s, NOW + 2.);
    assert_eq!(old_totals(s), (0, None));
    assert!(holds(s, NOW + 61.));
    assert!(!holds(s, NOW + 62.));
}

#[test]
fn due_message_return_time_only_while_waiting() {
    let home = scheduled("shown");
    let s = &home.0;
    let next = || {
        s.prompts(&Value::Null, &Value::Null).unwrap()[0]
            .get("retry_at")
            .cloned()
    };
    assert_eq!(next(), None);
    assert_eq!(phase(s, "claim", NOW), Answer::Defer);
    assert_eq!(next(), None);
    release(s, NOW + 1.);
    assert_eq!(next(), Some(Value::Float(NOW + 61.)));
    assert_eq!(phase(s, "claim", NOW + 61.), Answer::Defer);
    assert_eq!(next(), None);
    release(s, NOW + 62.);
    assert_eq!(next(), Some(Value::Float(NOW + 182.)));
}
