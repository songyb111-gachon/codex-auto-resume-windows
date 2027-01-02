//! Admission and claim of a conversation that is known by the time of its last activity alone.
use super::*;
use car_adv_policy::cloud_time::{Due, History, Look, Owner, RULE, Reading, Shown, Stopped, Usage};

const CLOSED: i64 = AT;
const LAST: i64 = AT + 1200;
const OPENED: i64 = LAST + 60;
const NOW: i64 = OPENED + 240;

fn owner(scope: &Scope) -> Owner {
    Owner::new(scope, "home").unwrap()
}
fn note(state: &AdvancedState, usage: Usage, from: i64, until: i64) -> History {
    let mut history = History::default();
    for at in (from..=until).step_by(60) {
        let owner = owner(&scope());
        history = state
            .note_cloud_usage(Reading { owner, usage, at }, 0)
            .unwrap();
    }
    history
}
fn looks(owner: &Owner, updated: i64) -> [Look<'_>; 2] {
    [NOW - 120, NOW].map(|at| {
        let minutes = (at - updated) / 60 * 60;
        Look {
            owner,
            thread: THREAD,
            updated: Shown {
                printed: Some(updated),
                age: Some((minutes, minutes + 60)),
            },
            witness: None,
            running: None,
            at,
        }
    })
}
fn stopped(history: &History, updated: i64) -> Stopped {
    let owner = owner(&scope());
    RULE.stopped(history, &looks(&owner, updated)[1]).unwrap()
}
fn due(history: &History, updated: i64) -> Due {
    let owner = owner(&scope());
    let [first, second] = looks(&owner, updated);
    RULE.due(history, &first, &second, NOW).unwrap()
}
fn core(state: &AdvancedState) -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE interruptions(thread_id,state,queue_id,submitted_at,last_claim_at,attempt_count)").unwrap();
    assert!(state.attach(&db).unwrap());
    db
}
/// Claims, and reads back whether it was committed.
fn claim(state: &AdvancedState, due: &Due, armed: &Armed, now: i64) -> bool {
    let mut db = core(state);
    let tx = db.transaction().unwrap();
    let done = state.claim_stopped(&tx, due, armed, now).unwrap();
    tx.commit().unwrap();
    done
}
fn only(state: &AdvancedState) -> Recovery {
    let mut rows = state.cloud_rows(&scope()).unwrap();
    assert_eq!(rows.len(), 1);
    rows.pop().unwrap()
}
fn ready(home: &Home) -> (AdvancedState, History) {
    let state = home.offered();
    arm(&state);
    note(&state, Usage::Closed, CLOSED, LAST);
    let history = note(&state, Usage::Open, OPENED, NOW);
    (state, history)
}

#[test]
fn a_conversation_waits_through_the_closed_time_and_is_claimed_once_after_it() {
    let home = Home::new("stopped");
    let state = home.offered();
    arm(&state);
    let closed = note(&state, Usage::Closed, CLOSED, LAST);
    let first = stopped(&closed, CLOSED + 5);
    let id = stopped_id(&first);
    assert_eq!(
        state.observe_stopped(&first, LAST).unwrap(),
        Admission::Added(id.clone())
    );
    assert_eq!(only(&state).state, Stage::LimitSeen);
    // The person wrote meanwhile. It is the same closed time and the same row, with the newer activity.
    let second = stopped(&closed, CLOSED + 600);
    assert_eq!(stopped_id(&second), id);
    assert_eq!(
        state.observe_stopped(&second, LAST).unwrap(),
        Admission::Duplicate
    );
    assert_eq!(
        (only(&state).state, only(&state).failed_at),
        (Stage::LimitSeen, CLOSED + 600)
    );
    // A restart keeps the name of the closed time.
    state.close();
    let state = home.offered();
    assert_eq!(state.cloud_usage().unwrap(), closed);
    // Older versions name every table they do not know as a damaged file. They see neither of these two.
    let seen: i64 = state
        .read(|db| {
            let sql = "SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'";
            Ok(db.unwrap().query_row(sql, [], |row| row.get(0))?)
        })
        .unwrap();
    assert_eq!(seen as usize, schema::TABLES.len());
    let opened = note(&state, Usage::Open, OPENED, NOW);
    let armed = state.cloud_armed().unwrap().unwrap();
    // What was judged before the newer activity gives no claim, nor does a row that knows no opening yet.
    let (old, new) = (due(&opened, CLOSED + 5), due(&opened, CLOSED + 600));
    assert!(!claim(&state, &new, &armed, NOW));
    assert_eq!(
        state.observe_stopped(new.stopped(), NOW).unwrap(),
        Admission::Duplicate
    );
    assert_eq!(
        only(&state),
        Recovery {
            id: id.clone(),
            thread: THREAD.into(),
            failed_at: CLOSED + 600,
            blocked_at: CLOSED,
            reset_at: Some(OPENED),
            state: Stage::ResetKnown,
            claimed_at: None,
            ended_at: None
        }
    );
    assert!(!claim(&state, &old, &armed, NOW));
    for wrong in [
        Armed {
            generation: armed.generation + 1,
            ..armed
        },
        Armed {
            since: armed.since + 1.0,
            ..armed
        },
    ] {
        assert!(!claim(&state, &new, &wrong, NOW));
    }
    assert!(!claim(&state, &new, &armed, NOW + 31));
    assert!(!claim(&home.open(), &new, &armed, NOW));
    assert!(claim(&state, &new, &armed, NOW + 30));
    assert!(!claim(&state, &new, &armed, NOW + 30));
    assert_eq!(only(&state).state, Stage::Claimed);
    assert_eq!(only(&state).claimed_at, Some(NOW + 30));
}

