//! Every way a conversation can carry a time inside the closed time, by name, and what is not known.
use super::*;

/// A minute with an open reading. The next minute reads closed.
const A: i64 = 1_800_000_000;
const B: i64 = A + 60;
const C: i64 = B + 7200;
const D: i64 = C + 60;
const NOW: i64 = D + 300;
const THREAD: &str = "11111111-1111-4111-8111-111111111111";
/// The rule once a running turn is known to be cut at the limit.
const CUT: Rule = Rule {
    cut: Some(Verdict::Pass),
};

fn owner(account: &str, home: &str) -> Owner {
    Owner::new(&Scope::new(account, "workspace").unwrap(), home).unwrap()
}
fn me() -> Owner {
    owner("me", "home")
}
fn read(history: &mut History, usage: Usage, from: i64, until: i64) {
    for at in (from..=until).step_by(60) {
        let owner = me();
        history.read(Reading { owner, usage, at });
    }
}
/// Open until A, closed from B to C, open from D to now.
fn usual() -> History {
    let mut history = History::default();
    read(&mut history, Usage::Open, A - 600, A);
    read(&mut history, Usage::Closed, B, C);
    read(&mut history, Usage::Open, D, NOW);
    history
}
fn shown(printed: i64, at: i64) -> Shown {
    let minutes = (at - printed).div_euclid(60) * 60;
    Shown {
        printed: Some(printed),
        age: Some((minutes, minutes + 60)),
    }
}
fn look(owner: &Owner, updated: i64, at: i64) -> Look<'_> {
    Look {
        owner,
        thread: THREAD,
        updated: shown(updated, at),
        witness: None,
        running: None,
        at,
    }
}
/// Two looks that agree, five minutes apart.
fn ask(rule: &Rule, history: &History, updated: i64) -> Result<Due, Hold> {
    let me = me();
    let first = look(&me, updated, (NOW - 300).max(updated));
    rule.due(history, &first, &look(&me, updated, NOW), NOW)
}
fn answer(updated: i64) -> Result<(), Hold> {
    ask(&RULE, &usual(), updated).map(|_| ())
}

#[test]
fn a_message_refused_in_the_closed_time_is_continued_and_named_by_time() {
    for updated in [B, B + 3, B + 3600, C] {
        let due = ask(&RULE, &usual(), updated).unwrap();
        let stopped = due.stopped();
        assert_eq!(stopped.decision(), Decision::LimitByTime);
        assert_eq!(stopped.decision().as_str(), "limit_by_time");
        assert_eq!(stopped.scope(), me().scope());
        assert_eq!(
            (stopped.thread(), stopped.updated_at(), stopped.closed_at()),
            (THREAD, updated, B)
        );
        assert_eq!((stopped.opened_at(), due.opened_at()), (Some(D), D));
    }
}

#[test]
fn the_minutes_around_the_closing_count_only_once_a_running_turn_is_known_to_be_cut() {
    assert_eq!(RULE.cut, None);
    for cut in [None, Some(Verdict::Fail), Some(Verdict::Blocked)] {
        let rule = Rule { cut };
        assert_eq!(ask(&rule, &usual(), B - 1), Err(Hold::Outside));
        assert!(ask(&rule, &usual(), B).is_ok());
    }
    for (updated, counts) in [(A, false), (A + 1, true), (B - 1, true), (B, true)] {
        assert_eq!(ask(&CUT, &usual(), updated).is_ok(), counts);
    }
    // At most two minutes from the last open reading to the first closed one.
    for (gap, counts) in [(CLOSING, true), (CLOSING + 1, false)] {
        let mut history = History::default();
        read(&mut history, Usage::Open, B - gap, B - gap);
        read(&mut history, Usage::Closed, B, C);
        read(&mut history, Usage::Open, D, NOW);
        assert_eq!(ask(&CUT, &history, B - 1).is_ok(), counts);
        assert!(ask(&CUT, &history, B).is_ok());
    }
    // No open reading before it, or one of another account.
    let mut alone = History::default();
    read(&mut alone, Usage::Closed, B, C);
    read(&mut alone, Usage::Open, D, NOW);
    let mut other = usual();
    other.spans[0].owner = owner("other", "home");
    for history in [alone, other] {
        assert_eq!(ask(&CUT, &history, B - 1), Err(Hold::Outside));
        assert!(ask(&CUT, &history, B).is_ok());
    }
}

