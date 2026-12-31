//! What a message waiting for a reset counts, over times nothing looked and a clock that was wrong.
use super::saved_home::{On, drive};
use super::*;
use car_adv_codex::codex::inuse;
use car_adv_store::ledger::Answer;

const SEEN: f64 = 1_800_000_000.0;
const HOUR: f64 = 3600.0;
const RESET: f64 = SEEN + 2.0 * HOUR;

/// A message for the `ordinal`th reset of the 5-hour window, which was read at SEEN and resets at RESET.
fn counting(runtime: &Runtime, ordinal: i64) -> Value {
    AT.set(Some(SEEN));
    drive(runtime, "First");
    let state = &runtime.state;
    let (none, no) = (Value::Null, Value::Bool(false));
    let rule = state
        .add_reset_rule(
            &text("reset_message"),
            &text("codex"),
            &300.into(),
            &ordinal.into(),
            &no,
            &no,
            &text(THREAD),
            &text("after the reset"),
            &text(&"a".repeat(64)),
            &none,
        )
        .unwrap()
        .into();
    let adopted = vec![
        ("base".to_owned(), 0.into()),
        ("adopted_at".to_owned(), SEEN.into()),
    ];
    assert!(state.change_rule(&rule, &none, &adopted).unwrap());
    let window = fields([
        ("bucket", text("codex")),
        ("minutes", 300.into()),
        ("open_reset_at", RESET.into()),
        ("open_full", no),
        ("last_closed_at", Value::Null),
        ("resets", 0.into()),
        ("hits", 0.into()),
        ("seen_at", SEEN.into()),
        ("misses", 0.into()),
    ]);
    state
        .save_windows(&Value::Array(vec![Value::Object(window)]))
        .unwrap();
    rule
}

fn rule(runtime: &Runtime, id: &Value) -> Map {
    runtime.state.reset_rule(id).unwrap().unwrap()
}

fn offered(runtime: &Runtime) -> usize {
    core_takes(runtime, &On).unwrap().len()
}

#[test]
fn a_reset_seen_in_time_sends_its_message() {
    scratch("counted-seen", &["reset_message"], |runtime| {
        counting(runtime, 1);
        AT.set(Some(RESET - 60.0));
        assert_eq!(offered(runtime), 0);
        AT.set(Some(RESET + HOUR));
        assert_eq!(offered(runtime), 1);
        inuse::forget(&runtime.paths.home);
    });
}

/// The PC was off for longer than the window: how often it reset is not known, so a person says go on first.
#[test]
fn a_reset_nobody_saw_for_longer_than_its_window_waits_for_the_person() {
    for ordinal in [1, 2] {
        scratch(
            &format!("counted-gap-{ordinal}"),
            &["reset_message"],
            |runtime| {
                let id = counting(runtime, ordinal);
                AT.set(Some(SEEN + 6.0 * HOUR));
                assert_eq!(offered(runtime), 0);
                let held = rule(runtime, &id);
                assert_eq!(
                    (&held["state"], &held["reason"], &held["ordinal"]),
                    (&text("held"), &text("count_gap"), &Value::from(1))
                );
                assert_eq!(held["words"], text("after the reset"));
                assert_eq!(offered(runtime), 0, "and it stays so");
                inuse::forget(&runtime.paths.home);
            },
        );
    }
}

/// A clock that ran ahead closed the window too soon: what it made ready waits for the reset itself, counted once.
#[test]
fn a_clock_that_ran_ahead_does_not_send_one_before_the_reset() {
    for ordinal in [1, 2] {
        scratch(
            &format!("counted-ahead-{ordinal}"),
            &["reset_message"],
            |runtime| {
                let id = counting(runtime, ordinal);
                AT.set(Some(RESET + 120.0));
                let ready = core_takes(runtime, &On).unwrap();
                assert_eq!(ready.len(), usize::from(ordinal == 1));
                AT.set(Some(RESET - HOUR));
                assert_eq!(offered(runtime), 0);
                for taken in &ready {
                    let taken = taken.clone().into_object().unwrap();
                    assert_eq!(core_answers(runtime, &taken, "claim"), Answer::Hold);
                }
                AT.set(Some(RESET + 120.0));
                assert_eq!(core_takes(runtime, &On).unwrap(), ready);
                assert_eq!(rule(runtime, &id)["words"], text("after the reset"));
                inuse::forget(&runtime.paths.home);
            },
        );
    }
}

/// The watcher ended right after the launch was written down, and reset messages were turned off before the next one:
/// it is watched from its launch on, so a day later it is over instead of in flight for ever.
#[test]
fn one_left_at_its_launch_is_watched_though_the_feature_is_off() {
    scratch("counted-off", &["reset_message"], |runtime| {
        let id = counting(runtime, 1);
        let launch = RESET + HOUR;
        AT.set(Some(launch));
        let ready = core_takes(runtime, &On).unwrap();
        let taken = ready[0].clone().into_object().unwrap();
        core_asks(runtime, &taken, &["claim", "launch"]);
        let by_hand = car_adv_store::state::arming::Move {
            actor: text("dashboard"),
            ..Default::default()
        };
        let state = &runtime.state;
        state
            .move_capability(&text("reset_message"), &text("off"), &by_hand)
            .unwrap();
        runtime.states(true, &[]);
        AT.set(Some(launch + 24.0 * HOUR));
        let watched = core_takes(runtime, &On).unwrap();
        assert_eq!(field(&watched[0], "state"), text("in_flight"));
        assert_eq!(field(&watched[0], "sent_at"), Value::Float(launch));
        assert_eq!(rule(runtime, &id)["sent_at"], Value::Float(launch));
        inuse::forget(&runtime.paths.home);
    });
}