#[test]
fn no_answer_of_the_sender_gives_the_closed_time_a_second_message() {
    use Stage::*;
    let ways: [&[Stage]; 11] = [
        &[Finished],
        &[Sent, Answering, Finished],
        &[Sent, EndUnseen],
        &[NotSent],
        &[Elsewhere],
        &[Sent, Elsewhere],
        &[Sent, LimitAgain],
        &[Sent, Answering, Failed],
        &[SubmissionUnknown],
        &[Cancelled],
        &[Sent, NotSent],
    ];
    for (n, way) in ways.into_iter().enumerate() {
        let home = Home::new(&format!("way-{n}"));
        let (state, history) = ready(&home);
        let due = due(&history, CLOSED + 5);
        let Admission::Added(id) = state.observe_stopped(due.stopped(), NOW).unwrap() else {
            panic!()
        };
        // Nothing is seen of a row that was never claimed.
        assert!(!state.move_cloud(&id, way[0], NOW).unwrap());
        let armed = state.cloud_armed().unwrap().unwrap();
        assert!(claim(&state, &due, &armed, NOW));
        let mut last = Claimed;
        for (step, stage) in way.iter().enumerate() {
            let allowed = !matches!((last, stage), (_, Cancelled) | (Sent, NotSent));
            assert_eq!(
                state
                    .move_cloud(&id, *stage, NOW + 1 + step as i64)
                    .unwrap(),
                allowed
            );
            if allowed {
                last = *stage;
            }
        }
        // The watcher starts again: what is still in flight ends as what is known of it.
        let settled = usize::from(matches!(last, Claimed | Sent));
        assert_eq!(state.recover_cloud(NOW + 9).unwrap(), settled);
        let end = match last {
            Claimed => SubmissionUnknown,
            Sent => EndUnseen,
            end => end,
        };
        let row = only(&state);
        assert_eq!(row.state, end);
        assert!(row.ended_at.is_some());
        for stage in [Claimed, Sent, Answering, Finished, NotSent, ResetKnown] {
            assert!(!state.move_cloud(&id, stage, NOW + 10).unwrap());
        }
        // Neither the same activity nor another one in this closed time opens it again.
        for updated in [CLOSED + 5, CLOSED + 900] {
            let again = stopped(&history, updated);
            assert_eq!(
                state.observe_stopped(&again, NOW + 11).unwrap(),
                Admission::Duplicate
            );
        }
        assert!(!claim(&state, &due, &armed, NOW + 11));
        assert_eq!(only(&state), row);
        let (records, spent): (i64, i64) = state
            .read(|db| {
                Ok(db.unwrap().query_row(
                    "SELECT (SELECT count(*) FROM records WHERE state='finished' AND claims=1),
                            (SELECT count(*) FROM spend)",
                    [],
                    |row| row.try_into(),
                )?)
            })
            .unwrap();
        assert_eq!((records, spent), (1, 1));
    }
}

