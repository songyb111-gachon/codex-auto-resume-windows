//! Real state and engine, scripted history, clock and launch guard.
#[path = "../../car-engine/tests/r6_world/mod.rs"]
mod r6_world;
use car_engine::{Engine, Row, Store as EnginePort, caught::Caught, py::row};
use car_machine::{domain::ids, json::Value};
use car_store::{
    Options, Store,
    session::{Links, connect},
};
use car_watcher::join::store::EngineStore;
use r6_world::{NOW, World};
use std::{
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};

const THREAD: &str = "00000000-0000-4000-8000-000000000001";
const TURN: &str = "00000000-0000-4000-8000-000000000002";
const ACK: &str = "00000000-0000-4000-8000-000000000003";

struct Plain;
impl Links for Plain {
    fn is_symlink(&self, _: &Path) -> bool {
        false
    }
}
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

fn failed(thread: &str, turn: &str) -> Row {
    let at = Value::Float(NOW - 3600.);
    let id =
        ids::interruption_id(&thread.into(), &turn.into(), &at, &1.into(), &"".into()).unwrap();
    row(vec![
        ("thread_id", thread.into()),
        ("turn_id", turn.into()),
        ("ordinal", 1.into()),
        ("completed_at", at),
        ("started_at", Value::Float(NOW - 3700.)),
        ("interruption_id", id.into()),
        ("category", "usage_limit".into()),
        ("status", "failed".into()),
    ])
}