// The ways the paper names, in its order. The first group cannot be told apart: only the message helps there.

#[test]
fn way_01_ran_on_over_the_limit_and_finished_looks_like_a_stop() {
    assert_eq!(answer(B + 40), Ok(()));
}
#[test]
fn way_02_finished_just_before_the_limit_is_left_alone_until_the_measurement() {
    assert_eq!(answer(B - 20), Err(Hold::Outside));
    assert!(ask(&CUT, &usual(), B - 20).is_ok());
}
#[test]
fn way_03_stopped_by_the_person_after_the_closing_looks_like_a_stop() {
    assert_eq!(answer(B + 90), Ok(()));
}
#[test]
fn way_04_stopped_by_the_person_before_the_closing_is_outside() {
    for updated in [A - 300, A] {
        assert_eq!(answer(updated), Err(Hold::Outside));
        assert_eq!(ask(&CUT, &usual(), updated), Err(Hold::Outside));
    }
}
#[test]
fn way_05_renamed_or_moved_counts_only_inside_the_closed_time() {
    assert_eq!(answer(B + 1800), Ok(()));
    assert_eq!(answer(D + 30), Err(Hold::Outside));
}
#[test]
fn way_06_archived_between_the_looks_leaves_another_conversation_or_none() {
    let me = me();
    let first = look(&me, B + 5, NOW - 300);
    let mut second = look(&me, B + 5, NOW);
    second.thread = "22222222-1111-4111-8111-111111111111";
    assert_eq!(RULE.due(&usual(), &first, &second, NOW), Err(Hold::Moved));
}
#[test]
fn way_07_answered_by_the_person_while_closed_goes_on_from_the_newest_message() {
    let history = usual();
    let stopped = |updated| {
        let me = me();
        RULE.stopped(&history, &look(&me, updated, NOW)).unwrap()
    };
    let (cut, newer) = (stopped(B + 5), stopped(B + 1800));
    assert_eq!(cut.closed_at(), newer.closed_at());
    assert!(newer.updated_at() > cut.updated_at());
}
#[test]
fn way_08_answered_by_the_person_after_the_opening_is_dropped_at_the_second_look() {
    let me = me();
    let first = look(&me, B + 5, NOW - 300);
    for (updated, hold) in [(D + 20, Hold::Outside), (B + 6, Hold::Moved)] {
        let second = look(&me, updated, NOW);
        assert_eq!(RULE.due(&usual(), &first, &second, NOW), Err(hold));
    }
    // Between the last closed reading and the first open one it may be the first message after the opening.
    assert_eq!(answer(C + 30), Err(Hold::Outside));
}
#[test]
fn way_09_touched_from_another_device_while_closed_is_the_same_account_and_limit() {
    assert_eq!(answer(B + 2400), Ok(()));
}
#[test]
fn way_10_continued_by_another_pc_first_is_dropped_once_that_turn_began() {
    let me = me();
    let first = look(&me, B + 5, NOW - 60);
    let mut second = look(&me, D + 100, NOW);
    assert_eq!(RULE.due(&usual(), &first, &second, NOW), Err(Hold::Outside));
    second.updated = first.updated;
    second.updated.age = shown(B + 5, NOW).age;
    second.running = Some(true);
    assert_eq!(RULE.due(&usual(), &first, &second, NOW), Err(Hold::Running));
}
#[test]
fn way_11_a_rounded_time_is_no_time() {
    let me = me();
    let age = Some((3600, 7200));
    // "yesterday" has no age in seconds either.
    for age in [age, None] {
        let mut second = look(&me, B + 5, NOW);
        second.updated = Shown { printed: None, age };
        assert_eq!(RULE.stopped(&usual(), &second), Err(Hold::Rounded));
    }
}
#[test]
fn way_12_a_wrong_zone_or_a_slow_clock_is_seen_by_the_age_beside_the_time() {
    let me = me();
    let due = |shift: i64, edit: &dyn Fn(&mut Look<'_>)| {
        let [mut first, mut second] = [NOW - 300, NOW].map(|at| {
            let mut look = look(&me, B + 5, at);
            look.updated.printed = Some(B + 5 + shift);
            look
        });
        edit(&mut first);
        edit(&mut second);
        RULE.due(&usual(), &first, &second, NOW).map(|_| ())
    };
    assert_eq!(due(0, &|_| ()), Ok(()));
    for shift in [3600, -3600, 1800, 9 * 3600] {
        assert_eq!(due(shift, &|_| ()), Err(Hold::Clock));
    }
    let hours = |look: &mut Look<'_>| look.updated.age = Some((7200, 10800));
    assert_eq!(due(0, &hours), Ok(()));
    // An hour's age can be off by an hour at its edge. It contradicts nothing there, and proves nothing.
    assert_eq!(due(3600, &hours), Err(Hold::Clock));
    // An age in days, or none, shows no zone. Another row of the same list can.
    let days = |look: &mut Look<'_>| look.updated.age = Some((0, 86400));
    let none = |look: &mut Look<'_>| look.updated.age = None;
    for coarse in [&days as &dyn Fn(&mut Look<'_>), &none] {
        assert_eq!(due(0, coarse), Err(Hold::Clock));
        let seen = |look: &mut Look<'_>| {
            coarse(look);
            look.witness = Some(shown(look.at - 500, look.at));
        };
        assert_eq!(due(0, &seen), Ok(()));
        let against = |look: &mut Look<'_>| {
            coarse(look);
            look.witness = Some(Shown {
                printed: Some(look.at - 500),
                age: Some((4000, 4060)),
            });
        };
        assert_eq!(due(0, &against), Err(Hold::Clock));
    }
    // A slow clock: the update is still to come.
    let early = look(&me, B + 5, B + 4);
    assert_eq!(RULE.stopped(&usual(), &early), Err(Hold::Clock));
}
#[test]
fn way_13_a_late_reading_narrows_the_closed_time_and_a_gap_inside_it_is_not_closed() {
    // Asleep across the closing: nothing before the first closed reading counts.
    let mut late = History::default();
    read(&mut late, Usage::Open, A, A);
    read(&mut late, Usage::Closed, B + 3600, C);
    read(&mut late, Usage::Open, D, NOW);
    for rule in [RULE, CUT] {
        assert_eq!(ask(&rule, &late, B + 3599), Err(Hold::Outside));
        assert!(ask(&rule, &late, B + 3600).is_ok());
    }
    // Asleep within it: it may have opened and closed again.
    let gap = |seconds: i64| {
        let mut history = History::default();
        read(&mut history, Usage::Closed, B, B + 600);
        read(&mut history, Usage::Closed, B + 600 + seconds, C);
        read(&mut history, Usage::Open, D, NOW);
        history
    };
    assert!(ask(&RULE, &gap(WATCHED), B + 610).is_ok());
    let broken = gap(WATCHED + 1);
    assert_eq!(ask(&RULE, &broken, B + 610), Err(Hold::Outside));
    for updated in [B + 600, B + 1201] {
        let due = ask(&RULE, &broken, updated).unwrap();
        // No opening was seen between them: it stays one closed time.
        assert_eq!(due.stopped().closed_at(), B);
    }
}
#[test]
fn way_14_closed_and_opened_while_nobody_read_leaves_nothing() {
    let mut history = History::default();
    read(&mut history, Usage::Open, A, A);
    read(&mut history, Usage::Open, D, NOW);
    for rule in [RULE, CUT] {
        assert_eq!(ask(&rule, &history, B + 5), Err(Hold::NeverClosed));
        assert_eq!(
            ask(&rule, &History::default(), B + 5),
            Err(Hold::NeverClosed)
        );
    }
}
#[test]
fn way_15_credits_after_the_closing_end_it() {
    for place in 1..4 {
        let mut history = usual();
        match place {
            1 => history.spans[2].usage = Usage::Paid,
            2 => {
                history.spans[2].until = NOW - 60;
                read(&mut history, Usage::Paid, NOW - 30, NOW - 30);
                read(&mut history, Usage::Open, NOW, NOW);
            }
            _ => {
                history.spans[1].until = C - 600;
                let paid = Span {
                    usage: Usage::Paid,
                    from: C - 540,
                    until: C,
                    ..history.spans[1].clone()
                };
                history.spans.insert(2, paid);
            }
        }
        assert_eq!(ask(&RULE, &history, B + 5), Err(Hold::Credits), "{place}");
    }
    // Credits that were read as gone by the closing are over, with an open reading in between or without.
    let mut history = usual();
    history.spans[0].usage = Usage::Paid;
    assert!(ask(&RULE, &history, B + 5).is_ok());
    let mut history = usual();
    let paid = Span {
        usage: Usage::Paid,
        from: A - 900,
        until: A - 700,
        ..history.spans[0].clone()
    };
    history.spans.insert(0, paid);
    assert!(ask(&RULE, &history, B + 5).is_ok());
}
#[test]
fn way_16_only_the_ordinary_allowance_closes() {
    let of = |percent, allowed, credits| Usage::of(percent, allowed, credits, false);
    let none = Some(false);
    // 100 % closes although Codex still says yes. Its word alone closes too.
    assert_eq!(of(Some(100.0), Some(true), none), Some(Usage::Closed));
    assert_eq!(of(Some(40.0), Some(false), none), Some(Usage::Closed));
    assert_eq!(of(None, Some(false), none), Some(Usage::Closed));
    assert_eq!(of(Some(99.0), Some(true), none), Some(Usage::Open));
    assert_eq!(of(Some(100.0), Some(false), Some(true)), Some(Usage::Paid));
    for (percent, credits) in [(Some(100.0), none), (Some(1.0), none), (None, None)] {
        let limited = Usage::of(percent, Some(false), credits, true);
        assert_eq!(limited, Some(Usage::Paid));
    }
    // Another bucket at its end has no place to be said here, and what is missing says nothing.
    for (percent, allowed, credits) in [
        (None, Some(true), none),
        (Some(40.0), None, none),
        (Some(f64::NAN), Some(true), none),
        (Some(-1.0), Some(true), none),
        (Some(100.0), Some(false), None),
    ] {
        assert_eq!(of(percent, allowed, credits), None);
    }
    // That a conversation used another allowance is not told by anything: it looks like a stop.
    assert_eq!(answer(B + 700), Ok(()));
}
#[test]
fn way_17_another_account_or_home_in_between_ends_it() {
    let me = me();
    for other in [owner("other", "home"), owner("me", "another")] {
        // Read under it after the closing, even if this one is back since.
        let mut history = usual();
        history.spans[2].until = NOW - 120;
        history.read(Reading {
            owner: other.clone(),
            usage: Usage::Open,
            at: NOW - 60,
        });
        read(&mut history, Usage::Open, NOW, NOW);
        assert_eq!(ask(&RULE, &history, B + 5), Err(Hold::OtherAccount));
        // Another one's closed time is none of ours.
        let mut history = usual();
        history.spans[1].owner = other.clone();
        assert_eq!(ask(&CUT, &history, B + 5), Err(Hold::NeverClosed));
        // Looked at under it.
        let (mine, theirs) = (look(&me, B + 5, NOW - 300), look(&other, B + 5, NOW));
        assert_eq!(
            RULE.due(&usual(), &mine, &theirs, NOW),
            Err(Hold::NeverClosed)
        );
        let (theirs, mine) = (look(&other, B + 5, NOW - 300), look(&me, B + 5, NOW));
        assert_eq!(
            RULE.due(&usual(), &theirs, &mine, NOW),
            Err(Hold::OtherAccount)
        );
    }
}
#[test]
fn way_18_failed_for_another_reason_while_closed_looks_like_a_stop() {
    assert_eq!(answer(B + 4000), Ok(()));
}
#[test]
fn way_19_still_running_is_never_continued() {
    let me = me();
    for running in [[None, Some(true)], [Some(true), None]] {
        let [first, second] = [(running[0], NOW - 300), (running[1], NOW)].map(|(running, at)| {
            let look = look(&me, B + 5, at);
            Look { running, ..look }
        });
        let hold = RULE.due(&usual(), &first, &second, NOW).unwrap_err();
        assert_eq!((hold, hold.decision()), (Hold::Running, Decision::Active));
    }
    assert_eq!(Hold::Outside.decision(), Decision::InsufficientEvidence);
}

