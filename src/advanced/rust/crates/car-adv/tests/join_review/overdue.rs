//! A scheduled message goes within a day of its time or not at all, whether or not this program ran in between.
use super::saved_home::{On, drive};
use super::*;
#[path = "series.rs"]
mod series;
use car_adv_codex::codex::inuse;
use car_adv_store::ledger::Answer;
use car_adv_store::state::prompts::When;

const DUE: f64 = 1_800_000_000.0;
const HOUR: f64 = 3600.0;
const DAY: f64 = 24.0 * HOUR;

/// A message saved an hour before its time; `every` makes it a series of three.
fn saved(runtime: &Runtime, words: &str, every: &str) -> Value {
    AT.set(Some(DUE - HOUR));
    drive(runtime, "First");
    let (_, home) = inuse::told(Some(&runtime.paths.home)).unwrap();
    let mut when = When {
        home: text(&home),
        while_running: text("queue"),
        at: DUE.into(),
        ..When::default()
    };
    let mut trigger = "at_time";
    if !every.is_empty() {
        trigger = "recurring";
        when.every = text(every);
        when.occurrences = 3.into();
    }
    let id = runtime
        .state
        .add_prompt(&text(THREAD), &text(words), &text(trigger), &when);
    Value::from(id.unwrap())
}

fn row(runtime: &Runtime, id: &Value) -> Map {
    runtime.state.prompt(id).unwrap().unwrap()
}

fn words(offered: &[Value]) -> Vec<Value> {
    offered.iter().map(|one| field(one, "words")).collect()
}

#[test]
fn one_more_than_a_day_late_is_dropped_on_the_first_look() {
    scratch("overdue-first", &["prompt_queue"], |runtime| {
        let id = saved(runtime, "for yesterday", "");
        AT.set(Some(DUE + DAY + HOUR));
        assert!(core_takes(runtime, &On).unwrap().is_empty());
        let row = row(runtime, &id);
        assert_eq!(
            (&row["state"], &row["reason"], &row["record_id"]),
            (&text("done"), &text("expired"), &Value::Null)
        );
        inuse::forget(&runtime.paths.home);
    });
}

#[test]
fn one_less_than_a_day_late_still_goes() {
    scratch("overdue-still", &["prompt_queue"], |runtime| {
        saved(runtime, "for today", "");
        AT.set(Some(DUE + DAY - HOUR));
        let offered = core_takes(runtime, &On).unwrap();
        assert_eq!(words(&offered), [text("for today")]);
        inuse::forget(&runtime.paths.home);
    });
}

/// Its day counts from when the one before it was over, as it does for one that is ready.
#[test]
fn one_that_stood_behind_another_has_its_own_day() {
    scratch("overdue-behind", &["prompt_queue"], |runtime| {
        saved(runtime, "first", "");
        saved(runtime, "second", "");
        AT.set(Some(DUE + DAY + HOUR));
        assert!(core_takes(runtime, &On).unwrap().is_empty());
        AT.set(Some(DUE + DAY + 2.0 * HOUR));
        let offered = core_takes(runtime, &On).unwrap();
        assert_eq!(words(&offered), [text("second")]);
        inuse::forget(&runtime.paths.home);
    });
}

#[test]
fn a_weekly_one_more_than_a_day_late_waits_for_its_next_week() {
    scratch("overdue-week", &["prompt_queue"], |runtime| {
        let id = saved(runtime, "weekly", "week");
        AT.set(Some(DUE + 3.0 * DAY));
        assert!(core_takes(runtime, &On).unwrap().is_empty());
        let late = row(runtime, &id);
        assert_eq!(late["state"], text("waiting"));
        assert_eq!(late["reason"], text("expired"));
        assert_eq!(late["sent_count"], Value::from(1));
        assert_eq!(late["due_at"], Value::Float(DUE + 7.0 * DAY));
        AT.set(Some(DUE + 7.0 * DAY));
        let offered = core_takes(runtime, &On).unwrap();
        assert_eq!(words(&offered), [text("weekly")]);
        inuse::forget(&runtime.paths.home);
    });
}

/// A daily one always has a time within the last day: the days nothing ran are used, and the last one goes.
#[test]
fn a_daily_one_goes_for_the_last_day_that_fell() {
    scratch("overdue-daily", &["prompt_queue"], |runtime| {
        let id = saved(runtime, "daily", "day");
        AT.set(Some(DUE + 1.5 * DAY));
        let offered = core_takes(runtime, &On).unwrap();
        assert_eq!(words(&offered), [text("daily")]);
        assert_eq!(row(runtime, &id)["due_at"], Value::Float(DUE + DAY));
        inuse::forget(&runtime.paths.home);
    });
}

/// A clock an hour ahead made it ready while nothing could take it; put right, it waits for its own time again.
#[test]
fn a_clock_that_ran_ahead_does_not_send_one_before_its_time() {
    scratch("overdue-ahead", &["prompt_queue"], |runtime| {
        let id = saved(runtime, "at its time", "");
        AT.set(Some(DUE + 60.0));
        let offered = core_takes(runtime, &On).unwrap();
        assert_eq!(words(&offered), [text("at its time")]);
        AT.set(Some(DUE - HOUR));
        assert!(core_takes(runtime, &On).unwrap().is_empty());
        let taken = offered[0].clone().into_object().unwrap();
        assert_eq!(core_answers(runtime, &taken, "claim"), Answer::Hold);
        assert_eq!(row(runtime, &id)["state"], text("ready"));
        AT.set(Some(DUE));
        assert_eq!(core_takes(runtime, &On).unwrap(), offered);
        assert_eq!(core_answers(runtime, &taken, "claim"), Answer::Defer);
        inuse::forget(&runtime.paths.home);
    });
}