fn setup() -> (Scratch, Rc<Store>, World, Engine) {
    let path = std::env::temp_dir().join(format!(
        "car-thread-on-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    std::fs::create_dir(&path).unwrap();
    let dir = Scratch(path);
    let mut options = Options::new(Arc::new(Plain));
    options.migrate = true;
    options.clock = Box::new(|| NOW);
    let store = Rc::new(Store::open_with(&dir.0, options).unwrap());
    store.set_enabled(true, NOW - 60.).unwrap();
    let failure = failed(THREAD, TURN);
    let world = World {
        latest_turn: Some(failure.clone()),
        hint: Some(NOW + 300.),
        ..World::default()
    };
    world.failures.replace(vec![failure]);
    let mut engine = world.engine_with_clock(Box::new(car_control::localclock::UtcClock));
    engine.default_home_key = "a".repeat(64);
    engine.store = Box::new(Caught::<dyn EnginePort>(Box::new(EngineStore(
        store.clone(),
        None,
    ))));
    engine.collect().unwrap();
    assert_eq!(only(&store)["reset_at"], Value::Float(NOW + 300.));
    (dir, store, world, engine)
}

fn only(store: &Store) -> Row {
    let mut rows = store.all_records().unwrap();
    assert_eq!(rows.len(), 1);
    rows.pop().unwrap()
}
fn on(store: &Store) {
    store
        .set_thread_enabled(THREAD, true, "gui", Some(NOW))
        .unwrap();
}
fn off(store: &Store) {
    store.cancel_thread(THREAD, NOW, "gui").unwrap();
}

#[test]
fn switching_back_on_reschedules_the_same_wait_and_launches_once() {
    let (_dir, store, mut world, mut engine) = setup();
    let before = only(&store);
    connect(&store.path).unwrap().execute_batch("UPDATE interruptions SET recovery_attempts=1,attempt_count=1,retry_count=2,budget_resets=1,chain_continuations=1").unwrap();
    off(&store);
    assert_eq!(only(&store)["state"], "cancelled".into());
    engine.collect().unwrap();
    assert_eq!(engine.disabled_stops().len(), 1);
    on(&store);
    assert_eq!(only(&store)["state"], "cancelled".into());
    world.hint = Some(NOW + 600.);
    engine.source = Box::new(world.clone());
    engine.clock = Box::new(|| NOW + 1.);
    engine.tick().unwrap();
    let after = only(&store);
    assert_eq!(after["state"], "waiting_reset".into());
    assert_eq!(after["reset_at"], Value::Float(NOW + 600.));
    assert_eq!(
        after["next_retry_at"],
        Value::Float(NOW + 600. + engine.options.reset_grace_seconds)
    );
    for name in [
        "interruption_id",
        "detected_at",
        "chain_origin_id",
        "chain_first_detected_at",
    ] {
        assert_eq!(before[name], after[name]);
    }
    for name in [
        "recovery_attempts",
        "attempt_count",
        "budget_resets",
        "chain_continuations",
    ] {
        assert_eq!(after[name], 1.into());
    }
    assert_eq!(after["retry_count"], 2.into());
    assert_eq!(after["cancel_requested"], false.into());
    for name in ["outcome_at", "last_error"] {
        assert_eq!(after[name], Value::Null);
    }
    engine.clock = Box::new(|| NOW + 590.);
    engine.tick().unwrap();
    assert!(world.sent.borrow().is_none());
    world.accepted_queue = Some(ACK);
    engine.backend = Box::new(world.clone());
    engine.clock = Box::new(|| NOW + 1200.);
    engine.tick().unwrap();
    engine.tick().unwrap();
    assert_eq!(
        world
            .calls
            .borrow()
            .iter()
            .filter(|s| *s == "launch")
            .count(),
        1,
        "{:?} {:?}",
        only(&store),
        world.calls
    );
}

#[test]
fn newest_cancellation_wins_even_at_the_same_clock_reading() {
    let (_dir, store, _world, mut engine) = setup();
    for tier in ["ask_first", "notify_only"] {
        off(&store);
        store
            .set_thread_tier(THREAD, &tier.into(), NOW, "gui")
            .unwrap();
        on(&store);
        engine.collect().unwrap();
        assert_eq!(
            only(&store)["hold"],
            if tier == "ask_first" { "ask" } else { tier }.into()
        );
        assert_eq!(only(&store)["state"], "waiting_reset".into());
    }
    let id = only(&store)["interruption_id"].clone();
    store
        .cancel_interruption(car_store::value::text(&id).unwrap(), NOW, "gui")
        .unwrap();
    off(&store);
    on(&store);
    engine.collect().unwrap();
    assert_eq!(only(&store)["state"], "cancelled".into());
}

#[test]
fn only_a_recent_uncontested_wait_stopped_by_the_switch_can_return() {
    for case in [
        "cancel",
        "all",
        "later",
        "old",
        "handed",
        "other",
        "hidden",
        "kind",
        "off",
        "older",
        "lost",
        "duplicate",
        "withdraw",
        "home",
        "damaged",
        "second",
    ] {
        let (_dir, store, world, mut engine) = setup();
        let id = only(&store)["interruption_id"].clone();
        let key = car_store::value::text(&id).unwrap();
        let sql = |s: &str| connect(&store.path).unwrap().execute_batch(s).unwrap();
        match case {
            "cancel" => {
                store.cancel_interruption(key, NOW, "gui").unwrap();
            }
            "all" => {
                store
                    .cancel_waiting(std::slice::from_ref(&id), NOW, "user_cancelled")
                    .unwrap();
            }
            "handed" => sql("UPDATE interruptions SET submitted_at=1790000000"),
            "withdraw" => sql("UPDATE interruptions SET withdraw_reason='paused'"),
            _ => {}
        }
        off(&store);
        if case != "off" {
            on(&store);
        }
        match case {
            "later" => {
                world.failures.borrow_mut().clear();
            }
            "old" => engine.options.detection_lookback_seconds = 10.,
            "other" => {
                world.failures.replace(vec![failed(THREAD, ACK)]);
                engine.collect().unwrap();
                assert_eq!(store.all_records().unwrap().len(), 2);
                world.failures.replace(vec![failed(THREAD, TURN)]);
            }
            "hidden" => {
                store.hide_history(NOW, "gui").unwrap();
            }
            "kind" => engine.options.recoverable_categories = Some(Default::default()),
            "older" => sql("UPDATE events SET flags=0 WHERE code='cancel'"),
            "lost" => sql("DELETE FROM events WHERE code='cancel'"),
            "duplicate" => {
                world.failures.replace(vec![failed(THREAD, ACK)]);
                engine.collect().unwrap();
                sql(
                    "UPDATE interruptions SET turn_id=(SELECT turn_id FROM interruptions WHERE state='cancelled'),state='failed' WHERE state<>'cancelled'",
                );
                world.failures.replace(vec![failed(THREAD, TURN)]);
            }
            "home" => engine.default_home_key = "b".repeat(64),
            "damaged" => sql("UPDATE interruptions SET next_retry_at=1"),
            "second" => {
                store.cancel_interruption(key, NOW, "gui").unwrap();
            }
            _ => {}
        }
        engine.collect().unwrap();
        let after = store.get(key).unwrap().unwrap();
        assert_eq!(after["cancel_requested"], true.into(), "{case}");
        if case != "handed" {
            assert_eq!(after["state"], "cancelled".into(), "{case}");
        }
        assert!(world.sent.borrow().is_none());
    }
}

#[test]
fn another_switch_or_cancel_between_the_read_and_write_wins() {
    for change in ["off", "cancel", "rearm", "hide", "ended", "replace"] {
        let (dir, store, _world, mut engine) = setup();
        off(&store);
        on(&store);
        let old = only(&store);
        let folder = engine.default_home_key.clone();
        let seen = store.switch_cancel(&old, "", &folder).unwrap().unwrap();
        let other = Store::open(&dir.0, Arc::new(Plain)).unwrap();
        let id = car_store::value::text(&old["interruption_id"]).unwrap();
        match change {
            "off" => other.cancel_thread(THREAD, NOW, "gui").unwrap(),
            "cancel" => {
                other.cancel_interruption(id, NOW, "toast").unwrap();
            }
            "rearm" => {
                other.set_enabled(false, NOW).unwrap();
                other.set_enabled(true, NOW + 1.).unwrap();
            }
            "hide" => {
                other.hide_history(NOW, "gui").unwrap();
            }
            "ended" => connect(&other.path)
                .unwrap()
                .execute_batch("UPDATE interruptions SET state='failed'")
                .unwrap(),
            "replace" => {
                engine.collect().unwrap();
                off(&other);
                on(&other);
            }
            _ => unreachable!(),
        }
        let mut detection = failed(THREAD, TURN);
        detection.shift_remove("status");
        for name in ["limit_type", "reset_at", "uncertain"] {
            detection.insert(name.into(), old[name].clone());
        }
        let options = car_store::records::Register {
            next_retry_at: Some(NOW + 360.),
            folder: folder.clone(),
            ..Default::default()
        };
        assert!(
            !store
                .resume_wait(&detection, NOW, &options, seen, NOW - 60.)
                .unwrap(),
            "{change}"
        );
        assert_eq!(only(&store)["cancel_requested"], true.into());
    }
}

#[test]
fn an_older_reader_sees_an_ordinary_finished_cancellation() {
    let (dir, store, world, engine) = setup();
    off(&store);
    let id = only(&store)["interruption_id"].clone();
    let id = car_store::value::text(&id).unwrap();
    assert!(!store.restore_budget(id, NOW, "gui", 3).unwrap());
    drop((engine, world, store));
    car_store::downgrade::downgrade_state_at(&dir.0, 4, NOW, &Plain).unwrap();
    let older = car_store::legacy::LegacyStore::open(&dir.0, &Plain).unwrap();
    assert!(!older.thread_enabled(THREAD).unwrap());
    assert_eq!(older.thread_of(id).unwrap(), THREAD.into());
    older.set_thread_enabled(THREAD, true).unwrap();
    assert_eq!(
        older.cancel_interruption(id, NOW).unwrap(),
        Some((THREAD.to_owned(), false))
    );
}

#[test]
fn a_copy_of_the_history_in_a_different_home_cannot_claim_the_stop() {
    let (_dir, store, world, mut first) = setup();
    off(&store);
    on(&store);
    let copy = World {
        home_key: "b".repeat(64),
        ..world
    };
    let mut other = copy.engine();
    other.store = Box::new(EngineStore(store.clone(), None));
    other.collect().unwrap();
    assert_eq!(only(&store)["state"], "cancelled".into());
    first.collect().unwrap();
    assert_eq!(only(&store)["state"], "waiting_reset".into());
    other.collect().unwrap();
    assert_eq!(store.all_records().unwrap().len(), 1);
}

#[test]
fn a_plain_cancellation_says_nothing_of_a_copy_in_a_different_home() {
    let (_dir, store, world, _first) = setup();
    let id = only(&store)["interruption_id"].clone();
    store
        .cancel_interruption(car_store::value::text(&id).unwrap(), NOW, "gui")
        .unwrap();
    let copy = World {
        home_key: "b".repeat(64),
        ..world
    };
    let mut other = copy.engine();
    other.store = Box::new(EngineStore(store.clone(), None));
    other.collect().unwrap();
    let rows = store.all_records().unwrap();
    assert_eq!(rows.len(), 2);
    for row in &rows {
        let own = row["interruption_id"] == id;
        let expected = if own { "cancelled" } else { "waiting_reset" };
        assert_eq!(row["state"], expected.into());
    }
}

#[test]
fn declining_an_old_usage_check_does_not_change_what_cancelled_the_wait() {
    let (_dir, store, _world, mut engine) = setup();
    off(&store);
    let before = only(&store);
    let key = car_store::value::text(&before["interruption_id"]).unwrap();
    store.usage_not_checked(key, NOW, "held").unwrap();
    on(&store);
    engine.collect().unwrap();
    let events = store.events(Some(key), None, 20).unwrap();
    let last = events.last().unwrap();
    assert_eq!(last["from_state"], "cancelled".into());
    assert_eq!(last["to_state"], "waiting_reset".into());
    assert_eq!(only(&store)["state"], "waiting_reset".into());
}

#[test]
fn one_damaged_wait_does_not_stop_detection_elsewhere() {
    let (_dir, store, world, mut engine) = setup();
    off(&store);
    on(&store);
    connect(&store.path)
        .unwrap()
        .execute_batch("UPDATE interruptions SET ordinal='bad'")
        .unwrap();
    world.failures.borrow_mut().push(failed(ACK, THREAD));
    for _ in 0..2 {
        engine.collect().unwrap();
    }
    let rows = store.pending_records().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].field("thread_id"), &Value::from(ACK));
}

#[test]
fn an_unsettled_submission_blocks_the_wait_until_reconciliation_ends() {
    let (dir, store, world, mut engine) = setup();
    let id = only(&store)["interruption_id"].clone();
    let key = car_store::value::text(&id).unwrap();
    off(&store);
    on(&store);
    world.failures.replace(vec![failed(THREAD, ACK)]);
    engine.collect().unwrap();
    let db = connect(&store.path).unwrap();
    db.execute_batch("UPDATE interruptions SET state='submission_unknown',submitted_at=detected_at WHERE state='waiting_reset'").unwrap();
    world.failures.replace(vec![failed(THREAD, TURN)]);
    engine.collect().unwrap();
    assert_eq!(
        store.get(key).unwrap().unwrap()["state"],
        "cancelled".into()
    );
    let mut options = Options::new(Arc::new(Plain));
    options.clock = Box::new(|| NOW + 90000.);
    let later = Store::open_with(&dir.0, options).unwrap();
    engine.store = Box::new(EngineStore(Rc::new(later), None));
    engine.clock = Box::new(|| NOW + 90000.);
    engine.collect().unwrap();
    assert_eq!(
        store.get(key).unwrap().unwrap()["state"],
        "waiting_reset".into()
    );
}