// What is not known.

#[test]
fn a_clock_that_went_back_forgets_what_was_read() {
    let mut history = usual();
    // Two readings in the other order are no such clock, and the older one says nothing new.
    read(&mut history, Usage::Closed, NOW - LATE, NOW - LATE);
    assert_eq!(history, usual());
    read(&mut history, Usage::Open, NOW - LATE - 1, NOW - LATE - 1);
    assert_eq!(history.spans().len(), 1);
    assert_eq!(ask(&RULE, &history, B + 5), Err(Hold::NeverClosed));
    history.read(Reading {
        owner: me(),
        usage: Usage::Closed,
        at: 0,
    });
    assert_eq!(history.spans().len(), 1);
}

#[test]
fn an_allowance_that_closed_twice_counts_each_time_for_itself() {
    let mut history = History::default();
    read(&mut history, Usage::Closed, B, B + 600);
    read(&mut history, Usage::Open, B + 660, B + 1200);
    read(&mut history, Usage::Closed, B + 1260, C);
    let me = me();
    let stopped = |history: &History, updated| {
        RULE.stopped(history, &look(&me, updated, NOW))
            .map(|s| (s.closed_at(), s.opened_at()))
    };
    assert_eq!(stopped(&history, B + 5), Ok((B, Some(B + 660))));
    assert_eq!(stopped(&history, B + 900), Err(Hold::Outside));
    assert_eq!(stopped(&history, B + 1300), Ok((B + 1260, None)));
    // Opened once, and closed now.
    for updated in [B + 5, B + 1300] {
        assert_eq!(ask(&RULE, &history, updated), Err(Hold::StillClosed));
    }
    read(&mut history, Usage::Open, D, NOW);
    for (updated, closed) in [(B + 5, B), (B + 1300, B + 1260)] {
        let due = ask(&RULE, &history, updated).unwrap();
        assert_eq!(due.stopped().closed_at(), closed);
    }
}

