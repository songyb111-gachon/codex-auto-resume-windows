use super::*;
use car_watcher::waking::{Counts, Listener, PowerPort};

struct Power;
impl Listener for Power {
    fn start(&mut self) -> bool {
        true
    }
    fn stop(&mut self) {}
}
impl PowerPort for Power {
    fn counts(&self) -> Counts {
        let first = std::sync::atomic::AtomicBool::new(true);
        Arc::new(move || {
            Some(if first.swap(false, std::sync::atomic::Ordering::SeqCst) {
                (1000., 1000.)
            } else {
                (4601., 1001.)
            })
        })
    }
    fn listener(&self, _: Arc<dyn Fn() + Send + Sync>) -> Box<dyn Listener> {
        Box::new(Power)
    }
    fn keep_awake(&self, _: bool) -> bool {
        false
    }
    fn on_mains(&self) -> Option<bool> {
        None
    }
}
pub(super) fn waking() -> Waking {
    Waking::new(Box::new(Power), Arc::new(|| Ok(())), Box::new(|| 1000.))
}
impl Sleeper for Engine {
    fn after_sleep(&mut self, _: f64, slept: f64, _: f64) -> Res<()> {
        assert_eq!(self.trace.case, NoHome);
        assert_eq!(slept, 3600.);
        self.trace.add("after_sleep");
        Ok(())
    }
}

#[test]
fn a_busy_extra_home_does_not_hide_sleep_before_the_first_tick() {
    let trace = observe(NoHome, &[1000., 4601., 4661.]);
    assert!(trace.contains("lock_busy"), "{trace}");
    let tick = trace.find(" tick ").unwrap_or_else(|| panic!("{trace}"));
    assert!(trace[..tick].contains("after_sleep"), "{trace}");
}

pub(super) fn settings(m: &mut Map, dir: &Path) {
    let other = dir.join("extra");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("state_5.sqlite"), []).unwrap();
    m.insert("ask_after_sleep_minutes".into(), "m30".into());
    let entry = Map::from_iter([
        ("path".into(), other.to_string_lossy().as_ref().into()),
        ("alias".into(), "Other".into()),
    ]);
    m.insert(
        "codex_homes".into(),
        Value::Array(vec![Value::Object(entry)]),
    );
}
