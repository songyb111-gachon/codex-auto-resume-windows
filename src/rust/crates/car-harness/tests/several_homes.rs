//! What one watcher does once for every Codex home it recovers in (FLOW-1, CORE-6): a person's usage requests and a sleep.
//! Scratch databases and stand-ins only: no lock of Windows', no Codex, no clock but the test's.

#[path = "repeat/world.rs"]
mod world;

mod meter {
    pub fn passed(_: &str) {}
}

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use car_machine::json::Value;
use car_policy::plug::Guarded;
use car_store::Store;
use car_watcher::fail::{Failed, Res};
use car_watcher::homes::{EveryHome, HeldLock, HomeBackend, HomeRun, Homes, HomesApp};
use car_watcher::join::engine::Driven;
use car_watcher::waking::Sleeper;
use car_watcher::watchloop::{Adapter, TickEngine};
use world::{BASE, Side, World};

struct Held;
impl HeldLock for Held {
    fn identity(&self) -> Option<String> {
        None
    }
    fn held(&self) -> bool {
        true
    }
    fn exit(&mut self) {}
}

struct Asked;
impl HomeBackend for Asked {
    fn app_identity(&mut self) -> Res<Value> {
        Ok(Value::Null)
    }
}

/// The run of another home over `side`, its recoveries kept in `store`.
fn run(side: &Side, store: &Rc<Store>, key: &str) -> HomeRun {
    let mut engine = side.engine(
        store,
        Arc::new(Guarded::null()),
        Box::new(|_, _, _| {}),
        Box::new(|_, _| Ok(())),
    );
    engine.home_key = key.to_owned();
    HomeRun {
        key: key.to_owned(),
        path: String::new(),
        alias: Value::Null,
        lock: Rc::new(RefCell::new(Box::new(Held))),
        backend: Box::new(Asked),
        engine: Box::new(Driven(engine)),
        retiring: false,
        other_home: false,
        asked_at: f64::NEG_INFINITY,
    }
}

/// One usage limit in `side`'s conversation number `thread`, found by `look`.
fn limit(side: &Side, thread: u64, reset: f64) -> String {
    let thread = format!("00000000-0000-4000-9000-{thread:012x}");
    side.sim.home().fail_usage(&thread, side.clock.now(), reset);
    side.clock.turn(1.0);
    thread
}

fn field(store: &Store, thread: &str, name: &str) -> String {
    let rows = store.all_records().unwrap();
    let row = rows
        .iter()
        .find(|row| row.get("thread_id") == Some(&Value::from(thread)))
        .expect("a record");
    match row.get(name) {
        Some(Value::Str(text)) => text.as_str().unwrap().to_owned(),
        _ => String::new(),
    }
}

/// Three homes, each with a recovery a person asked about. Each engine answers for its own, and the home no engine looks
/// at is said not checked, once, after the homes watched had their look.
#[test]
fn each_home_answers_its_own_retry_and_an_unwatched_home_is_said() {
    let mut w = World::new("several-asked", &|_, _, _| Arc::new(Guarded::null()));
    let store = w.store.clone();
    let folder = store.state_dir.clone();
    let (extra, left) = (
        Side::at(&folder.join("extra"), BASE),
        Side::at(&folder.join("left"), BASE),
    );
    let mut homes = Homes::new();
    homes.runs.push(run(&extra, &store, &"a".repeat(64)));
    let threads = [
        w.conversation(),
        limit(&extra, 1, BASE + 3600.0),
        limit(&left, 2, BASE + 3600.0),
    ];
    w.codex(|home| home.fail_usage(&threads[0], BASE, BASE + 3600.0));
    w.tick(1.0);
    homes.runs[0].engine.tick().unwrap();
    run(&left, &store, &"b".repeat(64)).engine.tick().unwrap();
    let asked = threads
        .each_ref()
        .map(|thread| field(&store, thread, "interruption_id"));
    for key in &asked {
        assert!(store.ask_usage_check(key, BASE + 1.0, "rescan").unwrap());
    }
    let standing = || {
        asked
            .each_ref()
            .map(|key| store.usage_check_asked(key).is_some())
    };

    w.tick(1.0);
    assert_eq!(standing(), [false, true, true]);
    // Before its engine has looked, a watched home's request is nobody else's to answer.
    homes.requests_left(&store, BASE + 2.0).unwrap();
    assert_eq!(standing(), [false, true, false]);
    homes.runs[0].engine.tick().unwrap();
    homes.requests_left(&store, BASE + 2.0).unwrap();
    assert_eq!(standing(), [false; 3]);

    let shown = store.usage_checks_shown(BASE).unwrap();
    let said = asked.each_ref().map(|key| match shown.get(key.as_str()) {
        Some(Value::Object(entry)) => (
            entry.get("read").cloned().unwrap(),
            entry.get("why").cloned().unwrap(),
        ),
        other => panic!("{other:?}"),
    });
    let read = (Value::from("available"), Value::Null);
    let unread = (Value::from("not_checked"), Value::from("held"));
    assert_eq!(said, [read.clone(), read, unread]);
    assert_eq!(extra.sim.sends.load(Ordering::SeqCst), 1);
    assert_eq!(left.sim.sends.load(Ordering::SeqCst), 0);
}