#[test]
fn a_short_opening_does_not_end_a_closed_time() {
    let me = me();
    let blinked = |gap: i64| {
        let mut history = History::default();
        read(&mut history, Usage::Open, A, A);
        read(&mut history, Usage::Closed, B, B + 600);
        read(&mut history, Usage::Open, B + 660, B + 660);
        read(&mut history, Usage::Closed, B + 600 + gap, C);
        history
    };
    let mut history = blinked(BLINK);
    assert_eq!(history.closing(&me), Some(B));
    // The first activity, and what our own message was answered with once the limit refused it: one name, one permission.
    for updated in [B + 5, B + 1300] {
        let stopped = RULE.stopped(&history, &look(&me, updated, NOW)).unwrap();
        assert_eq!((stopped.closed_at(), stopped.opened_at()), (B, None));
    }
    assert_eq!(ask(&RULE, &history, B + 700), Err(Hold::Outside));
    read(&mut history, Usage::Open, D, NOW);
    let due = ask(&RULE, &history, B + 5).unwrap();
    assert_eq!((due.stopped().closed_at(), due.opened_at()), (B, D));
    assert_eq!(blinked(BLINK + 1).closing(&me), Some(B + 601 + BLINK));
    // It leaves as a whole too.
    let mut history = blinked(BLINK);
    read(&mut history, Usage::Open, B + HORIZON, B + HORIZON);
    assert_eq!(history.spans().len(), 1);
}

