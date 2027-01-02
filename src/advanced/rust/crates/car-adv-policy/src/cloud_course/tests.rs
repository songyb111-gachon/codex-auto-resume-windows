use super::*;
use crate::cloud::Scope;
use crate::cloud_time::{AFTER_OPENING, CLOSING, Reading, WATCHED};

const T: i64 = 1_800_000_000;
const ID: &str = "row";
const THREAD: &str = "11111111-2222-8333-a444-555555555555";

fn owner() -> Owner {
    Owner::new(&Scope::new("viewer", "workspace").unwrap(), "home").unwrap()
}
fn history(readings: &[(Usage, i64)]) -> History {
    let mut history = History::default();
    for (usage, at) in readings {
        history.read(Reading {
            owner: owner(),
            usage: *usage,
            at: T + at,
        });
    }
    history
}
fn closed() -> History {
    history(&[(Usage::Open, 0), (Usage::Closed, 60), (Usage::Closed, 340)])
}
fn opened() -> History {
    let mut opened = closed();
    opened.read(Reading {
        owner: owner(),
        usage: Usage::Open,
        at: T + 600,
    });
    opened
}
fn look(owner: &Owner, updated: i64, at: i64) -> Look<'_> {
    let updated = Shown {
        printed: Some(T + updated),
        age: Some(((at - updated) / 60 * 60, (at - updated) / 60 * 60 + 60)),
    };
    Look {
        owner,
        thread: THREAD,
        updated,
        witness: None,
        running: None,
        at: T + at,
    }
}
fn row(place: Place, claimed_at: Option<i64>) -> Row<'static> {
    Row {
        id: ID,
        thread: THREAD,
        updated_at: T + 100,
        closed_at: T + 60,
        claimed_at: claimed_at.map(|at| T + at),
        place,
    }
}
fn world<'a>(owner: &'a Owner, history: &'a History, rows: &'a [Row<'a>], now: i64) -> World<'a> {
    World {
        armed: true,
        owner: Some(owner),
        history,
        rows,
        now: T + now,
    }
}
fn read(at: i64, percent: f64) -> Course {
    let mut course = Course::default();
    course.read(T + at, true, Some(percent));
    course
}

#[test]
fn usage_is_read_each_minute_near_the_limit_and_never_seldomer_than_ten() {
    let owner = &owner();
    let open = history(&[(Usage::Open, 0)]);
    let due =
        |percent: f64, history: &History| read(0, percent).reading_due(Some(owner), history) - T;
    assert_eq!(due(94.9, &open), READ_OPEN);
    assert_eq!(due(95.0, &open), READ_NEAR);
    assert_eq!(due(100.0, &closed()), READ_CLOSED);
    assert_eq!(due(99.0, &history(&[(Usage::Paid, 0)])), READ_NEAR);
    // An opening may be a short one, and only readings close together show it.
    for (at, wait) in [
        (600, READ_NEAR),
        (599 + BLINK, READ_NEAR),
        (600 + BLINK, READ_OPEN),
    ] {
        let due = read(at, 1.0).reading_due(Some(owner), &opened());
        assert_eq!(due - T - at, wait);
    }
    assert_eq!(Course::default().reading_due(Some(owner), &open), 0);
    let mut failed = Course::default();
    failed.read(T, false, None);
    assert_eq!(failed.reading_due(None, &closed()) - T, READ_FAILED);
    // With the time a reading takes they still belong together, and the closing is caught between two of them.
    const { assert!(READ_OPEN < WATCHED && READ_CLOSED * 2 < WATCHED && READ_NEAR * 2 < CLOSING) };
}

#[test]
fn nothing_is_read_or_looked_at_while_the_switch_is_off_or_waits() {
    let owner = &owner();
    for place in [Place::Waiting, Place::Claimed, Place::Following] {
        let (history, rows) = (opened(), [row(place, None)]);
        let mut world = world(owner, &history, &rows, 700);
        world.armed = false;
        assert_eq!(Course::default().next(&world), Next::Nothing);
    }
}

#[test]
fn before_the_sign_in_is_known_only_usage_is_read() {
    let (history, owner) = (opened(), owner());
    let rows = [row(Place::Waiting, None)];
    let mut world = world(&owner, &history, &rows, 700);
    world.owner = None;
    assert_eq!(Course::default().next(&world), Next::Read);
    let until = T + 700 + READ_OPEN;
    let wait = Next::Wait { until };
    assert_eq!(read(700, 1.0).next(&world), wait);
}

#[test]
fn the_list_is_looked_at_after_the_closing_seldom_while_closed_and_after_the_opening() {
    let owner = &owner();
    let list = |listed: Option<(i64, bool)>, history: &History, now: i64| {
        let course = Course {
            listed: listed.map(|(at, whole)| (T + at, whole)),
            ..Course::default()
        };
        let due = course.list_due(owner, history, T + now)?;
        Some(due - T)
    };
    let (closed, opened) = (closed(), opened());
    assert_eq!(list(None, &history(&[(Usage::Open, 0)]), 0), None);
    assert_eq!(list(None, &closed, 60), Some(60 + LIST_AFTER));
    // One from before the closing shows nothing of it.
    assert_eq!(list(Some((59, true)), &closed, 60), Some(60 + LIST_AFTER));
    assert_eq!(
        list(Some((360, true)), &closed, 400),
        Some(360 + LIST_CLOSED)
    );
    assert_eq!(list(Some((599, true)), &opened, 600), Some(600));
    assert_eq!(list(Some((600, true)), &opened, 700), None);
    assert_eq!(
        list(Some((600, false)), &opened, 700),
        Some(600 + LIST_PARTIAL)
    );
    assert_eq!(list(Some((600 + LIST_CLOSED, false)), &opened, 9999), None);
    assert_eq!(list(None, &opened, 601 + AFTER_OPENING), None);
    let paid = history(&[(Usage::Closed, 0), (Usage::Paid, 60)]);
    assert_eq!(list(None, &paid, 60), None);
}

#[test]
fn a_row_in_flight_that_this_process_did_not_claim_is_settled_before_anything_else() {
    let (owner, history) = (&owner(), opened());
    for place in [Place::Claimed, Place::Following] {
        let rows = [
            row(Place::Waiting, None),
            Row {
                id: "dead",
                ..row(place, Some(690))
            },
        ];
        let world = world(owner, &history, &rows, 700);
        assert_eq!(Course::default().next(&world), Next::Recover);
        let mut other = read(700, 1.0);
        other.claimed(ID, THREAD, true);
        assert_eq!(other.next(&world), Next::Recover);
    }
}

#[test]
fn a_claimed_row_goes_to_the_sender_once_and_in_time() {
    let (owner, history) = (&owner(), opened());
    let rows = [row(Place::Claimed, Some(700))];
    let id = ID.to_owned();
    let mut course = read(700, 1.0);
    course.claimed(ID, THREAD, true);
    let next = |course: &Course, now| course.next(&world(owner, &history, &rows, now));
    assert_eq!(next(&course, 760), Next::Send { id: id.clone() });
    assert_eq!(next(&course, 760).word(), Some("launching"));
    for late in [699, 761] {
        assert_eq!(next(&course, late), Next::Settle { id: id.clone() });
    }
    course.handed(ID);
    // Only usage is read while it is on its way.
    let until = T + 700 + READ_NEAR;
    assert_eq!(next(&course, 754), Next::Wait { until });
    assert_eq!(next(&course, 755), Next::Read);
}

#[test]
fn from_the_opening_to_the_claim_each_step_has_its_time() {
    let (owner, mut history) = (&owner(), opened());
    let rows = [row(Place::Waiting, None)];
    let mut course = read(600, 1.0);
    let id = ID.to_owned();
    assert_eq!(course.next(&world(owner, &history, &rows, 601)), Next::List);
    let first = look(owner, 100, 601);
    let found = course.listed(
        &world(owner, &history, &rows, 610),
        T + 601,
        true,
        &[(THREAD, Some(first))],
    );
    assert!(matches!(&found[..], [Found::Keep(stopped)] if stopped.opened_at() == Some(T + 600)));
    course.read(T + 610, true, Some(1.0));
    let until = T + 661;
    assert_eq!(
        course.next(&world(owner, &history, &rows, 610)),
        Next::Wait { until }
    );
    let next = course.next(&world(owner, &history, &rows, 661));
    let search = Next::Look {
        id: id.clone(),
        thread: THREAD.into(),
    };
    assert_eq!((next.word(), &next), (Some("checking"), &search));
    let second = look(owner, 100, 661);
    course.looked(&world(owner, &history, &rows, 671), THREAD, Some(&second));
    // The reading of the opening is too old by now.
    assert_eq!(course.next(&world(owner, &history, &rows, 671)), Next::Read);
    let mut failed = course.clone();
    failed.read(T + 675, false, None);
    let until = T + 685;
    assert_eq!(
        failed.next(&world(owner, &history, &rows, 675)),
        Next::Wait { until }
    );
    history.read(Reading {
        owner: owner.clone(),
        usage: Usage::Open,
        at: T + 672,
    });
    course.read(T + 673, true, Some(1.0));
    let world = |now| world(owner, &history, &rows, now);
    assert!(matches!(course.next(&world(673)), Next::Claim { id: own, .. } if own == id));
    // The store said no, by a ceiling for instance: not again with the same look, and later each time.
    course.claimed(ID, THREAD, false);
    for (tries, wait) in [(1, 300), (2, 600), (3, 1200), (12, 19200)] {
        course.known.get_mut(THREAD).unwrap().tries = tries;
        course.read(T + 661 + wait, true, None);
        let (next, until) = (course.next(&world(661 + wait)), T + 671 + wait);
        assert_eq!(next, Next::Wait { until }, "{tries}");
    }
}

#[test]
fn two_claims_keep_their_distance_and_a_row_does_not_wait_for_ever() {
    let (owner, history) = (&owner(), opened());
    let ended = Row {
        id: "other",
        thread: "other",
        ..row(Place::Ended, Some(690))
    };
    let rows = [row(Place::Waiting, None), ended];
    let mut course = read(700, 1.0);
    course.listed = Some((T + 600, true));
    course.read(T + 800, true, None);
    let next = |now| course.next(&world(owner, &history, &rows, now));
    let until = T + 690 + BETWEEN;
    assert_eq!(next(800), Next::Wait { until });
    assert!(matches!(next(690 + BETWEEN), Next::Look { .. }));
    let over = |history: &History, row: &Row<'_>, now| over(history, owner, row, T + now);
    assert!(!over(&history, &rows[0], 600 + AFTER_OPENING));
    assert!(over(&history, &rows[0], 601 + AFTER_OPENING));
    // What was held back meanwhile has its day from the end of the hold.
    let held = history.clone().held_until(T + 4000);
    assert!(!over(&held, &rows[0], 4000 + AFTER_OPENING));
    assert!(over(&held, &rows[0], 4001 + AFTER_OPENING));
    assert!(over(&History::default(), &rows[0], 700));
    let other = Row {
        closed_at: T + 61,
        ..rows[0].clone()
    };
    assert!(over(&history, &other, 700));
}

#[test]
fn a_look_keeps_cancels_or_says_nothing() {
    let (owner, history) = (&owner(), opened());
    let rows = [row(Place::Waiting, None)];
    let world = world(owner, &history, &rows, 700);
    let cancel = |why| vec![Found::Cancel { id: ID.into(), why }];
    let mut course = Course::default();
    // The person answered after the opening, and the archived one is not listed.
    let moved = look(owner, 650, 700);
    assert_eq!(
        course.looked(&world, THREAD, Some(&moved)),
        cancel(Why::Hold(Hold::Outside))
    );
    assert_eq!(course.listed(&world, T + 700, true, &[]), cancel(Why::Gone));
    // A partial list, a row without a time and a search without an answer say nothing.
    assert_eq!(course.listed(&world, T + 700, false, &[]), []);
    assert_eq!(course.listed(&world, T + 700, true, &[(THREAD, None)]), []);
    assert_eq!(course.looked(&world, THREAD, None), []);
    let rounded = Look {
        updated: Shown::default(),
        ..look(owner, 100, 700)
    };
    assert_eq!(course.looked(&world, THREAD, Some(&rounded)), []);
    // Another activity in the same closed time begins anew.
    for updated in [100, 200] {
        let look = look(owner, updated, 700);
        let found = course.looked(&world, THREAD, Some(&look));
        assert!(matches!(&found[..], [Found::Keep(_)]));
        let known = &course.known[THREAD];
        assert!(known.second.is_none() && known.tries == 0);
        assert_eq!(
            known.first.as_ref().unwrap().updated.printed,
            Some(T + updated)
        );
    }
}
