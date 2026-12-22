#[path = "../examples/advportfix/gil.rs"]
#[allow(dead_code)]
mod gil;

use std::sync::{Arc, Mutex};

use car_adv::courier::outbox;
use car_adv::state::AdvancedState;
use car_machine::json::Value;

#[test]
#[ignore = "bug hunt: PROM-2"]
fn a_delayed_courier_cannot_dispatch_over_thirty_notices_in_one_hour() {
    let home = std::env::temp_dir().join(format!("car-v0629-hunt-prom-{}", std::process::id()));
    std::fs::create_dir(&home).unwrap();
    let text = home.to_str().unwrap();
    let paths = car_config::Paths::new(
        Some(text),
        text,
        &|_| None,
        car_config::Os::here(false, Arc::new(gil::Links)),
    )
    .unwrap();
    let state = AdvancedState::new(
        paths,
        Arc::new(car_adv::registry::shipped(false).unwrap()),
        Box::new(|| gil::NOW),
        Arc::new(gil::Counter(Mutex::new(0))),
    );
    // The courier couldn't start for an hour. All notifications are still within seven days.
    let now = gil::NOW;
    for i in 0..31 {
        let at = if i < 30 { now - 3700.0 + i as f64 } else { now };
        let written = outbox::enqueue(
            &state,
            &[Value::from("ntfy")],
            &Value::from("recovered"),
            &Value::from("usage_limit"),
            &Value::Null,
            at,
        )
        .unwrap();
        assert_eq!(written, 1);
    }
    // channels::drain walks this entire list. No credentials, network or live sender here.
    let batch = outbox::due(&state, now).unwrap();
    drop(state);
    std::fs::remove_dir_all(home).unwrap();
    assert!(batch.len() <= 30, "{} due at once", batch.len());
}

// The repeat fixture is shared by both editions. Exercise core with the null plug.
#[path = "../../../../../rust/crates/car-harness/tests/repeat/world.rs"]
mod world;

mod meter {
    pub fn passed(_: &str) {}
}

#[test]
#[ignore = "bug hunt: PROM-10"]
fn a_failed_launch_must_not_tell_the_person_a_continuation_went_to_codex() {
    use car_policy::classify::gates::decode_gates;
    use car_policy::plug::Guarded;
    use std::sync::atomic::Ordering;

    let base =
        std::env::temp_dir().join(format!("car-v0629-hunt-prom-words-{}", std::process::id()));
    std::fs::create_dir(&base).unwrap();
    let mut world = world::World::at(&base, world::BASE, &|_, _, _| Arc::new(Guarded::null()));
    let thread = world.new_conversation();
    world.codex(|home| home.fail_with(&thread, world::BASE, "httpConnectionFailed"));
    world
        .sim
        .outcome
        .store(world::NOT_STARTED, Ordering::SeqCst);
    world.tick(1.0);
    world.tick(65.0);
    let first = world.store.all_records().unwrap().pop().unwrap();
    world.tick(180.0);
    let after = world.store.all_records().unwrap().pop().unwrap();
    let gates = decode_gates(&after["gate_eval"]);
    let launches = world.sim.sends.load(Ordering::SeqCst);
    drop(world);
    std::fs::remove_dir_all(base).unwrap();
    assert_eq!(launches, 1);
    assert_eq!(
        first["last_error"],
        Value::from("queue_process_not_started")
    );
    assert_eq!(first["submitted_at"], Value::Null);
    let reason = &gates.get("attempt_budget").unwrap().1;
    let words = car_words::l10n::text(&format!("why.{reason}"), "en", &[]).unwrap();
    assert!(!words.contains("A continuation went"), "{words}");
}

#[test]
#[ignore = "bug hunt: PROM-9"]
fn an_incompatible_engine_is_checked_before_quiet_hours_as_a8_says() {
    use car_machine::json::Str;
    use car_policy::classify::gates::decode_gates;
    use car_policy::plug::Guarded;

    let base =
        std::env::temp_dir().join(format!("car-v0629-hunt-prom-order-{}", std::process::id()));
    std::fs::create_dir(&base).unwrap();
    let mut world = world::World::at(&base, world::BASE, &|_, _, _| Arc::new(Guarded::null()));
    let thread = world.new_conversation();
    world.codex(|home| home.fail_with(&thread, world::BASE, "httpConnectionFailed"));
    world.engine.collect().unwrap();
    world.clock.turn(120.0);
    // BASE is 17:06 UTC. The fixture supplies a UTC local clock.
    for (name, value) in [("quiet_hours_start", "17:00"), ("quiet_hours_end", "18:00")] {
        world
            .engine
            .policy_values
            .insert(Str::from(name), Value::from(value));
    }
    world.engine.engine_state = Box::new(|| Ok(Value::from("incompatible")));
    let row = world.store.all_records().unwrap().pop().unwrap();
    world.engine.attempt(&row).unwrap();
    let after = world.store.all_records().unwrap().pop().unwrap();
    let gates = decode_gates(&after["gate_eval"]);
    drop(world);
    std::fs::remove_dir_all(base).unwrap();
    assert_eq!(
        gates.get("engine_compatible").map(|gate| gate.1.as_str()),
        Some("engine_incompatible"),
        "recorded gates: {:?}",
        gates.0
    );
}

