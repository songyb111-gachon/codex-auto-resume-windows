//! advserve's calls of seat proxy5a (the engine families, completion part 5), forwarded by advproxy's `proxy5a_*.py`.
//! Call `p5a` with `method`:
//!
//! * `tokens.file_key` / `tokens.rollouts` / `tokens.unchanged` / `tokens.read` - car-adv's `codex::tokens` over the
//!   test's own Codex home (`proxy5a_tokens.py`); `read`'s local clock is the test's `local`, asked back
//!   (`{"ask": "local", "seconds"}`: the struct_time's year, month, day, hour, minute, second, weekday), and the
//!   module's FILE_BYTES as the test has it patched is the cap of that one read (`tokens::set_file_bytes`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use car_adv::capabilities::{Code, Said};
use car_adv::codex::tokens;
use car_adv::engine::usage::UsageMeter;
use car_codex::system::PolicyOs;
use car_machine::json::{Int, Map, Value};
use car_machine::localclock::{LocalClock, Tm};
use car_policy::plug::{Errand, View};

use crate::proxied::int;
use crate::wire::{self, field, text, word};
use crate::{Fault, list};

fn arg(args: &[Value], at: usize) -> Value {
    args.get(at).cloned().unwrap_or(Value::Null)
}

fn whole(value: &Value) -> Result<i64, Fault> {
    match value {
        Value::Int(number) => number.as_i64().ok_or_else(|| Fault::class("OverflowError")),
        Value::Bool(flag) => Ok(i64::from(*flag)),
        _ => Err(Fault::class("TypeError")),
    }
}

fn number(value: &Value) -> Result<f64, Fault> {
    match value {
        Value::Int(number) => number
            .as_i64()
            .map(|each| each as f64)
            .ok_or_else(|| Fault::class("OverflowError")),
        Value::Float(each) => Ok(*each),
        Value::Bool(flag) => Ok(f64::from(u8::from(*flag))),
        _ => Err(Fault::class("TypeError")),
    }
}

fn string(value: &Value) -> Result<String, Fault> {
    word(value)
        .map(str::to_owned)
        .ok_or_else(|| Fault::class("TypeError"))
}

fn big(value: i128) -> Result<Value, Fault> {
    Int::parse(&value.to_string())
        .map(Value::Int)
        .ok_or_else(|| Fault::class("OverflowError"))
}

fn one(name: &str, value: Value) -> Value {
    let mut map = Map::new();
    map.insert(name.into(), value);
    Value::Object(map)
}

fn optional(value: &Option<String>) -> Value {
    value.as_deref().map_or(Value::Null, text)
}

/// The session of the call (the forwarder's `_Asked`): what `local` is asked of.
fn session_of(line: &Value) -> i64 {
    match field(line, "session") {
        Value::Int(number) => number.as_i64().unwrap_or(0),
        _ => 0,
    }
}

pub fn call(line: &Value) -> Result<Value, Fault> {
    let method = word(field(line, "method")).unwrap_or_default();
    let args = list(field(line, "args"));
    match method.split_once('.') {
        Some(("tokens", name)) => tokens_call(name, &args, line),
        Some(("meter", name)) => meter_call(name, line),
        Some(("inuse", name)) => inuse_call(name, &args),
        _ => Err(Fault::new("AttributeError", "advproxy: no such p5a method")),
    }
}

// ------------------------------------------------------------------ codex.tokens

fn rollout_of(value: &Value) -> Result<tokens::Rollout, Fault> {
    let parts = list(value);
    let at = |index: usize| parts.get(index).cloned().unwrap_or(Value::Null);
    let changed_ns = match at(4) {
        Value::Int(number) => number
            .to_string()
            .parse::<i128>()
            .map_err(|_| Fault::class("OverflowError"))?,
        _ => return Err(Fault::class("TypeError")),
    };
    Ok(tokens::Rollout {
        home: string(&at(0))?,
        path: string(&at(1))?,
        key: string(&at(2))?,
        size: whole(&at(3))?,
        changed_ns,
    })
}

fn rollout_out(rollout: &tokens::Rollout) -> Result<Value, Fault> {
    Ok(Value::Array(vec![
        text(&rollout.home),
        text(&rollout.path),
        text(&rollout.key),
        Value::from(rollout.size),
        big(rollout.changed_ns)?,
    ]))
}

