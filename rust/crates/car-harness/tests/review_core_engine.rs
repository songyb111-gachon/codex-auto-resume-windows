//! Reproducers for REVIEW-CORE.md, using the repeat check's scratch databases and backend.

#[path = "repeat/meter.rs"]
mod meter;
#[path = "repeat/world.rs"]
mod world;

use std::sync::Arc;

use car_machine::json::{Map, Value};
use car_policy::plug::Guarded;
use world::World;

fn scratch(case: &str, run: impl FnOnce(&mut World) + std::panic::UnwindSafe) {
    let root =
        std::env::temp_dir().join(format!("car-v0630-hunt-core-{case}-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let result = std::panic::catch_unwind(|| {
        let mut world = World::at(&root, world::BASE, &|_, _, _| Arc::new(Guarded::null()));
        run(&mut world);
    });
    std::fs::remove_dir_all(root).unwrap();
    if let Err(error) = result {
        std::panic::resume_unwind(error);
    }
}

#[test]
#[ignore = "correctness review: CORE-3"]
fn catching_up_one_conversation_at_a_time_bounds_lag_history() {
    scratch("history", |w| {
        for _ in 0..520 {
            let id = w.new_conversation();
            // An unavailable projection followed by a complete one, never two lags at once.
            assert_eq!(w.engine.projection_now(&id), Some(false));
            w.codex(|home| home.add_thread(&id));
            assert_eq!(w.engine.projection_now(&id), Some(true));
            w.clock.turn(86400.0);
        }
        let sizes: std::collections::HashMap<_, _> = w.engine.probe_sizes().into_iter().collect();
        assert_eq!(sizes["stale_since"], 0);
        assert!(
            sizes["stale_seen"] <= 513,
            "retained {} IDs",
            sizes["stale_seen"]
        );
    });
}

#[test]
#[ignore = "correctness review: CORE-4"]
fn losing_the_observation_history_cannot_prove_continuous_freshness() {
    scratch("withdrawal", |w| {
        let target = w.conversation();
        let start = w.clock.now();
        w.sim
            .outcome
            .store(world::QUEUED, std::sync::atomic::Ordering::SeqCst);
        w.codex(|home| home.fail_usage(&target, start, start + 600.0));
        w.tick(1.0);
        w.tick(700.0);
        assert_eq!(w.state(&target).0, "queued");
        w.store.set_enabled(false, w.clock.now()).unwrap();
        w.watch(1.0);
        assert_eq!(w.state(&target).0, "withdrawn_unconfirmed");
        let withdrawn = w.clock.now();
        assert_eq!(w.engine.projection_now(&target), Some(true));
        w.clock.turn(1.0);
        let history = w.codex(|home| home.root.join("thread_history_1.sqlite"));
        let db = rusqlite::Connection::open(history).unwrap();
        let change = |delta: i64| {
            let rows = db
                .execute(
                    "UPDATE thread_history_projection_state
                 SET next_rollout_byte_offset = next_rollout_byte_offset + ?1 WHERE thread_id = ?2",
                    rusqlite::params![delta, target],
                )
                .unwrap();
            assert_eq!(rows, 1);
        };
        change(-1);
        assert_eq!(w.engine.projection_now(&target), Some(false));
        // Other pending records have no projection available. Crossing the limit clears both maps.
        for _ in 0..513 {
            let id = w.new_conversation();
            assert_eq!(w.engine.projection_now(&id), Some(false));
        }
        w.clock.turn(w.engine.options.delivery_timeout_seconds);
        change(1);
        assert_eq!(w.engine.projection_now(&target), Some(true));
        let fresh = w.engine.fresh_throughout(&target, withdrawn);
        w.watch(1.0);
        assert_eq!(
            (fresh, w.state(&target).0.as_str()),
            (false, "submission_unknown")
        );
    });
}

#[test]
#[ignore = "correctness review: CORE-5"]
fn expired_delivery_windows_do_not_accumulate() {
    scratch("opened", |w| {
        let loaded = Value::from("loaded");
        let window = w.engine.options.delivery_timeout_seconds;
        let mut sizes = Vec::new();
        for i in 1..=1024 {
            let mut row = Map::new();
            row.insert("interruption_id".into(), Value::from(format!("{i:064x}")));
            let first = w.clock.now();
            assert_eq!(w.engine.open_reason(&row, &loaded, first).unwrap(), None);
            w.clock.turn(window);
            assert_eq!(
                w.engine
                    .open_reason(&row, &loaded, w.clock.now())
                    .unwrap()
                    .as_deref(),
                Some("not_delivered_on_open")
            );
            w.clock.turn(3600.0);
            if i % 512 == 0 {
                // The queue has drained. Nothing in the store requires a timer.
                w.tick(1.0);
                let counts: std::collections::HashMap<_, _> =
                    w.engine.probe_sizes().into_iter().collect();
                sizes.push(counts["loaded_since"]);
            }
        }
        assert_eq!(
            sizes[1], sizes[0],
            "expired entries at each checkpoint: {sizes:?}"
        );
    });
}

#[test]
#[ignore = "correctness review: CORE-6"]
fn sleep_hold_covers_an_extra_home_before_it_can_send() {
    scratch("sleep", |w| {
        let start = w.clock.now();
        let side = world::Side::at(&w.store.state_dir.join("extra"), start);
        let mut extra = side.engine(
            &w.store,
            Arc::new(Guarded::null()),
            Box::new(|_, _, _| {}),
            Box::new(|_, _| Ok(())),
        );
        extra.home_key = "b".repeat(64);
        for engine in [&mut w.engine, &mut extra] {
            engine
                .policy_values
                .insert("ask_after_sleep_minutes".into(), "m30".into());
        }
        let thread = side.sim.home().new_id();
        side.sim.home().fail_usage(&thread, start, start + 600.0);
        side.clock.turn(1.0);
        extra.tick().unwrap();
        assert_eq!(w.state(&thread).0, "waiting_reset");
        let sends = || side.sim.sends.load(std::sync::atomic::Ordering::SeqCst);
        assert_eq!(sends(), 0);

        // watchloop.rs:743-761 and homes.rs:348-353 deliver the wake to the default
        // engine, then tick that engine and the extra one over the same state.
        let since = side.clock.now();
        side.clock.turn(3600.0);
        w.clock.turn(3601.0);
        w.engine.after_sleep(since, 3600.0).unwrap();
        w.engine.tick().unwrap();
        extra.tick().unwrap();
        assert_eq!(sends(), 0, "a reset during sleep must wait for consent");
    });
}