#[test]
fn another_closed_time_is_another_permission_but_not_for_the_same_activity() {
    let home = Home::new("twice");
    let (state, history) = ready(&home);
    let first = stopped(&history, CLOSED + 5);
    let id = stopped_id(&first);
    state.observe_stopped(&first, NOW).unwrap();
    assert!(state.cancel_cloud(&id, NOW).unwrap());
    // The readings were lost and the closed time is named by a later one.
    let mut lost = History::default();
    for (usage, at) in [(Usage::Closed, CLOSED + 5), (Usage::Open, OPENED)] {
        let owner = owner(&scope());
        lost.read(Reading { owner, usage, at });
    }
    let renamed = stopped(&lost, CLOSED + 5);
    assert_ne!(stopped_id(&renamed), id);
    assert_eq!(
        state.observe_stopped(&renamed, NOW).unwrap(),
        Admission::Duplicate
    );
    assert_eq!(state.cloud_rows(&scope()).unwrap().len(), 1);
    // Usage was used up again, and the conversation with it.
    let mut again = history.clone();
    let owner = owner(&scope());
    let late = LAST + car_adv_policy::cloud_time::BLINK + 1;
    again.read(Reading {
        owner: owner.clone(),
        usage: Usage::Closed,
        at: late,
    });
    let mut look = looks(&owner, late)[1].clone();
    (look.at, look.updated.age) = (late, None);
    let next = RULE.stopped(&again, &look).unwrap();
    assert_eq!(
        state.observe_stopped(&next, late).unwrap(),
        Admission::Added(stopped_id(&next))
    );
}

