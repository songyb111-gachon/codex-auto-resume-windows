use super::{AdvancedState, Move, Occurrence, Tokens};
use car_adv_policy::cloud::{ID, Scope};
use car_machine::json::Value;

use std::{path::PathBuf, sync::Arc};
pub const AT: i64 = 1_800_000_000;
pub const THREAD: &str = "11111111-1111-4111-8111-111111111111";
#[derive(Debug)]
pub struct Home(pub PathBuf);
impl Drop for Home {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}
#[derive(Debug)]
struct Fixed;
impl Tokens for Fixed {
    fn hex(&self, n: usize) -> String {
        "0".repeat(2 * n)
    }
}
impl car_config::Links for Fixed {
    fn is_symlink(&self, _: &std::path::Path) -> bool {
        false
    }
}
impl Home {
    pub fn new(label: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("car-cloud-{label}-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        Self(dir)
    }
    pub fn open(&self) -> AdvancedState {
        self.with_registry(car_adv_policy::registry::product(false).unwrap())
    }
    pub fn offered(&self) -> AdvancedState {
        self.with_registry(
            car_adv_policy::registry::Registry::new(vec![car_adv_policy::cloud::definition()])
                .unwrap(),
        )
    }
    fn with_registry(&self, registry: car_adv_policy::registry::Registry) -> AdvancedState {
        let path = self.0.to_str().unwrap();
        let paths = car_config::Paths::new(
            Some(path),
            path,
            &|_| None,
            car_config::Os::here(false, Arc::new(Fixed)),
        )
        .unwrap();
        AdvancedState::new(
            paths,
            Arc::new(registry),
            Box::new(|| AT as f64),
            Arc::new(Fixed),
        )
    }
}
pub fn occurrence(scope: &Scope) -> Occurrence<'_> {
    Occurrence {
        scope,
        thread: THREAD,
        turn: "turn-42",
        failed_at: AT - 30,
        blocked_at: AT - 40,
        reset_at: Some(AT + 30),
    }
}
pub fn scope() -> Scope {
    Scope::new("viewer", "workspace").unwrap()
}
pub fn arm(state: &AdvancedState) {
    assert!(
        state
            .move_capability(
                &Value::lit(ID),
                &Value::lit("armed"),
                &Move {
                    actor: Value::lit("dashboard"),
                    revision: 1.into(),
                    at: (AT - 60).into(),
                    ..Default::default()
                }
            )
            .unwrap()
            .0
    );
}
