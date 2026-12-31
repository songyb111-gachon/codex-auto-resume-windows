//! What may leave: a claim's own launch, under the permission it was claimed with, and nothing told late.
#![cfg(test)]

use super::*;
use crate::ledger::{Answer, ClaimLedger, held_by_records};
use crate::state::arming::Move;
use crate::state::sql;
use car_machine::json::{Map, NULL};
use rusqlite::Connection;

const KINDS: [&str; 4] = [
    "prompt_queue",
    "reset_message",
    "empty_response",
    "codex_chat",
];

fn key() -> Value {
    string(&"b".repeat(64))
}

/// A process of its own on the same state.
fn another(s: &AdvancedState) -> AdvancedState {
    AdvancedState::new(
        s.paths.clone(),
        Arc::clone(&s.registry),
        Box::new(|| NOW),
        Arc::new(Fixed),
    )
}

/// One message of `capability`, due, its capability on.
fn due(name: &str, capability: &str) -> Scratch {
    let home = scratch(&format!("{name}_{capability}"));
    let s = &home.0;
    let (thread, words, at) = (string(THREAD), string("due"), Value::Float(NOW - 10.));
    match capability {
        "prompt_queue" => {
            let when = When {
                at: Value::Float(NOW),
                home: string("local"),
                ..When::default()
            };
            let id = s.add_prompt(&thread, &words, &string("at_time"), &when);
            assert!(occur(s, &int(id.unwrap())));
        }
        "reset_message" => {
            let (no, bucket) = (Value::Bool(false), string("codex"));
            s.add_reset_rule(
                &string(capability),
                &bucket,
                &int(300),
                &int(1),
                &no,
                &no,
                &thread,
                &words,
                &key(),
                &at,
            )
            .unwrap();
            write(s, "UPDATE reset_rules SET state='ready'");
        }
        "empty_response" => assert!(
            s.add_continuation(
                &key(),
                &string(capability),
                &string("empty_response"),
                &thread,
                &words,
                &int(0),
                &int(1),
                &at,
            )
            .unwrap()
        ),
        _ => {
            s.add_chat(&thread, &words, &key(), &at).unwrap();
        }
    }
    write(s, &format!("UPDATE records SET created_at={}", NOW - 10.));
    turn(s, capability, "armed", NOW - 20.);
    home
}

fn write(s: &AdvancedState, statement: &str) {
    s.writing(|db| {
        db.execute_batch(statement).unwrap();
        Ok(())
    })
    .unwrap();
}

fn turn(s: &AdvancedState, capability: &str, state: &str, at: f64) {
    let options = Move {
        actor: string("dashboard"),
        at: Value::Float(at),
        ..Move::default()
    };
    s.move_capability(&string(capability), &string(state), &options)
        .unwrap();
}

fn db(s: &AdvancedState) -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE interruptions(thread_id,state,queue_id,attempt_count,submitted_at,last_claim_at)").unwrap();
    assert!(s.attach(&db).unwrap());
    db
}

fn phase(s: &AdvancedState, phase: &str, at: f64) -> Answer {
    let mut db = db(s);
    let tx = db.transaction().unwrap();
    let row = Map::from_iter([
        ("record_id".into(), key()),
        ("thread_id".into(), string(THREAD)),
        ("phase".into(), string(phase)),
        ("turn_idle".into(), Value::Bool(true)),
    ]);
    let answer = ClaimLedger { state: s }
        .record_in(&tx, &row, at, || Some("local".into()))
        .unwrap();
    tx.commit().unwrap();
    answer
}

/// What core tells of the message, whichever kind it is.
fn tell(s: &AdvancedState, movement: &str, at: f64) {
    told(s, movement, at, &NULL, &NULL);
}

fn told(s: &AdvancedState, movement: &str, at: f64, gate: &Value, reason: &Value) {
    told_why(s, movement, at, gate, reason);
}

/// What the state answers of it: None where nothing was taken.
fn told_of(s: &AdvancedState, movement: &str, at: f64) -> Option<sql::Row> {
    told_why(s, movement, at, &NULL, &NULL)
}

fn told_why(
    s: &AdvancedState,
    movement: &str,
    at: f64,
    gate: &Value,
    reason: &Value,
) -> Option<sql::Row> {
    let (key, movement, at) = (key(), string(movement), Value::Float(at));
    let mut row = s
        .record_moved(&key, &movement, gate, reason, &at, &NULL)
        .unwrap();
    if row.is_none() {
        row = s.continuation_moved(&key, &movement, &at, &NULL).unwrap();
    }
    if row.is_none() {
        row = s
            .prompt_moved(&key, &movement, &at, &NULL, gate, reason)
            .unwrap();
    }
    if row.is_none() {
        row = s
            .chat_queue_moved(&key, &movement, reason, &at, &NULL)
            .unwrap();
    }
    row
}

