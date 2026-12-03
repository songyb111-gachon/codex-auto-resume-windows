//! advserve's calls of seat covadv (tests/rustdiff/covadv.py): car-adv product functions no shipped test reaches
//! through the proxy, called here on the scenario's own scratch homes so the family can hold them to v0.6.26.
//! Call `covadv` with `method`:
//!
//! * `live_busy` - `engine::autoswitch::live_busy_with(paths, ok)`, the product's own `restart.busy(paths,
//!   usage_waiting_ok=ok)`: core's store of `home` and LocalSource on the Codex home in use (this process's
//!   CODEX_HOME: the scenario's scratch profile), now the wall clock's. Nothing but those two folders is read.

use car_machine::json::Value;

use crate::Fault;
use crate::wire::{field, text, word};

pub fn call(line: &Value) -> Result<Value, Fault> {
    let method = word(field(line, "method")).unwrap_or_default().to_owned();
    match method.as_str() {
        "live_busy" => {
            let paths = crate::paths_of(line)?;
            let ok = matches!(field(line, "ok"), Value::Bool(true));
            let found = car_adv::engine::autoswitch::live_busy_with(&paths, ok);
            Ok(Value::Array(found.into_iter().map(text).collect()))
        }
        other => Err(Fault::new("AttributeError", other)),
    }
}