#[test]
fn the_capability_is_offered_only_with_a_rule_that_finds_cut_turns() {
    use crate::{cloud, measured, registry};
    use car_adv_machine::vocabulary::Measurement;
    let mut passed = measured::table();
    passed.insert(Measurement::Mcloud, (Verdict::Pass, String::new()));
    for (rule, offered) in [(RULE, false), (CUT, true)] {
        let ids = |table| registry::passing(registry::product_waiting(), table, &rule);
        let has = |table| ids(table).iter().any(|def| def.id == cloud::ID);
        assert_eq!(has(&passed), offered);
        assert!(!has(&measured::table()));
    }
}

#[test]
fn the_reading_and_the_second_look_are_fresh_and_the_looks_stand_apart() {
    let (me, history) = (me(), usual());
    let due = |first: i64, second: i64, now: i64| {
        let looks = [first, second].map(|at| look(&me, B + 5, at));
        RULE.due(&history, &looks[0], &looks[1], now).map(|_| ())
    };
    assert_eq!(due(B + 60, NOW, NOW), Ok(()));
    assert_eq!(due(NOW - APART, NOW, NOW), Ok(()));
    assert_eq!(due(NOW - APART + 1, NOW, NOW), Err(Hold::Unsettled));
    assert_eq!(due(NOW, NOW - 300, NOW), Err(Hold::Unsettled));
    assert_eq!(due(B + 60, NOW - 30, NOW + 30), Ok(()));
    assert_eq!(due(B + 60, NOW - 31, NOW + 30), Err(Hold::Stale));
    assert_eq!(due(B + 60, NOW, NOW + 31), Err(Hold::Stale));
    assert_eq!(due(B + 60, NOW, NOW - 1), Err(Hold::Stale));
    // The second look has to see what came after the opening.
    let mut just = History::default();
    read(&mut just, Usage::Closed, B, C);
    read(&mut just, Usage::Open, D, D);
    let looks = [B + 60, D - 1, D].map(|at| look(&me, B + 5, at));
    assert_eq!(RULE.due(&just, &looks[0], &looks[1], D), Err(Hold::Stale));
    assert!(RULE.due(&just, &looks[0], &looks[2], D).is_ok());
    // A day after the opening it is over.
    let mut long = usual();
    let end = D + AFTER_OPENING;
    read(&mut long, Usage::Open, NOW + 60, end + 60);
    for (now, fine) in [(end, true), (end + 1, false)] {
        let looks = [NOW, now].map(|at| look(&me, B + 5, at));
        long.spans[2].until = now;
        assert_eq!(RULE.due(&long, &looks[0], &looks[1], now).is_ok(), fine);
    }
}