#[test]
#[ignore = "bug hunt: PROM-8"]
fn correcting_a_fast_clock_does_not_schedule_a_second_weekly_update_check() {
    use car_adv::capabilities::Said;
    use car_adv::engine::supervise::{Bound, Direct};
    use car_adv::engine::updatecheck::{CAPABILITY, IdleUpdateCheck, script_of};
    use car_adv::state::scoped::Scoped;
    use car_policy::plug::{ReadFailed, View};
    use std::sync::atomic::{AtomicI64, Ordering};

    struct Enabled(AdvancedState);
    impl Direct for Enabled {
        fn scoped(&self, f: &mut dyn FnMut(&Scoped<'_>)) {
            f(&Scoped {
                state: &self.0,
                capability: Value::from(CAPABILITY),
                on: Some(&|| true),
                verdict: None,
                armed: None,
            });
        }
    }
    struct Idle;
    impl View for Idle {
        fn records_in(&self, _: &[&str]) -> Result<Vec<Value>, ReadFailed> {
            Ok(vec![])
        }
    }
    let home =
        std::env::temp_dir().join(format!("car-v0629-hunt-prom-week-{}", std::process::id()));
    std::fs::create_dir(&home).unwrap();
    let text = home.to_str().unwrap();
    let paths = car_config::Paths::new(
        Some(text),
        text,
        &|_| None,
        car_config::Os::here(false, Arc::new(gil::Links)),
    )
    .unwrap();
    let script = script_of(&paths);
    std::fs::create_dir_all(script.parent().unwrap()).unwrap();
    std::fs::write(script, b"").unwrap();
    let last = gil::NOW as i64;
    let now = Arc::new(AtomicI64::new(last + 60));
    let clock = now.clone();
    let state = AdvancedState::new(
        paths.clone(),
        Arc::new(car_adv::registry::shipped(false).unwrap()),
        Box::new(move || clock.load(Ordering::SeqCst) as f64),
        Arc::new(gil::Counter(Mutex::new(0))),
    );
    assert!(
        state
            .stamp(
                &Value::from(CAPABILITY),
                &Value::from("last_check"),
                &Value::from(last)
            )
            .unwrap()
    );
    // Only ask whether a check is due. No errand, process or network request runs.
    let check = IdleUpdateCheck::new(
        paths,
        Some(Box::new(|_, _| panic!("unexpected launch"))),
        Box::new(|| Ok(Value::Bool(false))),
        Box::new(|_| panic!("unexpected worker")),
        Box::new(|| Ok(Value::Null)),
        Box::new(|_| Ok(())),
    );
    check.bind_to(Bound::Direct(Arc::new(Enabled(state))));
    let before = matches!(check.ticked(&Idle), Ok(Said::Defer));
    now.store(last - 60, Ordering::SeqCst);
    let due = matches!(check.ticked(&Idle), Ok(Said::Errand(_)));
    drop(check);
    std::fs::remove_dir_all(home).unwrap();
    assert!(before);
    assert!(
        !due,
        "an update check was scheduled again after a two-minute correction"
    );
}

#[test]
#[ignore = "bug hunt: PROM-7"]
fn detection_with_no_recovery_due_does_not_read_usage_offline() {
    use car_machine::json::Str;
    use car_policy::plug::Guarded;

    let base = std::env::temp_dir().join(format!(
        "car-v0629-hunt-prom-offline-{}",
        std::process::id()
    ));
    std::fs::create_dir(&base).unwrap();
    let mut world = world::World::at(&base, world::BASE, &|_, _, _| Arc::new(Guarded::null()));
    let thread = world.new_conversation();
    world.codex(|home| {
        home.fail_usage(&thread, world::BASE, world::BASE + 3600.0);
        let path = home
            .root
            .join("sessions")
            .join(format!("rollout-{thread}.jsonl"));
        // Preserve every byte offset. This is an unrecognised tag with only a 95% hint.
        let original = std::fs::read_to_string(&path).unwrap();
        let changed = original
            .replace("usage_limit_exceeded", "other_limit_exceeded")
            .replace("used_percent\": 100", "used_percent\":  95");
        assert_eq!(original.len(), changed.len());
        std::fs::write(path, changed).unwrap();
        let db = rusqlite::Connection::open(home.root.join("thread_history_1.sqlite")).unwrap();
        db.execute(
            "UPDATE thread_turns SET error_json=? WHERE thread_id=?",
            [r#"{"codexErrorInfo":"otherLimitExceeded"}"#, &thread],
        )
        .unwrap();
    });
    world
        .engine
        .policy_values
        .insert(Str::from("wait_for_network"), Value::Bool(true));
    world.engine.connectivity = Box::new(|| Ok(Value::Bool(false)));
    assert!(world.engine.offline());
    assert!(world.engine.usage_cached().is_none());
    world.engine.collect().unwrap();
    let asked = world.engine.usage_cached().is_some();
    let records = world.store.all_records().unwrap().len();
    drop(world);
    std::fs::remove_dir_all(base).unwrap();
    assert_eq!(records, 0);
    assert!(
        !asked,
        "the simulated backend was asked for live usage during detection"
    );
}
