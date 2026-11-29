//! advserve's calls of seat proxy5f (proxy completion part 5): call `p5f`, `method` what is asked, `session` the
//! runtime it is of.
//!
//! `code.hook` - a hook of a shipped capability's code a test calls on the code itself (`code.gate("usage", record,
//! {})` of `runtime._code_of(definition)`, test_advanced_reset_message): car-adv's code of that capability, made once by
//! the runtime as it makes it for the plug, asked at that hook with the test's arguments - its answer said as
//! ops_proxy4a's hooks say one (DEFER, an answer word, a value), its raise by class.
//!
//! `watchlog.view` / `watchlog.exported` - `watchlog.view(runtime, capability)` and `watchlog.exported(runtime)` a test
//! calls by name (test_advanced_watched_setup): car-adv's `watchlog::view_with` / `exported_with` over the runtime's
//! state, its faults consulted as `surfaces` consults them, the runtime's clock.

use car_machine::json::Value;

use crate::wire::{field, word};
use crate::{Fault, Kind, list, session};

fn arg(args: &[Value], at: usize) -> Value {
    args.get(at).cloned().unwrap_or(Value::Null)
}

/// The hooks a test may call on a shipped code (advproxy `proxy5f_codes.HOOKS` names which, by capability).
const HOOKS: [&str; 3] = ["gate", "schedule", "admission"];

pub fn call(line: &Value) -> Result<Value, Fault> {
    let method = word(field(line, "method")).unwrap_or_default().to_owned();
    let args = list(field(line, "args"));
    match method.as_str() {
        "code.hook" => {
            let session = session(line)?;
            let Kind::Runtime(shared) = &session.kind else {
                return Err(Fault::class("TypeError"));
            };
            let capability = word(&arg(&args, 0)).unwrap_or_default().to_owned();
            let hook = word(&arg(&args, 1)).unwrap_or_default().to_owned();
            if !HOOKS.contains(&hook.as_str()) {
                return Err(Fault::new("AttributeError", &hook));
            }
            let arguments = list(&arg(&args, 2));
            let shared = shared.clone();
            shared.enter(|runtime| {
                let cell = runtime
                    .code(&capability)
                    .map_err(|raised| Fault::class(&raised.class))?;
                let mut code = cell.borrow_mut();
                crate::ops_proxy4a::hook(&mut **code, &hook, &arguments)
            })
        }
        "watchlog.view" | "watchlog.exported" => {
            let session = session(line)?;
            let Kind::Runtime(shared) = &session.kind else {
                return Err(Fault::class("TypeError"));
            };
            let shared = shared.clone();
            shared.enter(|runtime| {
                let now = runtime.now();
                let found = if method == "watchlog.view" {
                    car_adv::watchlog::view_with(
                        &runtime.state,
                        Some(&runtime.faults),
                        &arg(&args, 0),
                        now,
                    )
                    .map(Value::Object)
                } else {
                    car_adv::watchlog::exported_with(&runtime.state, Some(&runtime.faults), now)
                        .map(|rows| Value::Array(rows.into_iter().map(Value::Object).collect()))
                };
                found.map_err(|error| Fault::class(error.class()))
            })
        }
        other => Err(Fault::new("AttributeError", other)),
    }
}