#[test]
fn nothing_from_before_the_switch_or_after_its_end_is_kept() {
    let home = Home::new("switch");
    let state = home.offered();
    let owner = owner(&scope());
    let reading = |at| Reading {
        owner: owner.clone(),
        usage: Usage::Closed,
        at,
    };
    assert_eq!(
        state.note_cloud_usage(reading(AT), 0).unwrap(),
        History::default()
    );
    assert_eq!(state.cloud_armed().unwrap(), None);
    assert!(!state.exists());
    arm(&state);
    // `arm` is a minute before AT.
    assert_eq!(
        state.note_cloud_usage(reading(AT - 61), 0).unwrap(),
        History::default()
    );
    let history = note(&state, Usage::Closed, CLOSED, LAST);
    assert_eq!(state.cloud_usage().unwrap(), history);
    let mut early = History::default();
    early.read(reading(AT - 90));
    early.read(reading(AT));
    for (updated, answer) in [
        (AT - 61, Admission::Invalid),
        (
            AT - 60,
            Admission::Added(stopped_id(&stopped(&early, AT - 60))),
        ),
    ] {
        assert_eq!(
            state
                .observe_stopped(&stopped(&early, updated), NOW)
                .unwrap(),
            answer
        );
    }
    let old = stopped(&history, CLOSED);
    assert_eq!(
        state.observe_stopped(&old, CLOSED - 1).unwrap(),
        Admission::Invalid
    );
    let late = CLOSED + car_adv_policy::cloud_time::HORIZON;
    assert_eq!(
        state.observe_stopped(&old, late + 1).unwrap(),
        Admission::Invalid
    );
    // The product as it ships does not hold the capability, so nothing here can be reached.
    let product = home.open();
    assert_eq!(
        product.observe_stopped(&old, NOW).unwrap(),
        Admission::Invalid
    );
    assert_eq!(
        product.note_cloud_usage(reading(NOW), 0).unwrap(),
        History::default()
    );
    assert_eq!(state.cloud_usage().unwrap(), history);
    state
        .move_capability(
            &Value::lit(ID),
            &Value::lit("off"),
            &Move {
                actor: Value::lit("dashboard"),
                at: NOW.into(),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(state.cloud_usage().unwrap(), History::default());
    assert_eq!(only(&state).state, Stage::Cancelled);
}

#[test]
fn a_damaged_usage_table_is_not_read_as_an_empty_one() {
    for damage in [
        "DROP TABLE sqliteCloud_usage; CREATE TABLE sqliteCloud_usage(place)",
        "UPDATE sqliteCloud_usage SET until=1",
        "UPDATE sqliteCloud_usage SET home='x'",
    ] {
        let home = Home::new("damaged");
        let (state, _) = ready(&home);
        state
            .writing(|db| {
                db.execute_batch(damage)?;
                Ok(())
            })
            .unwrap();
        assert!(state.cloud_usage().is_err());
        let owner = owner(&scope());
        let reading = Reading {
            owner,
            usage: Usage::Open,
            at: NOW + 60,
        };
        assert!(state.note_cloud_usage(reading, 0).is_err());
    }
}

#[test]
fn rows_that_wait_for_nothing_any_more_make_room() {
    let home = Home::new("room");
    let (state, history) = ready(&home);
    let owner = owner(&scope());
    let threads: Vec<_> = (0..257)
        .map(|n| format!("11111111-1111-4111-8111-{n:012x}"))
        .collect();
    let observe = |history: &History, thread: &str, updated, at| {
        let mut look = looks(&owner, updated)[1].clone();
        (look.thread, look.at) = (thread, at);
        look.updated.age = None;
        let stopped = RULE.stopped(history, &look).unwrap();
        state.observe_stopped(&stopped, at).unwrap()
    };
    for thread in &threads[..256] {
        let added = observe(&history, thread, CLOSED + 5, NOW);
        assert!(matches!(added, Admission::Added(_)));
    }
    let more = observe(&history, &threads[256], CLOSED + 5, NOW);
    assert_eq!(more, Admission::CoverageLimited);
    let waiting = || {
        let rows = state.cloud_rows(&scope()).unwrap();
        rows.iter().filter(|row| row.ended_at.is_none()).count()
    };
    let day = OPENED + 86400;
    note(&state, Usage::Open, day, day);
    assert_eq!(waiting(), 256);
    note(&state, Usage::Closed, day + 60, day + 60);
    assert_eq!(waiting(), 0);
    let history = note(&state, Usage::Closed, day + 120, day + 120);
    let added = observe(&history, &threads[256], day + 90, day + 120);
    assert!(matches!(added, Admission::Added(_)));
    // Readings that were lost hold nothing.
    note(&state, Usage::Open, day - 600, day - 600);
    assert_eq!(waiting(), 1);
    note(&state, Usage::Open, day + 180, day + 180);
    assert_eq!(waiting(), 0);
}

#[test]
fn a_row_goes_back_to_waiting_for_an_opening_that_was_a_short_one() {
    let home = Home::new("blink");
    let (state, history) = ready(&home);
    let observe = |history: &History| {
        let stopped = stopped(history, CLOSED + 5);
        state.observe_stopped(&stopped, NOW).unwrap();
        (only(&state).state, only(&state).reset_at)
    };
    assert_eq!(observe(&history), (Stage::ResetKnown, Some(OPENED)));
    let closed = note(&state, Usage::Closed, NOW, NOW);
    assert_eq!(observe(&closed), (Stage::LimitSeen, None));
    let mut opened = closed;
    let owner = owner(&scope());
    opened.read(Reading {
        owner,
        usage: Usage::Open,
        at: NOW + 60,
    });
    let stopped = stopped(&opened, CLOSED + 5);
    state.observe_stopped(&stopped, NOW + 60).unwrap();
    assert_eq!(only(&state).reset_at, Some(NOW + 60));
}

#[test]
fn what_our_own_message_left_behind_earns_no_other_one() {
    let home = Home::new("own");
    let (state, history) = ready(&home);
    let due = due(&history, CLOSED + 5);
    state.observe_stopped(due.stopped(), NOW).unwrap();
    let armed = state.cloud_armed().unwrap().unwrap();
    assert!(claim(&state, &due, &armed, NOW));
    // The closing was read late, so it has a name of its own.
    let closed = NOW + 700;
    let owner = owner(&scope());
    for (updated, answer) in [(NOW + 180, false), (NOW + 181, true)] {
        let mut again = History::default();
        for at in [updated, closed] {
            let owner = owner.clone();
            let usage = Usage::Closed;
            again.read(Reading { owner, usage, at });
        }
        let mut look = looks(&owner, updated)[1].clone();
        (look.at, look.updated.age) = (closed, None);
        let stopped = RULE.stopped(&again, &look).unwrap();
        let added = state.observe_stopped(&stopped, closed).unwrap();
        assert_eq!(matches!(added, Admission::Added(_)), answer);
    }
}
