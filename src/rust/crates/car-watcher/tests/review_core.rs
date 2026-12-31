//! Regression cases of the watcher's core. No live listener, power request, or installed state.

use std::sync::{Arc, OnceLock};

use car_machine::json::from_str;
use car_watcher::fail::Res;
use car_watcher::waking::{Counts, Listener, PowerPort, Sleeper, Waking};

type Heard = Arc<dyn Fn() + Send + Sync>;
struct Power(Arc<OnceLock<Heard>>, Option<Counts>);
struct Listening;

impl Listener for Listening {
    fn start(&mut self) -> bool {
        true
    }
    fn stop(&mut self) {}
}

impl PowerPort for Power {
    fn counts(&self) -> Counts {
        self.1.clone().unwrap_or_else(|| Arc::new(|| None))
    }
    fn listener(&self, heard: Heard) -> Box<dyn Listener> {
        assert!(self.0.set(heard).is_ok());
        Box::new(Listening)
    }
    fn keep_awake(&self, _: bool) -> bool {
        unreachable!()
    }
    fn on_mains(&self) -> Option<bool> {
        unreachable!()
    }
}

struct Engine {
    heard: Heard,
    invalidations: usize,
    /// Fails so many times first, the state being busy.
    busy: usize,
}

impl Sleeper for Engine {
    fn after_sleep(&mut self, _: f64, _: f64, _: f64) -> Res<()> {
        if self.busy > 0 {
            self.busy -= 1;
            return Err(car_watcher::fail::Fault::named("StoreError", "busy"));
        }
        self.invalidations += 1;
        if self.invalidations == 1 {
            // A second resume after this call has already invalidated the caches.
            std::thread::scope(|s| {
                s.spawn(|| (self.heard)());
            });
        }
        Ok(())
    }
}

#[test]
fn resume_during_after_sleep_reaches_the_next_tick() {
    let callback = Arc::new(OnceLock::new());
    let mut waking = Waking::new(
        Box::new(Power(callback.clone(), None)),
        Arc::new(|| Ok(())),
        Box::new(|| 1000.0),
    );
    let settings = from_str(r#"{"ask_after_sleep_minutes":"m30"}"#).unwrap();
    waking.before(None, &settings, &|_| {}).unwrap();
    let mut engine = Engine {
        heard: callback.get().unwrap().clone(),
        invalidations: 0,
        busy: 0,
    };
    (engine.heard)();
    waking
        .before(Some(&mut engine), &settings, &|_| {})
        .unwrap();
    assert_eq!(engine.invalidations, 1);
    waking
        .before(Some(&mut engine), &settings, &|_| {})
        .unwrap();
    assert_eq!(engine.invalidations, 2);
}

/// A wake the engine could not be told of is told at the next look, and once.
#[test]
fn a_wake_the_engine_could_not_be_told_of_is_told_again() {
    let callback = Arc::new(OnceLock::new());
    let mut waking = Waking::new(
        Box::new(Power(callback.clone(), None)),
        Arc::new(|| Ok(())),
        Box::new(|| 1000.0),
    );
    let settings = from_str(r#"{"ask_after_sleep_minutes":"m30"}"#).unwrap();
    waking.before(None, &settings, &|_| {}).unwrap();
    let mut engine = Engine {
        heard: Arc::new(|| {}),
        invalidations: 0,
        busy: 1,
    };
    (callback.get().unwrap())();
    let mut look = |engine: &mut Engine| waking.before(Some(engine), &settings, &|_| {}).is_ok();
    assert!(!look(&mut engine));
    assert!(look(&mut engine));
    assert!(look(&mut engine));
    assert_eq!(engine.invalidations, 1);
}

#[test]
fn sleep_before_first_engine_is_measured_from_the_first_look() {
    use std::sync::atomic::{AtomicU64, Ordering};
    struct Due(bool);
    impl Sleeper for Due {
        fn after_sleep(&mut self, since: f64, slept: f64, woke: f64) -> Res<()> {
            assert_eq!((since, slept), (1000., 3600.));
            self.0 = since < 2200. && woke >= 2200. && slept > 1800.;
            Ok(())
        }
    }
    let callback = Arc::new(OnceLock::new());
    let time = Arc::new(AtomicU64::new(1000));
    let clock = time.clone();
    let sample = time.clone();
    let counts: Counts = Arc::new(move || {
        let t = sample.load(Ordering::Relaxed) as f64;
        Some((t, if t > 4600. { t - 3600. } else { t }))
    });
    let mut waking = Waking::new(
        Box::new(Power(callback.clone(), Some(counts))),
        Arc::new(|| Ok(())),
        Box::new(move || clock.load(Ordering::Relaxed) as f64),
    );
    let settings = from_str(r#"{"ask_after_sleep_minutes":"m30"}"#).unwrap();
    waking.before(None, &settings, &|_| {}).unwrap();
    time.store(4601, Ordering::Relaxed);
    callback.get().unwrap()();
    waking.before(None, &settings, &|_| {}).unwrap();
    let mut due = Due(false);
    waking.before(Some(&mut due), &settings, &|_| {}).unwrap();
    assert!(due.0);
}