fn known_of(value: &Value) -> Option<&Map> {
    match value {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

fn leak(class: &str) -> &'static str {
    Box::leak(class.to_owned().into_boxed_str())
}

/// The test's `local(seconds)`, asked back: its struct_time's fields, or what it raised.
struct AskedClock {
    session: i64,
}

impl LocalClock for AskedClock {
    fn localtime(&self, seconds: f64) -> car_machine::pyval::Py<Tm> {
        let found = wire::ask(
            "local",
            vec![
                ("session", int(self.session)),
                ("seconds", Value::Float(seconds)),
            ],
        )
        .map_err(|raised| leak(&raised.class))?;
        let parts = list(&found);
        let at = |index: usize| match parts.get(index) {
            Some(Value::Int(number)) => number.as_i64().ok_or("OverflowError"),
            _ => Err("TypeError"),
        };
        Ok(Tm {
            year: at(0)?,
            mon: at(1)?,
            mday: at(2)?,
            hour: at(3)?,
            min: at(4)?,
            sec: at(5)?,
            wday: at(6)?,
        })
    }

    fn mktime(
        &self,
        _year: i64,
        _mon: i64,
        _mday: i64,
        _hour: i64,
        _min: i64,
        _sec: i64,
    ) -> car_machine::pyval::Py<f64> {
        // `read` reads the local day only; the test's `local` is `time.gmtime`-shaped and has no mktime
        Err("AttributeError")
    }
}

/// Resets the patched FILE_BYTES when the one read it was set for ends, however it ends.
struct FileBytes;

impl Drop for FileBytes {
    fn drop(&mut self) {
        tokens::set_file_bytes(None);
    }
}

fn tokens_call(name: &str, args: &[Value], line: &Value) -> Result<Value, Fault> {
    let os = PolicyOs;
    match name {
        "file_key" => tokens::file_key(&os, &string(&arg(args, 0))?)
            .map(|key| text(&key))
            .map_err(|_| Fault::class("OSError")),
        "rollouts" => {
            let homes = list(&arg(args, 0))
                .iter()
                .map(string)
                .collect::<Result<Vec<_>, _>>()?;
            let found =
                tokens::rollouts(&os, &homes, number(&arg(args, 1))?, whole(&arg(args, 2))?)
                    .map_err(Fault::class)?;
            Ok(Value::Array(
                found
                    .iter()
                    .map(rollout_out)
                    .collect::<Result<Vec<_>, _>>()?,
            ))
        }
        "unchanged" => tokens::unchanged(&rollout_of(&arg(args, 0))?, known_of(&arg(args, 1)))
            .map(Value::Bool)
            .map_err(Fault::class),
        "read" => {
            let _reset = FileBytes;
            tokens::set_file_bytes(match field(line, "file_bytes") {
                Value::Null => None,
                patched => Some(whole(patched)?),
            });
            let clock = AskedClock {
                session: session_of(line),
            };
            let done = tokens::read(
                &rollout_of(&arg(args, 0))?,
                known_of(&arg(args, 1)),
                whole(&arg(args, 2))?,
                &clock,
            )
            .map_err(Fault::class)?;
            let days = done
                .days
                .iter()
                .map(|(day, numbers)| {
                    Value::Array(vec![
                        text(day),
                        Value::Array(numbers.iter().map(|each| Value::from(*each)).collect()),
                    ])
                })
                .collect();
            Ok(Value::Array(vec![
                text(&done.key),
                optional(&done.thread_id),
                Value::from(done.size),
                Value::from(done.offset),
                big(done.changed_ns)?,
                Value::Array(days),
                optional(&done.project_key),
                text(done.outcome),
                Value::from(done.consumed),
            ]))
        }
        _ => Err(Fault::new(
            "AttributeError",
            "advproxy: no such tokens method",
        )),
    }
}

// ------------------------------------------------------------------ engine.usage's UsageMeter, a test's own

thread_local! {
    static METERS: RefCell<HashMap<i64, UsageMeter>> = RefCell::new(HashMap::new());
    static ERRANDS: RefCell<HashMap<i64, Box<dyn Errand>>> = RefCell::new(HashMap::new());
}

/// The view a test hands a tick (`meter.tick(None)`): nothing of core's - each read raises, as on None.
struct NoView;

impl View for NoView {}

/// A home no state is made in: a folder under this program's own file, which cannot be created.
fn nowhere() -> String {
    std::env::current_exe()
        .unwrap_or_else(|_| std::path::PathBuf::from("advserve.exe"))
        .join("meter")
        .to_string_lossy()
        .into_owned()
}

fn with_meter<R>(session: i64, act: impl FnOnce(&mut UsageMeter) -> R) -> Result<R, Fault> {
    METERS.with(|meters| {
        meters
            .borrow_mut()
            .get_mut(&session)
            .map(act)
            .ok_or_else(|| Fault::new("RuntimeError", "advproxy: no such meter"))
    })
}

/// The forwarder of `session` is gone (the pipe's `close`).
pub fn forget(session: i64) {
    let gone = METERS.with(|meters| meters.borrow_mut().remove(&session));
    drop(gone);
}

fn meter_call(name: &str, line: &Value) -> Result<Value, Fault> {
    let session = session_of(line);
    match name {
        // `UsageMeter(paths, session=..., app_running=...)`: car-adv's, its world asked of the forwarder (worlds.rs
        // usage_world: the backend, the session, the Codex home), its `app_running` the test's where it handed one
        "new" => {
            let home = word(field(line, "home"))
                .map(str::to_owned)
                .unwrap_or_else(nowhere);
            let paths = crate::ops_proxy4a::paths_for(&home)?;
            let meter = UsageMeter::new(
                paths,
                crate::worlds::usage_world(session, "usage_meter", "locales"),
            );
            if matches!(field(line, "app_running"), Value::Bool(true)) {
                let asked = session;
                meter.set_app_running(Some(Arc::new(move || {
                    match wire::ask(
                        "world",
                        vec![
                            ("session", int(asked)),
                            ("capability", text("usage_meter")),
                            ("seam", text("app_running")),
                            ("args", Value::Array(Vec::new())),
                        ],
                    ) {
                        Ok(Value::Bool(found)) => Some(found),
                        _ => None,
                    }
                })));
            }
            METERS.with(|meters| meters.borrow_mut().insert(session, meter));
            Ok(Value::Null)
        }
        // `bind(scoped)`: every read of the test's own Scoped asked back by name (car-adv state::standin)
        "bind" => {
            let binding = crate::ops_proxy4a::standin_binding(session, "usage_meter")?;
            with_meter(session, |meter| meter.bind(binding))?;
            Ok(Value::Null)
        }
        "look" => {
            with_meter(session, |meter| meter.look())?.map_err(|raised| Fault::class(&raised.class))
        }
        "running" => with_meter(session, |meter| Value::Bool(meter.running_now())),
        // P8: DEFER, or the errand (kept here by number; `errand.run` runs it)
        "tick" => match with_meter(session, |meter| meter.tick(&NoView))? {
            Ok(Said::Defer) => Ok(one("defer", Value::Bool(true))),
            Ok(Said::Errand(errand)) => {
                let number = ERRANDS.with(|errands| {
                    let mut errands = errands.borrow_mut();
                    let number = errands.len() as i64 + 1;
                    errands.insert(number, errand);
                    number
                });
                Ok(one("errand", Value::from(number)))
            }
            Ok(_) => Err(Fault::new(
                "TypeError",
                "advproxy: the meter answered neither",
            )),
            Err(raised) => Err(Fault::class(&raised.class)),
        },
        "run" => {
            let number = match field(line, "errand") {
                Value::Int(number) => number.as_i64().unwrap_or(0),
                _ => 0,
            };
            let errand = ERRANDS.with(|errands| errands.borrow_mut().remove(&number));
            let Some(errand) = errand else {
                return Err(Fault::new("RuntimeError", "advproxy: no such errand"));
            };
            let mut guards = |body: &mut dyn FnMut(bool) -> Value| Ok(body(true));
            errand
                .run(&NoView, &mut guards)
                .map_err(|_| Fault::class("Exception"))
        }
        _ => Err(Fault::new(
            "AttributeError",
            "advproxy: no such meter method",
        )),
    }
}

// ------------------------------------------------------------------ codex.inuse's saw and elsewhere, car-adv's registry

struct Seen {
    exe: Option<String>,
    elsewhere: Vec<String>,
}

impl car_adv::codex::inuse::Looked for Seen {
    fn codex_exe(&self) -> Option<String> {
        self.exe.clone()
    }
    fn served_elsewhere(&self) -> Vec<String> {
        self.elsewhere.clone()
    }
}

fn inuse_call(name: &str, args: &[Value]) -> Result<Value, Fault> {
    match name {
        "elsewhere" => Ok(Value::Array(
            car_adv::codex::inuse::elsewhere(word(&arg(args, 0)))
                .into_iter()
                .map(|each| text(&each))
                .collect(),
        )),
        // `saw(paths, backend)`: the backend's codex_exe and served_elsewhere as the test's object has them
        "saw" => {
            let looked = Seen {
                exe: word(&arg(args, 1)).map(str::to_owned),
                elsewhere: list(&arg(args, 2))
                    .iter()
                    .filter_map(|each| word(each).map(str::to_owned))
                    .collect(),
            };
            car_adv::codex::inuse::saw(word(&arg(args, 0)), &looked);
            Ok(Value::Null)
        }
        _ => Err(Fault::new(
            "AttributeError",
            "advproxy: no such inuse method",
        )),
    }
}
