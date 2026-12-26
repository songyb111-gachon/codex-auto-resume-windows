//! Scratch rollouts, SQLite files and backend only.
#[path = "repeat/world.rs"]
mod world;

mod meter {
    use std::cell::RefCell;

    type Act = Option<(&'static str, Box<dyn FnOnce()>)>;
    thread_local!(static ACT: RefCell<Act> = const { RefCell::new(None) });

    /// Does `act` once, the next time the engine is at `point`.
    pub fn during(point: &'static str, act: impl FnOnce() + 'static) {
        ACT.set(Some((point, Box::new(act))));
    }
    pub fn passed(point: &str) {
        if let Some((_, act)) = ACT.with(|each| each.borrow_mut().take_if(|each| each.0 == point)) {
            act();
        }
    }
}

use car_machine::json::Value;
use car_policy::plug::Guarded;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use world::{BASE, World};

fn scratch(name: &str) -> World {
    World::new(&format!("car-v0629-men2-{name}"), &|_, _, _| {
        Arc::new(Guarded::null())
    })
}

fn limit(w: &mut World, reset: f64) -> String {
    let thread = w.new_conversation();
    let now = w.clock.now();
    w.codex(|home| home.fail_usage(&thread, now, reset));
    w.tick(1.0);
    assert_eq!(w.state(&thread).0, "waiting_reset");
    thread
}

#[test]
fn a_sleep_in_the_first_send_stops_the_next_due_look() {
    let mut w = scratch("between");
    limit(&mut w, BASE + 60.0);
    let later = limit(&mut w, BASE + 600.0);
    w.engine
        .policy_values
        .insert("ask_after_sleep_minutes".into(), Value::from("m30"));
    let flag = std::rc::Rc::new(std::cell::Cell::new(false));
    let woke = flag.clone();
    w.engine.wake_pending = Box::new(move || woke.get());
    let clock = w.clock.clone();
    meter::during("backend.send", move || {
        clock.turn(3600.0);
        flag.set(true);
    });
    let since = w.clock.now();
    w.tick(130.0);
    assert_eq!(w.sim.sends.load(Ordering::SeqCst), 1);
    w.engine.after_sleep(since, 3600.0, w.clock.now()).unwrap();
    let row = w.store.get(&w.record(&later)).unwrap().unwrap();
    assert_eq!(row.get("hold"), Some(&Value::from("after_sleep")));
}

#[test]
fn a_wake_after_the_claim_stops_the_launch() {
    let mut w = scratch("launch");
    limit(&mut w, BASE + 60.0);
    let flag = std::rc::Rc::new(std::cell::Cell::new(false));
    let woke = flag.clone();
    w.engine.wake_pending = Box::new(move || woke.get());
    w.engine.log_sink = Box::new(move |_, event, _| {
        if event == "queue_submission_started" {
            flag.set(true);
        }
    });
    w.tick(130.0);
    assert_eq!(w.sim.sends.load(Ordering::SeqCst), 0);
}

#[test]
fn setting_the_clock_back_cannot_keep_an_old_available_reading_alive() {
    let mut w = scratch("usage-age");
    let thread = limit(&mut w, BASE + 7200.0);
    let key = w.record(&thread);
    let elapsed = std::rc::Rc::new(std::cell::Cell::new(0.0));
    let clock = elapsed.clone();
    w.engine.monotonic = Box::new(move || clock.get());
    w.engine.usage().unwrap();
    w.sim.usage_out.store(2, Ordering::SeqCst);
    elapsed.set(3600.0);
    w.clock.turn(5.0);
    assert!(
        w.store
            .ask_usage_check(&key, w.clock.now(), "retry")
            .unwrap()
    );
    w.tick(1.0);
    assert_eq!(w.sim.sends.load(Ordering::SeqCst), 0);
    assert_eq!(
        w.store.get(&key).unwrap().unwrap().get("reset_at"),
        Some(&Value::Float(BASE + 7200.0))
    );
}

#[test]
fn first_live_reset_survives_an_unknown_window_at_the_deadline() {
    let mut w = scratch("mixed-reset");
    let thread = limit(&mut w, BASE + 60.0);
    let key = w.record(&thread);
    let mut changes = car_machine::json::Map::new();
    changes.insert("reset_at".into(), Value::Null);
    w.store.update(&key, &changes, &Default::default()).unwrap();
    w.sim.usage_out.store(2, Ordering::SeqCst);
    w.tick(130.0);
    // This fixture's week is six poll intervals.
    for _ in 0..5 {
        w.tick(900.0);
    }
    let now = w.clock.now() + 900.0;
    let tomorrow = now + 86400.0;
    let window = |at| {
        Value::Object(
            [
                ("used_percent".into(), Value::from(100)),
                ("reset_at".into(), at),
            ]
            .into_iter()
            .collect(),
        )
    };
    let reading = Value::Object(
        [
            ("available".into(), Value::Bool(false)),
            ("reset_at".into(), Value::Null),
            (
                "windows".into(),
                Value::Array(vec![window(Value::Null), window(Value::Float(tomorrow))]),
            ),
        ]
        .into_iter()
        .collect(),
    );
    w.engine.set_usage_cache(Some((now, reading)));
    w.tick(900.0);
    assert_eq!(w.state(&thread).0, "waiting_for_usage");
    assert_eq!(
        w.store.get(&key).unwrap().unwrap().get("reset_at"),
        Some(&Value::Float(tomorrow))
    );
}

#[test]
fn unpostpone_after_a_due_tick_keeps_the_original_schedule() {
    let mut w = scratch("postponed");
    let thread = limit(&mut w, BASE + 60.0);
    let key = w.record(&thread);
    assert!(
        w.store
            .postpone(
                &key,
                &thread,
                &Value::Float(BASE + 86400.0),
                w.clock.now(),
                "gui"
            )
            .unwrap()
            .0
    );
    w.tick(130.0);
    assert_eq!(w.sim.sends.load(Ordering::SeqCst), 0);
    // Still due at every poll, and written at the first alone.
    let first = w
        .store
        .get(&key)
        .unwrap()
        .unwrap()
        .get("gate_eval_at")
        .cloned();
    assert!(matches!(first, Some(Value::Float(_))), "{first:?}");
    w.tick(30.0);
    let second = w
        .store
        .get(&key)
        .unwrap()
        .unwrap()
        .get("gate_eval_at")
        .cloned();
    assert_eq!(first, second);
    assert!(
        w.store
            .unpostpone(&key, &thread, w.clock.now(), "gui")
            .unwrap()
            .0
    );
    w.tick(1.0);
    assert_eq!(w.sim.sends.load(Ordering::SeqCst), 1);
}

#[test]
fn passing_the_old_answer_time_does_not_consume_a_new_request() {
    let mut w = scratch("clock-back");
    let thread = limit(&mut w, BASE + 7200.0);
    let key = w.record(&thread);
    w.sim.usage_out.store(2, Ordering::SeqCst);
    w.clock.turn(90.0);
    assert!(
        w.store
            .ask_usage_check(&key, w.clock.now(), "retry")
            .unwrap()
    );
    w.tick(1.0);
    w.clock.turn(-60.0);
    assert!(
        w.store
            .ask_usage_check(&key, w.clock.now(), "rescan")
            .unwrap()
    );
    w.sim.usage_out.store(0, Ordering::SeqCst);
    // Pass the previous answer by 35 seconds, outside the 30-second
    // reading cache but within the second request's 120-second lifetime.
    w.tick(95.0);
    assert_eq!(w.sim.sends.load(Ordering::SeqCst), 1);
}

#[test]
fn two_clicks_in_one_clock_tick_are_distinct() {
    let mut w = scratch("equal");
    let thread = limit(&mut w, BASE + 7200.0);
    let key = w.record(&thread);
    let at = w.clock.now();
    let store = w.store.clone();
    w.sim.usage_out.store(2, Ordering::SeqCst);
    assert!(store.ask_usage_check(&key, at, "retry").unwrap());
    let id = key.clone();
    meter::during("backend.usage", move || {
        assert!(store.ask_usage_check(&id, at, "rescan").unwrap());
    });
    w.tick(1.0);
    assert_eq!(w.store.usage_check_asked(&key), Some(at));
    w.tick(1.0);
    assert_eq!(w.store.usage_check_asked(&key), None);
}

#[test]
fn changing_a_homes_role_does_not_register_a_cancelled_failure_again() {
    for extra in [true, false] {
        let mut w = scratch(if extra { "promote" } else { "demote" });
        let path_key = "a".repeat(64);
        w.engine.default_home_key = path_key.clone();
        if extra {
            w.engine.home_key = path_key.clone();
        }
        let thread = limit(&mut w, BASE + 600.0);
        let key = w.record(&thread);
        w.store
            .cancel_interruption(&key, BASE + 2.0, "gui")
            .unwrap();
        w.engine.home_key = if extra { String::new() } else { path_key };
        w.tick(700.0);
        assert_eq!(w.store.all_records().unwrap().len(), 1);
        assert_eq!(w.state(&thread).0, "cancelled");
        assert_eq!(w.sim.sends.load(Ordering::SeqCst), 0);
    }
}

#[test]
fn changing_a_homes_role_keeps_an_unknown_send() {
    let mut w = scratch("unknown");
    w.engine.home_key = "b".repeat(64);
    let thread = limit(&mut w, BASE + 60.0);
    w.sim.outcome.store(world::UNKNOWN, Ordering::SeqCst);
    w.tick(130.0);
    let before = w.state(&thread);
    assert_eq!(w.sim.sends.load(Ordering::SeqCst), 1);
    w.engine.default_home_key = std::mem::take(&mut w.engine.home_key);
    w.tick(1000.0);
    assert_eq!(w.store.all_records().unwrap().len(), 1);
    assert_eq!(w.state(&thread), before);
    assert_eq!(w.sim.sends.load(Ordering::SeqCst), 1);
}
