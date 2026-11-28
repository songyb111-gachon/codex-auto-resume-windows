//! REVIEW-adv N1 (F2) and N3: a creating open of the advanced state whose `Paths.ensure()` meets an OSError, and the
//! courier's own addresses as `lan_addresses` finds them.

use std::path::Path;
use std::sync::{Arc, Mutex};

use car_adv::jsonx::object;
use car_adv::registry;
use car_adv::state::AdvancedState;
use car_machine::json::Value;

/// [home, the name of a file put where `ensure()` makes a folder, or null] -> {"written": v} or {"raised", "state",
/// "said"}.
pub fn ensure(home: &Path, blocked: &Value) -> Value {
    let _ = std::fs::create_dir_all(home);
    if let Value::Str(name) = blocked {
        let file = home.join(name.as_str().unwrap_or("x"));
        if let Some(parent) = file.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(file, b"");
    }
    let text = home.to_string_lossy().into_owned();
    let Ok(paths) = car_config::Paths::new(
        Some(&text),
        &text,
        &|_| None,
        car_config::Os::here(false, Arc::new(super::gil::Links)),
    ) else {
        return object([("raised", "ConfigError".into())]);
    };
    let state = AdvancedState::new(
        paths,
        Arc::new(registry::shipped(false).expect("the shipped registry")),
        Box::new(|| super::gil::NOW),
        Arc::new(super::gil::Counter(Mutex::new(0))),
    );
    let answer = state.set_global_hourly(
        &Value::from(5),
        &Value::from(0),
        &Value::from("dashboard"),
        &Value::Null,
    );
    state.close();
    match answer {
        Ok(found) => object([("written", found)]),
        Err(error) => object([
            ("raised", error.class().into()),
            ("state", Value::Bool(error.is_state())),
            ("said", error.message().as_str().into()),
        ]),
    }
}

/// `lan_addresses()`.
pub fn lan() -> Value {
    Value::Array(
        car_adv::courier::api::lan_addresses()
            .into_iter()
            .map(|address| Value::from(address.as_str()))
            .collect(),
    )
}
