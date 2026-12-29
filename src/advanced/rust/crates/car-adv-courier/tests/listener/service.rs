use super::*;
use crate::courier::main::Runtime;

struct Unused;

impl Runtime for Unused {
    fn state(&self) -> &car_adv_store::state::AdvancedState {
        unreachable!()
    }
    fn registry(&self) -> &car_adv_policy::registry::Registry {
        unreachable!()
    }
    fn paths(&self) -> &car_config::Paths {
        unreachable!()
    }
    fn clock(&self) -> f64 {
        unreachable!()
    }
    fn states(&self) -> Result<car_adv_policy::arming::States, ()> {
        unreachable!()
    }
    fn unreadable(&self) -> bool {
        unreachable!()
    }
    fn trip(&self, _: &str, _: car_adv_machine::vocabulary::OffReason) -> Result<bool, ()> {
        unreachable!()
    }
}

impl Layer for Unused {
    fn pending_rows(&self) -> Result<Vec<Value>, Failed> {
        unreachable!()
    }
    fn status_document(&self, _: f64) -> Result<Value, Failed> {
        unreachable!()
    }
    fn set_enabled(&self, _: bool) -> Result<Value, Failed> {
        unreachable!()
    }
    fn cancel_interruption(&self, _: &Value, _: &str) -> Result<Value, Failed> {
        unreachable!()
    }
    fn release_hold(&self, _: &Value, _: &Value, _: &str) -> Result<Value, Failed> {
        unreachable!()
    }
    fn watcher_running(&self) -> Option<bool> {
        unreachable!()
    }
}

pub(super) fn service() -> Service {
    Service {
        runtime: Arc::new(Unused),
        port: 0,
        lan: false,
        layer: Arc::new(Unused),
        backend: Arc::new(car_platform::credman::Memory::default()),
        clock: Arc::new(|| 0.0),
        page: Arc::new(|| Ok(b"page".to_vec())),
        replaced: None,
    }
}