fn record(s: &AdvancedState) -> sql::Row {
    s.records_on(&string(THREAD)).unwrap().remove(0)
}

fn spent(s: &AdvancedState) -> i64 {
    s.writing(|db| sql::number(db, "SELECT count(*) FROM spend", &[]))
        .unwrap()
}

/// How many words are still kept.
fn words(s: &AdvancedState) -> i64 {
    s.writing(|db| {
        sql::number(
            db,
            "SELECT (SELECT count(*) FROM prompts WHERE words IS NOT NULL)
             + (SELECT count(*) FROM reset_rules WHERE words IS NOT NULL)
             + (SELECT count(*) FROM continuations WHERE words IS NOT NULL)
             + (SELECT count(*) FROM chat_messages WHERE words IS NOT NULL)",
            &[],
        )
    })
    .unwrap()
}

/// Whether the message ended: no words are kept of it, and nothing of it is offered again.
fn ended(s: &AdvancedState) -> bool {
    get(&record(s), "state") == &string("cancelled") && words(s) == 0
}

fn conversation_off(s: &AdvancedState, at: f64) {
    let (thread, at, why) = (string(THREAD), Value::Float(at), string("conversation_off"));
    s.end_messages_in(&thread, &at).unwrap();
    s.end_continuations(&why, &NULL, &thread, &at).unwrap();
    s.end_prompts(&why, &thread, &at).unwrap();
    s.chat_off_in(&thread, &at).unwrap();
}

#[test]
fn a_permission_taken_away_and_given_back_does_not_let_the_claim_go() {
    for capability in KINDS {
        for (how, before) in [
            ("capability", "launch"),
            ("capability", "confirm"),
            ("conversation", "launch"),
            ("conversation", "confirm"),
        ] {
            let told = format!("{capability}, {how} before the {before}");
            let home = due(&format!("back_{how}_{before}"), capability);
            let s = &home.0;
            let window = another(s);
            assert_eq!(phase(s, "claim", NOW), Answer::Defer, "{told}");
            if before == "confirm" {
                assert_eq!(phase(s, "launch", NOW + 1.), Answer::Defer, "{told}");
            }
            if how == "capability" {
                turn(&window, capability, "off", NOW + 1.);
                turn(&window, capability, "armed", NOW + 1.);
            } else {
                conversation_off(&window, NOW + 1.);
            }
            window.close();
            assert_eq!(phase(s, before, NOW + 1.), Answer::Hold, "{told}");
            if get(&record(s), "state") == &string("in_flight") {
                tell(s, "released", NOW + 2.);
            }
            assert!(ended(s), "{told}: {:?}", record(s));
            assert_eq!(phase(s, "claim", NOW + 90_000.), Answer::Hold, "{told}");
        }
    }
}

/// A window of an older version marks nothing on the message, but every change of a choice counts one up.
#[test]
fn a_choice_moved_without_a_mark_on_the_message_stops_it_too() {
    for (name, moved) in [
        ("generation", "UPDATE meta SET generation=generation+1"),
        ("since", "UPDATE arming SET since=since+0.5"),
        ("nothing", ""),
    ] {
        for before in ["launch", "confirm"] {
            let home = due(&format!("moved_{name}_{before}"), "empty_response");
            let s = &home.0;
            assert_eq!(phase(s, "claim", NOW), Answer::Defer);
            if before == "confirm" {
                assert_eq!(phase(s, "launch", NOW + 1.), Answer::Defer);
            }
            write(s, moved);
            let wanted = match name {
                "nothing" => Answer::Defer,
                _ => Answer::Hold,
            };
            assert_eq!(phase(s, before, NOW + 1.), wanted, "{name} {before}");
        }
    }
}

#[test]
fn a_process_that_ended_gives_back_no_message_that_was_withdrawn() {
    for capability in KINDS {
        let home = due("restart", capability);
        let s = &home.0;
        assert_eq!(phase(s, "claim", NOW), Answer::Defer);
        let next = another(s);
        conversation_off(&next, NOW + 1.);
        let (after, at) = (int(600), Value::Float(NOW + 700.));
        next.release_unlaunched(&at).unwrap();
        next.release_unlaunched_continuations(&after, &at).unwrap();
        next.release_unlaunched_prompts(&after, &at).unwrap();
        next.release_unlaunched_chats(&after, &at).unwrap();
        next.close();
        assert!(ended(s), "{capability}: {:?}", record(s));
    }
}