/// A long sleep in which a reset of the default home and two of another fell due: all three wait for a person, and
/// one notice says so of them together.
#[test]
fn one_notice_holds_what_fell_due_in_every_home() {
    let mut w = World::new("several-slept", &|_, _, _| Arc::new(Guarded::null()));
    let store = w.store.clone();
    let extra = Side::at(&store.state_dir.join("extra"), BASE);
    let mut homes = Homes::new();
    homes.runs.push(run(&extra, &store, &"a".repeat(64)));
    let own = w.conversation();
    w.codex(|home| home.fail_usage(&own, BASE, BASE + 600.0));
    let threads = [
        own,
        limit(&extra, 1, BASE + 600.0),
        limit(&extra, 2, BASE + 900.0),
        limit(&extra, 3, BASE + 9000.0),
    ];
    w.tick(3.0);
    homes.runs[0].engine.tick().unwrap();
    let told = Rc::new(RefCell::new(Vec::new()));
    let telling = Rc::clone(&told);
    w.engine.notify_sink = Box::new(move |event, payload| {
        telling
            .borrow_mut()
            .push((event.to_owned(), payload.get("count").cloned()));
        Ok(())
    });
    let mut settings = car_policy::settings::defaults();
    settings.insert("ask_after_sleep_minutes".into(), Value::from("m30"));
    w.engine.policy_values = settings;
    let since = w.clock.now();
    w.clock.turn(3600.0);
    extra.clock.turn(3600.0);
    let mut default = Told(&mut w.engine);
    EveryHome {
        default: &mut default,
        homes: &mut homes,
    }
    .after_sleep(since, 3600.0, since + 3600.0)
    .unwrap();
    assert_eq!(
        *told.borrow(),
        [("after_sleep".to_owned(), Some(Value::from(3)))]
    );
    let holds = threads
        .each_ref()
        .map(|thread| field(&store, thread, "hold"));
    assert_eq!(holds, ["after_sleep", "after_sleep", "after_sleep", ""]);
    w.tick(1.0);
    homes.runs[0].engine.tick().unwrap();
    assert_eq!(w.sim.sends.load(Ordering::SeqCst), 0);
    assert_eq!(extra.sim.sends.load(Ordering::SeqCst), 0);
    // Let go by a person, the other home's recovery is its own engine's to continue.
    let key = field(&store, &threads[1], "interruption_id");
    assert!(
        store
            .release_hold(&key, &threads[1], extra.clock.now(), "gui")
            .unwrap()
            .0
    );
    extra.clock.turn(61.0);
    homes.runs[0].engine.tick().unwrap();
    assert_eq!(extra.sim.sends.load(Ordering::SeqCst), 1);
}

struct Told<'a>(&'a mut car_engine::Engine);
impl Sleeper for Told<'_> {
    fn after_sleep(&mut self, since: f64, slept: f64, woke: f64) -> Res<()> {
        self.0.after_sleep(since, slept, woke).unwrap();
        Ok(())
    }
}

/// The watcher as `Homes::tick` asks it: nothing but a failure, and there is none.
struct App;
impl HomesApp for App {
    fn values(&self) -> Value {
        Value::Null
    }
    fn info(&self, _: &str) {}
    fn record_failure(&self, label: &str, failed: &Failed) {
        panic!("{label}: {}", failed.class());
    }
    fn now(&mut self) -> f64 {
        BASE + 1500.0
    }
    fn monotonic(&mut self) -> f64 {
        1500.0
    }
    fn path_os(&self) -> Arc<dyn car_policy::settings::os::Os + Send + Sync> {
        Arc::new(car_control::host::PlatformOs)
    }
    fn default_codex_exe(&mut self) -> Option<String> {
        None
    }
    fn default_app_identity(&mut self) -> Res<Value> {
        unreachable!()
    }
    fn default_lock_identity(&self) -> Option<String> {
        unreachable!()
    }
    fn codex_home(&self) -> String {
        unreachable!()
    }
    fn extra_home_lock(&mut self, _: &str) -> Result<Box<dyn HeldLock>, Adapter> {
        unreachable!()
    }
    fn home_backend(&mut self, _: &str, _: &str) -> Res<Box<dyn HomeBackend>> {
        unreachable!()
    }
    fn home_engine(
        &mut self,
        _: &Rc<Store>,
        _: &str,
        _: &str,
        _: &str,
        _: Rc<RefCell<Box<dyn HeldLock>>>,
    ) -> Res<Box<dyn TickEngine>> {
        unreachable!()
    }
}