#[test]
fn a_closed_time_is_kept_or_forgotten_as_a_whole() {
    let mut history = History::default();
    read(&mut history, Usage::Paid, A, A);
    read(&mut history, Usage::Closed, B, B);
    for n in 1..SPANS as i64 {
        let at = B + n * (WATCHED + 60);
        read(&mut history, Usage::Closed, at, at);
    }
    // One closed time of more parts than are kept: its rest would be named otherwise.
    assert_eq!(history.spans(), []);

    let mut history = usual();
    let later = A + HORIZON + 1;
    read(&mut history, Usage::Open, later, later);
    assert_eq!(history.spans().len(), 2);
    assert!(history.spans().iter().all(|s| s.usage == Usage::Open));

    let kept = usual().spans().to_vec();
    assert_eq!(History::stored(kept.clone()), Some(usual()));
    let mut backward = kept.clone();
    backward.swap(0, 1);
    let mut empty = kept.clone();
    empty[0].until = empty[0].from - 1;
    for bad in [backward, empty, vec![kept[0].clone(); SPANS + 1]] {
        assert_eq!(History::stored(bad), None);
    }
}

#[test]
fn an_owner_needs_a_home_and_keeps_neither_name() {
    let scope = Scope::new("me", "workspace").unwrap();
    assert!(Owner::new(&scope, "").is_none());
    let owner = Owner::new(&scope, "C:/ExampleUser/.codex").unwrap();
    assert_eq!(
        Owner::stored(owner.scope(), owner.home()),
        Some(owner.clone())
    );
    assert!(!format!("{owner:?}").contains("ExampleUser"));
    assert!(Owner::stored(owner.scope(), "home").is_none());
}