/// It went out before the withdrawal reached it: it is watched as any other that did.
#[test]
fn a_message_that_left_after_all_is_watched_and_not_taken_back() {
    for capability in ["prompt_queue", "reset_message", "empty_response"] {
        let home = due("left", capability);
        let s = &home.0;
        assert_eq!(phase(s, "claim", NOW), Answer::Defer);
        assert_eq!(phase(s, "launch", NOW + 1.), Answer::Defer);
        assert_eq!(phase(s, "confirm", NOW + 1.), Answer::Defer);
        conversation_off(s, NOW + 2.);
        tell(s, "sent", NOW + 3.);
        let row = record(s);
        assert_eq!(get(&row, "state"), &string("in_flight"), "{capability}");
        let withdraw = s
            .writing(|db| sql::number(db, "SELECT withdraw FROM records", &[]))
            .unwrap();
        assert_eq!(withdraw, 0, "{capability}");
        if capability == "prompt_queue" {
            // What a person asks for after that stands, and hearing of the receipt once more does not undo it.
            s.cancel_prompt(&int(1), &Value::Float(NOW + 4.)).unwrap();
            tell(s, "sent", NOW + 5.);
            let withdraw = s.writing(|db| sql::number(db, "SELECT withdraw FROM records", &[]));
            assert_eq!(withdraw.unwrap(), 1);
        }
        tell(s, "delivered", NOW + 9.);
        assert_eq!(get(&record(s), "state"), &string("finished"));
    }
}

#[test]
fn an_answer_that_came_late_touches_only_its_own_claim() {
    for capability in KINDS {
        for (movement, same_time) in [
            ("released", false),
            ("not_started", false),
            ("released", true),
        ] {
            let told = format!("{capability} {movement} {same_time}");
            let home = due(&format!("late_{movement}_{same_time}"), capability);
            let slow = &home.0;
            assert_eq!(phase(slow, "claim", NOW), Answer::Defer, "{told}");
            // It stalled: another process gave the claim back, still paid, and made one of its own.
            let next = another(slow);
            write(&next, "UPDATE records SET state='waiting'");
            let again = NOW + 1000.;
            assert_eq!(phase(&next, "claim", again), Answer::Defer, "{told}");
            if same_time {
                // A clock set back gives both the one time; what they paid is still not the same.
                write(
                    &next,
                    &format!("UPDATE records SET claimed_at={NOW}; UPDATE spend SET at={NOW}"),
                );
            }
            let before = (record(slow), spent(slow));
            tell(slow, movement, NOW + 1001.);
            assert_eq!((record(slow), spent(slow)), before, "{told}");
            assert_eq!(phase(slow, "launch", NOW + 1001.), Answer::Hold, "{told}");
            if !same_time {
                assert_eq!(phase(&next, "launch", NOW + 1002.), Answer::Defer, "{told}");
                tell(slow, movement, NOW + 1003.);
                assert_eq!(phase(&next, "confirm", NOW + 1002.), Answer::Defer);
                tell(&next, "sent", NOW + 1004.);
                tell(slow, movement, NOW + 1005.);
                assert_eq!(get(&record(slow), "state"), &string("in_flight"), "{told}");
                assert_eq!(spent(slow), 2, "{told}");
            }
            next.close();
        }
    }
}

/// Only a look before a launch says that the conversation went on, so in flight that word is about a claim.
#[test]
fn a_look_that_came_late_ends_no_other_claim() {
    for capability in KINDS {
        for claimed in [true, false] {
            let told = format!("{capability}, a claim of its own: {claimed}");
            let home = due(&format!("look_{claimed}"), capability);
            let slow = &home.0;
            let next = another(slow);
            if claimed {
                assert_eq!(phase(slow, "claim", NOW), Answer::Defer, "{told}");
                // It stalled past the lock: another process gave the claim back, still paid, and made its own.
                write(&next, "UPDATE records SET state='waiting'");
            }
            let again = NOW + 1000.;
            assert_eq!(phase(&next, "claim", again), Answer::Defer, "{told}");
            let kept = |when: &str| {
                let before = (record(slow), words(slow), spent(slow));
                let row = told_of(slow, "superseded", again + 5.);
                assert_eq!(row, None, "{told}, {when}");
                let after = (record(slow), words(slow), spent(slow));
                assert_eq!(after, before, "{told}, {when}");
            };
            kept("claimed");
            assert_eq!(phase(&next, "launch", again + 1.), Answer::Defer);
            kept("launching");
            assert_eq!(phase(&next, "confirm", again + 1.), Answer::Defer);
            tell(&next, "sent", again + 2.);
            kept("sent");
            write(
                &next,
                "UPDATE records SET queue_id='01234567-89ab-7def-8123-456789abcdef'",
            );
            kept("in the queue");
            next.close();
            // What is seen of the message itself is true whoever tells it: the record is not left open.
            assert!(told_of(slow, "delivered", again + 9.).is_some(), "{told}");
            assert_eq!(get(&record(slow), "state"), &string("finished"), "{told}");
        }
    }
}