/// The PC sleeps while one home is looked at: the home after it holds what fell due then, before it can send it.
#[test]
fn a_sleep_between_two_homes_is_told_before_the_second_looks() {
    let mut w = World::new("several-between", &|_, _, _| Arc::new(Guarded::null()));
    let store = w.store.clone();
    let mut settings = car_policy::settings::defaults();
    settings.insert("ask_after_sleep_minutes".into(), Value::from("m30"));
    w.engine.policy_values = settings;
    let sides = ["one", "two"].map(|name| Side::at(&store.state_dir.join(name), BASE));
    let mut homes = Homes::new();
    for (side, key) in sides.iter().zip(["a", "b"]) {
        homes.runs.push(run(side, &store, &key.repeat(64)));
    }
    let due = limit(&sides[1], 1, BASE + 600.0);
    for run in &mut homes.runs {
        run.engine.tick().unwrap();
    }
    let since = sides[1].clock.now();
    let mut looks = 0;
    homes
        .tick(&mut App, &mut |_, homes| {
            looks += 1;
            if looks == 1 {
                return Ok(()); // awake until here: the first home's look is the one the PC sleeps in
            }
            w.clock.turn(3600.0);
            sides[1].clock.turn(3600.0);
            let mut default = Told(&mut w.engine);
            EveryHome {
                default: &mut default,
                homes,
            }
            .after_sleep(since, 3600.0, since + 3600.0)
        })
        .unwrap();
    assert_eq!(looks, 2);
    assert_eq!(field(&store, &due, "hold"), "after_sleep");
    assert_eq!(sides[1].sim.sends.load(Ordering::SeqCst), 0);
    // Without the look between them it would have been sent: let go, it is.
    let key = field(&store, &due, "interruption_id");
    let now = sides[1].clock.now();
    assert!(store.release_hold(&key, &due, now, "gui").unwrap().0);
    sides[1].clock.turn(61.0);
    homes.tick(&mut App, &mut |_, _| Ok(())).unwrap();
    assert_eq!(sides[1].sim.sends.load(Ordering::SeqCst), 1);
}

#[test]
fn removal_cancels_a_recovery_that_pause_returned_to_waiting() {
    let w = World::new("car-v0629-men2-withdraw", &|_, _, _| {
        Arc::new(Guarded::null())
    });
    let extra = Side::at(&w.store.state_dir.join("extra"), BASE);
    let mut homes = Homes::new();
    let thread = limit(&extra, 1, BASE + 60.0);
    homes.runs.push(run(&extra, &w.store, &"c".repeat(64)));
    extra.sim.outcome.store(world::QUEUED, Ordering::SeqCst);
    homes.runs[0].engine.tick().unwrap();
    extra.clock.turn(130.0);
    homes.runs[0].engine.tick().unwrap();
    assert_eq!(extra.sim.sends.load(Ordering::SeqCst), 1);
    w.store.set_enabled(false, extra.clock.now()).unwrap();
    homes.sync(&mut App, &w.store).unwrap();
    homes.runs[0].engine.tick().unwrap();
    extra.clock.turn(1200.0);
    homes.runs[0].engine.tick().unwrap();
    homes.sync(&mut App, &w.store).unwrap();
    assert_eq!(field(&w.store, &thread, "state"), "cancelled");
    assert!(homes.runs.is_empty());
}

#[test]
fn a_failed_removal_is_retried_before_the_lock_is_released() {
    let w = World::new("car-v0629-men2-retry", &|_, _, _| Arc::new(Guarded::null()));
    let extra = Side::at(&w.store.state_dir.join("extra"), BASE);
    let mut homes = Homes::new();
    homes.sync(&mut App, &w.store).unwrap();
    let thread = limit(&extra, 1, BASE + 3600.0);
    homes.runs.push(run(&extra, &w.store, &"c".repeat(64)));
    homes.runs[0].engine.tick().unwrap();
    let db = car_store::session::connect(&w.store.path).unwrap();
    db.execute_batch(
        "CREATE TRIGGER busy BEFORE UPDATE ON interruptions BEGIN SELECT RAISE(ABORT,'busy'); END",
    )
    .unwrap();
    assert!(homes.sync(&mut App, &w.store).is_err());
    assert!(homes.runs[0].retiring);
    db.execute_batch("DROP TRIGGER busy").unwrap();
    homes.sync(&mut App, &w.store).unwrap();
    assert_eq!(field(&w.store, &thread, "state"), "cancelled");
    assert!(homes.runs.is_empty());
}
