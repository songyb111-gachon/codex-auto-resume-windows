//! Reproducers for REVIEW-CORE.md. No live listener, power request, or installed state.

use std::sync::{Arc, OnceLock};

use car_machine::json::from_str;
use car_watcher::fail::Res;
use car_watcher::waking::{Listener, PowerPort, Sleeper, Waking};

type Heard = Arc<dyn Fn() + Send + Sync>;
struct Power(Arc<OnceLock<Heard>>);
struct Listening;

impl Listener for Listening {
    fn start(&mut self) -> bool {
        true
    }
    fn stop(&mut self) {}
}

impl PowerPort for Power {
    fn awake_seconds(&self) -> Option<f64> {
        None // No second source of wake information.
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
}

impl Sleeper for Engine {
    fn after_sleep(&mut self, _: f64, _: f64) -> Res<()> {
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
#[ignore = "correctness review: CORE-1"]
fn resume_during_after_sleep_reaches_the_next_tick() {
    let callback = Arc::new(OnceLock::new());
    let mut waking = Waking::new(
        Box::new(Power(callback.clone())),
        Arc::new(|| Ok(())),
        Box::new(|| 1000.0),
    );
    let settings = from_str(r#"{"ask_after_sleep_minutes":"m30"}"#).unwrap();
    waking.before(None, &settings, &|_| {}).unwrap();
    let mut engine = Engine {
        heard: callback.get().unwrap().clone(),
        invalidations: 0,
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