#[test]
fn a_try_ends_its_own_claim_and_what_waits_and_a_restart_ends_the_rest() {
    for capability in KINDS {
        for how in ["claimed", "waiting", "unproven", "returned"] {
            let told = format!("{capability} {how}");
            let home = due(&format!("own_{how}"), capability);
            let s = &home.0;
            let next = another(s);
            if how != "waiting" {
                assert_eq!(phase(s, "claim", NOW), Answer::Defer, "{told}");
            }
            let (from, movement) = match how {
                "claimed" => (s, "superseded"),
                "unproven" => {
                    assert_eq!(phase(s, "launch", NOW + 1.), Answer::Defer, "{told}");
                    (&next, "unproven")
                }
                "returned" => {
                    assert_eq!(told_of(&next, "superseded", NOW + 1.), None, "{told}");
                    let (after, at) = (int(600), Value::Float(NOW + 700.));
                    next.release_unlaunched(&at).unwrap();
                    next.release_unlaunched_continuations(&after, &at).unwrap();
                    next.release_unlaunched_prompts(&after, &at).unwrap();
                    next.release_unlaunched_chats(&after, &at).unwrap();
                    (&next, "superseded")
                }
                _ => (&next, "superseded"),
            };
            assert!(told_of(from, movement, NOW + 90_000.).is_some(), "{told}");
            assert_eq!(get(&record(s), "state"), &string("finished"), "{told}");
            assert_eq!(words(s), 0, "{told}");
            assert_eq!(told_of(from, movement, NOW + 90_001.), None, "{told}: once");
            next.close();
        }
    }
}

#[test]
fn what_a_person_takes_back_ends_whoever_claimed_it() {
    for capability in KINDS {
        let home = due("taken_back", capability);
        let s = &home.0;
        assert_eq!(phase(s, "claim", NOW), Answer::Defer);
        assert_eq!(phase(s, "launch", NOW + 1.), Answer::Defer);
        write(s, "UPDATE records SET withdraw=1");
        let next = another(s);
        assert!(told_of(&next, "withdrawn", NOW + 2.).is_some());
        next.close();
        assert!(ended(s), "{capability}: {:?}", record(s));
    }
}

#[test]
fn a_claim_that_is_not_refunded_leaves_the_wait_where_it_was() {
    let paced = (string("submission_safe"), string("held"));
    for capability in KINDS {
        for launched in [true, false] {
            let home = due(&format!("wait_{launched}"), capability);
            let s = &home.0;
            for at in [NOW, NOW + 90_000.] {
                told(s, "waiting", at - 1., &paced.0, &paced.1);
                let since = get(&record(s), "created_at").clone();
                assert_eq!(phase(s, "claim", at), Answer::Defer);
                if launched {
                    assert_eq!(phase(s, "launch", at + 1.), Answer::Defer);
                    tell(s, "not_started", at + 2.);
                } else {
                    let (after, at) = (int(600), Value::Float(at + 700.));
                    s.release_unlaunched(&at).unwrap();
                    s.release_unlaunched_continuations(&after, &at).unwrap();
                    s.release_unlaunched_prompts(&after, &at).unwrap();
                    s.release_unlaunched_chats(&after, &at).unwrap();
                }
                let row = record(s);
                assert_eq!(get(&row, "state"), &string("waiting"), "{capability}");
                assert_eq!(get(&row, "created_at"), &since, "{capability} at {at}");
                assert_eq!(get(&row, "finished_at"), &Value::Null, "{capability}");
            }
            assert_eq!(spent(s), 2, "{capability}: neither is refunded");
        }
    }
}

fn holds(s: &AdvancedState, at: f64) -> bool {
    held_by_records(&db(s), &string(THREAD), at, &[], 5).unwrap()
}

#[test]
fn a_return_is_known_whatever_the_clock_said() {
    // The last seconds a double writes this finely: a minute on, the sum is rounded and no longer differs by sixty.
    let edge = f64::from(1u32 << 31) - 30.0;
    for step in 1..40 {
        let at = edge + f64::from(step) / f64::from(1 << 22);
        let home = due(&format!("clock_{step}"), "prompt_queue");
        let s = &home.0;
        assert_eq!(phase(s, "claim", at), Answer::Defer);
        tell(s, "released", at);
        assert!(holds(s, at + 59.), "{at}");
        assert!(!holds(s, at + 61.), "{at}");
        assert_eq!(phase(s, "claim", at + 61.), Answer::Defer);
        tell(s, "released", at + 61.);
        assert!(holds(s, at + 61. + 119.), "{at}: the second wait is longer");
        assert!(!holds(s, at + 61. + 121.), "{at}");
    }
}

#[test]
fn a_return_written_before_the_clock_was_set_back_holds_nothing() {
    let home = due("set_back", "prompt_queue");
    let s = &home.0;
    let ahead = NOW + 1_000_000.;
    assert_eq!(phase(s, "claim", ahead), Answer::Defer);
    tell(s, "released", ahead);
    assert!(holds(s, ahead + 59.));
    assert!(!holds(s, NOW));
    let shown = s.prompts(&NULL, &NULL).unwrap().remove(0);
    assert_eq!(shown.get("retry_at"), None);
    assert_eq!(phase(s, "claim", NOW), Answer::Defer);
    tell(s, "released", NOW + 1.);
    assert!(holds(s, NOW + 60.));
    assert!(!holds(s, NOW + 61.), "and it is no part of a streak");
}

#[test]
fn once_the_return_is_over_the_wait_for_the_pace_starts_the_wait_again() {
    let paced = (string("submission_safe"), string("held"));
    for capability in ["prompt_queue", "reset_message"] {
        let home = due("paced", capability);
        let s = &home.0;
        assert_eq!(phase(s, "claim", NOW), Answer::Defer);
        tell(s, "released", NOW + 1.);
        told(s, "waiting", NOW + 30., &paced.0, &paced.1);
        assert_eq!(get(&record(s), "created_at"), &Value::Float(NOW + 1.));
        assert!(holds(s, NOW + 60.));
        for at in [NOW + 61., NOW + 80_000., NOW + 160_000.] {
            told(s, "waiting", at, &paced.0, &paced.1);
            assert_eq!(get(&record(s), "created_at"), &Value::Float(at));
            assert!(!holds(s, at));
        }
    }
}

/// v0.6.27 to v0.6.30 give a claim back by its state alone, so what this line had written stays on the waiting row.
#[test]
fn a_row_an_older_version_gave_back_is_no_return_and_waits_for_the_pace_like_any_other() {
    let paced = (string("submission_safe"), string("held"));
    for capability in ["prompt_queue", "reset_message"] {
        let home = due("older", capability);
        let s = &home.0;
        write(
            s,
            &format!(
                "UPDATE records SET state='waiting',claims=1,claimed_at={NOW},created_at={},finished_at={}",
                NOW - 10.,
                NOW + 60.
            ),
        );
        for at in [NOW + 30., NOW + 80_000., NOW + 160_000.] {
            told(s, "waiting", at, &paced.0, &paced.1);
            assert_eq!(
                get(&record(s), "created_at"),
                &Value::Float(at),
                "{capability}"
            );
        }
        assert_eq!(phase(s, "claim", NOW + 160_001.), Answer::Defer);
    }
}

#[test]
fn a_message_that_came_back_no_longer_says_that_a_turn_is_running() {
    for how in ["released", "not_started", "restart"] {
        let home = due(&format!("turn_{how}"), "prompt_queue");
        let s = &home.0;
        write(s, "UPDATE prompts SET reason='turn_running'");
        assert_eq!(phase(s, "claim", NOW), Answer::Defer);
        if how == "restart" {
            let at = Value::Float(NOW + 700.);
            assert_eq!(s.release_unlaunched_prompts(&int(600), &at).unwrap(), 1);
        } else {
            assert_eq!(phase(s, "launch", NOW + 1.), Answer::Defer);
            tell(s, how, NOW + 2.);
        }
        let row = s.prompts(&NULL, &NULL).unwrap().remove(0);
        assert_eq!(get(&row, "record_state"), &string("waiting"), "{how}");
        assert_eq!(get(&row, "reason"), &NULL, "{how}");
    }
}
