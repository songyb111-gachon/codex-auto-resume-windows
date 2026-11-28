//! Seat proxy4a: a shipped capability's code a test made itself (`CapacityRetry(None)`, `EarlyReset(None)`), car-adv's,
//! one per forwarder (advproxy `proxy4a_codes.py`), by the forwarder's session: `{"call": "proxy4a", "method": "new" |
//! "bind" | "hook" | "attr"}`.
//!
//! `bind(scoped)` takes whatever the test hands: every read the code makes of its `Scoped` is asked of that object by
//! name (car-adv `state::standin`, over a state that is never opened) - a `Scoped` of the test's own class answers it
//! itself, the test's `state.scoped(...)` (advproxy `MadeScoped`) as car-adv's own Scoped over that state. Each hook is the
//! code's own (`admission`, `gate`, `schedule`, `rule_for`, `taken`); what it answers goes back as a runtime's hook
//! answer does. Only codes whose hooks are pure rules over their scope are made here: none of them reaches a file, a
//! process or Codex (refused.rs names them all BARE).

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use car_adv::capabilities::{Binding, Code, Raised, Said};
use car_adv::engine::earlyreset::EarlyReset;
use car_adv::engine::{admitted, capacity, oncemore};
use car_adv::registry::Registry;
use car_adv::state::AdvancedState;
use car_adv::state::scoped::Scoped;
use car_adv::state::standin::{self, StandIn};
use car_config::Paths;
use car_machine::json::Value;
use car_policy::plug::Point;

use crate::proxied::int;
use crate::wire::{self, field, text, word};
use crate::{Fault, integer, list, object};

/// The codes a test may make itself here: each `make` read, its hooks pure rules over its scope.
pub const MADE: &[&str] = &[
    "capacity_retry",
    "structured_rules",
    "unknown_failure_budget",
    "codex_gave_up",
    "sign_in_retry",
    "once_more_when_unsure",
    "early_reset",
];

enum Made {
    Early(Box<EarlyReset>),
    Code(Box<dyn Code>),
}

impl Made {
    fn code(&mut self) -> &mut dyn Code {
        match self {
            Made::Early(code) => code.as_mut(),
            Made::Code(code) => code.as_mut(),
        }
    }
}

thread_local! {
    static CODES: RefCell<HashMap<i64, Made>> = RefCell::new(HashMap::new());
}

/// The forwarder of `session` is gone (the pipe's `close`).
pub fn forget(session: i64) {
    let gone = CODES.with(|codes| codes.borrow_mut().remove(&session));
    drop(gone);
}

fn paths_for(home: &str) -> Result<Paths, Fault> {
    car_config::Paths::new(
        Some(home),
        home,
        &|_| None,
        car_config::Os::here(false, Arc::new(crate::Links)),
    )
    .map_err(Fault::class)
}

/// A home no state can ever be made in: a folder under this program's own file, which cannot be created.
fn nowhere() -> String {
    std::env::current_exe()
        .unwrap_or_else(|_| PathBuf::from("advserve.exe"))
        .join("standin")
        .to_string_lossy()
        .into_owned()
}

fn make(capability: &str, paths: &Paths) -> Result<Made, Fault> {
    let made = match capability {
        "early_reset" => return Ok(Made::Early(Box::new(EarlyReset::new(paths.clone())))),
        "capacity_retry" => capacity::make(paths),
        "structured_rules" => admitted::make_structured_rules(paths),
        "unknown_failure_budget" => admitted::make_unknown_failure_budget(paths),
        "codex_gave_up" => admitted::make_codex_gave_up(paths),
        "sign_in_retry" => admitted::make_sign_in_retry(paths),
        "once_more_when_unsure" => oncemore::make(paths),
        _ => None,
    };
    made.map(Made::Code)
        .ok_or_else(|| Fault::new("TypeError", "advproxy: this code is not made here"))
}

// ------------------------------------------------------------------ the test's own Scoped

struct AskStandIn {
    session: i64,
}

impl StandIn for AskStandIn {
    fn call(&self, method: &str, args: Vec<Value>) -> car_adv::state::Result<Value> {
        wire::ask(
            "standin",
            vec![
                ("session", int(self.session)),
                ("method", text(method)),
                ("args", Value::Array(args)),
            ],
        )
        .map_err(|raised| standin::raised(&raised.class))
    }
}

fn standin_binding(session: i64, capability: &str) -> Result<Binding, Fault> {
    let asker = Arc::new(AskStandIn { session });
    let clock = asker.clone();
    let registry = Arc::new(Registry::new(Vec::new()).map_err(|_| Fault::class("RegistryError"))?);
    let mut state = AdvancedState::new(
        paths_for(&nowhere())?,
        registry,
        Box::new(move || {
            // `scoped.now()`: the test's object's answer, a number; anything else reads as no time at all
            match clock.call("now", Vec::new()) {
                Ok(Value::Int(whole)) => whole.as_i64().map_or(f64::NAN, |each| each as f64),
                Ok(Value::Float(each)) => each,
                _ => f64::NAN,
            }
        }),
        Arc::new(car_adv::credentials::SystemTokens),
    );
    state.standin = Some(asker);
    let state = Arc::new(state);
    let capability_value = text(capability);
    Ok(Binding::scope(
        capability,
        Arc::new(move |act: &mut dyn FnMut(&Scoped<'_>)| {
            act(&Scoped {
                state: &state,
                capability: capability_value.clone(),
                on: None,
                verdict: None,
                armed: None,
            });
            true
        }),
    ))
}

// ------------------------------------------------------------------ hooks

fn said(found: Said) -> Value {
    match found {
        Said::Defer => object([("defer", Value::Bool(true))]),
        Said::Word(word) => object([("word", text(word.as_str()))]),
        Said::Value(value) => object([("value", value)]),
        Said::Tuple(items) => object([("tuple", Value::Array(items))]),
        Said::Set(items) => object([("set", Value::Array(items))]),
        // none of the codes made here answers with core's backend or an object of its own
        _ => object([("value", Value::Null)]),
    }
}

fn raised(found: Raised) -> Fault {
    Fault::class(&found.class)
}

fn optional(found: Option<Result<Value, Raised>>) -> Result<Value, Fault> {
    match found {
        None => Err(Fault::class("AttributeError")),
        Some(Ok(value)) => Ok(object([("value", value)])),
        Some(Err(error)) => Err(raised(error)),
    }
}

fn nth(args: &[Value], index: usize) -> Value {
    args.get(index).cloned().unwrap_or(Value::Null)
}

fn hook(code: &mut dyn Code, name: &str, args: &[Value]) -> Result<Value, Fault> {
    match name {
        "admission" => code.admission(&nth(args, 0)).map(said).map_err(raised),
        "gate" => code
            .gate(&nth(args, 0), &nth(args, 1), &nth(args, 2))
            .map(said)
            .map_err(raised),
        "schedule" => code
            .schedule(&nth(args, 0), &nth(args, 1))
            .map(said)
            .map_err(raised),
        "rule_for" => optional(code.rule_for(&nth(args, 0), &nth(args, 1))),
        "not_taken" => optional(
            code.not_taken(&nth(args, 0))
                .map(|done| done.map(|()| Value::Null)),
        ),
        "taken" => {
            let point = word(&nth(args, 0))
                .and_then(Point::parse)
                .ok_or_else(|| Fault::class("ValueError"))?;
            let rest: Vec<Value> = args.iter().skip(2).cloned().collect();
            let rest: Vec<&Value> = rest.iter().collect();
            optional(code.taken(point, &nth(args, 1), &rest))
        }
        _ => Err(Fault::class("AttributeError")),
    }
}

fn number(value: Option<f64>) -> Value {
    value.map_or(Value::Null, Value::Float)
}

fn attribute(made: &Made, name: &str) -> Result<Value, Fault> {
    let Made::Early(code) = made else {
        return Err(Fault::class("AttributeError"));
    };
    Ok(match name {
        "probe_at" => number(code.probe_at),
        "reached" => Value::Bool(code.reached),
        "first_available_at" => number(code.first_available_at),
        "lifted_at" => number(code.lifted_at),
        "released" => object([("set", Value::Array(code.released.clone()))]),
        _ => return Err(Fault::class("AttributeError")),
    })
}

/// `{"call": "proxy4a", "session", "method", ...}`.
pub fn call(line: &Value) -> Result<Value, Fault> {
    let session = integer(field(line, "session"));
    let method = word(field(line, "method")).unwrap_or_default().to_owned();
    let capability = word(field(line, "capability"))
        .unwrap_or_default()
        .to_owned();
    match method.as_str() {
        "new" => {
            if !MADE.contains(&capability.as_str()) {
                return Err(Fault::new(
                    "TypeError",
                    "advproxy: this code is not made here",
                ));
            }
            let home = word(field(line, "home")).map_or_else(nowhere, str::to_owned);
            let made = make(&capability, &paths_for(&home)?)?;
            CODES.with(|codes| codes.borrow_mut().insert(session, made));
            Ok(Value::Null)
        }
        "bind" => {
            let binding = standin_binding(session, &capability)?;
            with_code(session, |made| match made.code().bind(binding) {
                Some(Ok(())) | None => Ok(Value::Null),
                Some(Err(error)) => Err(raised(error)),
            })
        }
        "hook" => {
            let name = word(field(line, "hook")).unwrap_or_default().to_owned();
            let args = list(field(line, "args"));
            with_code(session, |made| hook(made.code(), &name, &args))
        }
        "watch" => watch(session, line),
        // window_anchor's waiting thread, as the test's `begin` runs it (worlds_proxy4a.rs)
        "begun" => {
            crate::worlds_proxy4a::begun(integer(field(line, "number")));
            Ok(Value::Null)
        }
        "attr" => {
            let name = word(field(line, "name")).unwrap_or_default().to_owned();
            with_code(session, |made| attribute(made, &name))
        }
        _ => Err(Fault::class("AttributeError")),
    }
}

/// `act(code)` with the forwarder's code taken out while it runs (its scope asks the test back), then put back.
fn with_code(
    session: i64,
    act: impl FnOnce(&mut Made) -> Result<Value, Fault>,
) -> Result<Value, Fault> {
    let mut made = CODES
        .with(|codes| codes.borrow_mut().remove(&session))
        .ok_or_else(|| Fault::new("RuntimeError", "no such code"))?;
    let found = act(&mut made);
    CODES.with(|codes| codes.borrow_mut().insert(session, made));
    found
}

/// The pure module functions of this seat's families a test calls by name (advproxy `proxy4a_codes.py`): `{"call":
/// "op", "op": "proxy4a.<name>"}`.
pub fn op(op: &str, args: &[Value]) -> Result<Value, Fault> {
    match op {
        // `admitted.matching(rules, code, status)`: the lowest-numbered rule that names the code and holds the status
        "proxy4a.admitted.matching" => {
            let rules = match nth(args, 0) {
                Value::Array(items) => items
                    .into_iter()
                    .map(|item| match item {
                        Value::Object(map) => Ok(map),
                        _ => Err(Fault::class("TypeError")),
                    })
                    .collect::<Result<Vec<_>, Fault>>()?,
                _ => return Err(Fault::class("TypeError")),
            };
            admitted::matching(&rules, &nth(args, 1), &nth(args, 2))
                .map(|found| found.map_or(Value::Null, Value::Object))
                .map_err(raised)
        }
        op if op.starts_with("proxy4a.anchor.") => anchor_op(&op["proxy4a.anchor.".len()..], args),
        op if op.starts_with("proxy4a.resetwatch.") => {
            resetwatch_op(&op["proxy4a.resetwatch.".len()..], args)
        }
        // `resetmessage.handed(rule)`: what core is handed of one message, or None
        "proxy4a.resetmessage.handed" => match nth(args, 0) {
            Value::Object(rule) => {
                Ok(car_adv::engine::resetmessage::handed(&rule).unwrap_or(Value::Null))
            }
            _ => Err(Fault::class("TypeError")),
        },
        // `chat.paused_by_stop(row, stops)`
        "proxy4a.chat.paused_by_stop" => Ok(Value::Bool(car_adv::engine::chat::paused_by_stop(
            &nth(args, 0),
            &list(&nth(args, 1)),
        ))),
        // `protocol.methods_for(measurement)`: `Measurement(measurement)` raises ValueError for what is none
        "proxy4a.protocol.methods_for" => {
            let measurement = word(&nth(args, 0))
                .and_then(car_adv::vocabulary::Measurement::parse)
                .ok_or_else(|| Fault::class("ValueError"))?;
            Ok(methods(car_adv::codex::protocol::methods_for(measurement)))
        }
        // `protocol.methods_for_capability(capability)`: a capability with no row may call nothing; `.get` of what
        // cannot be hashed raises TypeError
        "proxy4a.protocol.methods_for_capability" => match nth(args, 0) {
            Value::Array(_) | Value::Object(_) => Err(Fault::class("TypeError")),
            Value::Str(capability) => {
                Ok(methods(car_adv::codex::protocol::methods_for_capability(
                    capability.as_str().unwrap_or_default(),
                )))
            }
            _ => Ok(methods(car_adv::codex::protocol::methods_for_capability(
                "",
            ))),
        },
        _ => Err(Fault::class("UnknownOp")),
    }
}

fn whole_or_none(found: Option<i64>) -> Value {
    found.map_or(Value::Null, |each| Value::Int(each.into()))
}

/// A number as the reference's arithmetic takes it; TypeError for anything else.
fn time_of(value: &Value) -> Result<f64, Fault> {
    match value {
        Value::Int(whole) => Ok(whole.as_i64().map_or(f64::INFINITY, |each| each as f64)),
        Value::Float(each) => Ok(*each),
        Value::Bool(flag) => Ok(f64::from(u8::from(*flag))),
        _ => Err(Fault::class("TypeError")),
    }
}

/// `engine/anchor.py`'s pure functions (car-adv `engine::anchor`).
fn anchor_op(name: &str, args: &[Value]) -> Result<Value, Fault> {
    use car_adv::engine::anchor;
    Ok(match name {
        "encode_time" => whole_or_none(anchor::encode_time(&nth(args, 0), &nth(args, 1))),
        "decode_time" => whole_or_none(anchor::decode_time(&nth(args, 0))),
        "clock_text" => text(&anchor::clock_text(&nth(args, 0))),
        "after_reset_on" => Value::Bool(anchor::after_reset_on(&nth(args, 0))),
        "reset_due" => whole_or_none(
            anchor::reset_due(
                &nth(args, 0),
                time_of(&nth(args, 1))?,
                &nth(args, 2),
                &nth(args, 3),
            )
            .map_err(Fault::class)?,
        ),
        "judge" => text(anchor::judge(&nth(args, 0), &nth(args, 1)).map_err(Fault::class)?),
        "signed_in" => anchor::signed_in(&nth(args, 0)).map_or(Value::Null, Value::Bool),
        "tokens_of" => {
            let printed = match nth(args, 0) {
                // bytes cross as their numbers: decoded as the reference's `decode("utf-8", "replace")`
                Value::Array(items) => {
                    let bytes: Vec<u8> = items.iter().map(|each| integer(each) as u8).collect();
                    String::from_utf8_lossy(&bytes).into_owned()
                }
                // `str(printed or "")`
                other if !car_machine::pyval::truthy(&other) => String::new(),
                other => car_machine::pytext::py_str(&other),
            };
            let [input, cached, output] = anchor::tokens_of(&printed);
            object([
                ("input", whole_or_none(input)),
                ("cached", whole_or_none(cached)),
                ("output", whole_or_none(output)),
            ])
        }
        "midnight" => Value::Int(
            anchor::midnight(time_of(&nth(args, 0))?, &car_platform::localclock::Crt)
                .map_err(Fault::class)?
                .into(),
        ),
        _ => return Err(Fault::class("UnknownOp")),
    })
}

fn methods(found: std::collections::BTreeSet<&'static str>) -> Value {
    Value::Array(found.into_iter().map(text).collect())
}

// ------------------------------------------------------------------ engine/resetwatch.py: the pure steps and Watch

fn row_arg(value: &Value) -> Result<car_adv::engine::resetwatch::Row, Fault> {
    match value {
        Value::Object(map) => Ok(map.clone()),
        _ => Err(Fault::class("TypeError")),
    }
}

fn family_arg(value: &Value) -> Result<car_adv::engine::resetwatch::Family, Fault> {
    match value {
        Value::Array(both) if both.len() == 2 => Ok((both[0].clone(), both[1].clone())),
        _ => Err(Fault::class("TypeError")),
    }
}

/// `{family: value}` as the pipe carries a dict whose keys are tuples.
fn by_family(rows: Vec<(car_adv::engine::resetwatch::Family, Value)>) -> Value {
    let pairs = rows
        .into_iter()
        .map(|((bucket, minutes), value)| {
            Value::Array(vec![Value::Array(vec![bucket, minutes]), value])
        })
        .collect();
    object([("__pairs__", Value::Array(pairs))])
}

fn words_of(found: Vec<&'static str>) -> Value {
    Value::Array(found.into_iter().map(text).collect())
}

/// `engine/resetwatch.py`'s module functions (car-adv `engine::resetwatch`).
pub fn resetwatch_op(name: &str, args: &[Value]) -> Result<Value, Fault> {
    use car_adv::engine::resetwatch;
    Ok(match name {
        "blank" => Value::Object(resetwatch::blank(&nth(args, 0), &nth(args, 1))),
        "by_time" => {
            let (row, reset) =
                resetwatch::by_time(&row_arg(&nth(args, 0))?, &nth(args, 1)).map_err(raised)?;
            Value::Array(vec![Value::Object(row), Value::Bool(reset)])
        }
        "closed" => Value::Object(
            resetwatch::closed(&row_arg(&nth(args, 0))?, &nth(args, 1)).map_err(raised)?,
        ),
        "advance" => {
            let window = nth(args, 1);
            let window = (!matches!(window, Value::Null)).then_some(&window);
            let early = !matches!(nth(args, 3), Value::Bool(false));
            let (row, events) =
                resetwatch::advance(&row_arg(&nth(args, 0))?, window, &nth(args, 2), early)
                    .map_err(raised)?;
            Value::Array(vec![Value::Object(row), words_of(events)])
        }
        "family_window" => resetwatch::family_window(&nth(args, 0), &family_arg(&nth(args, 1))?)
            .map_err(raised)?
            .unwrap_or(Value::Null),
        "count" => resetwatch::count(&row_arg(&nth(args, 0))?, &row_arg(&nth(args, 1))?),
        "due" => {
            let row = match nth(args, 1) {
                Value::Null => None,
                other => Some(row_arg(&other)?),
            };
            Value::Bool(resetwatch::due(&row_arg(&nth(args, 0))?, row.as_ref()).map_err(raised)?)
        }
        _ => return Err(Fault::class("UnknownOp")),
    })
}

/// `Watch(state, clock, reader=, early=, light=, keep_credits=)` of the test's own, over the state session it names:
/// `{"call": "proxy4a", "method": "watch", "op": "step" | "by_time" | "own_reset", "state", ...}`. The watch writes
/// as the reference's does, whatever capability stands: its view of the state is a reset action's, on. Its reader and
/// the view a step is handed are the forwarder's, asked back (`reader`, `view`).
fn watch(session: i64, line: &Value) -> Result<Value, Fault> {
    use car_adv::engine::resetwatch::{Resets, Watch};
    use car_adv::engine::usage::Bound;
    let state_session = integer(field(line, "state"));
    let bound = Bound::new(Arc::new(move |act: &mut dyn FnMut(&Scoped<'_>)| {
        let Some(held) =
            crate::SESSIONS.with(|sessions| sessions.borrow().get(&state_session).cloned())
        else {
            return false;
        };
        let on = || true;
        let mut run = |state: &AdvancedState| {
            act(&Scoped {
                state,
                capability: text(car_adv::engine::credits::CAPABILITY),
                on: Some(&on),
                verdict: None,
                armed: None,
            });
        };
        match &held.kind {
            crate::Kind::State(state) => run(state),
            crate::Kind::Runtime(shared) => {
                let shared = shared.clone();
                shared.enter(|runtime| run(&runtime.state));
            }
        }
        true
    }));
    let resets = Resets { bound };
    let mut ask_reader = |params: &Value| -> Result<Value, Raised> {
        wire::ask(
            "reader",
            vec![("session", int(session)), ("params", params.clone())],
        )
    };
    let has_reader = matches!(field(line, "reader"), Value::Bool(true));
    let mut watch = Watch {
        resets: &resets,
        reader: if has_reader {
            Some(&mut ask_reader)
        } else {
            None
        },
        early: !matches!(field(line, "early"), Value::Bool(false)),
        light: matches!(field(line, "light"), Value::Bool(true)),
        keep_credits: matches!(field(line, "keep_credits"), Value::Bool(true)),
    };
    match word(field(line, "op")).unwrap_or_default() {
        "step" => {
            let view = match field(line, "view") {
                Value::Null => None,
                id => Some(crate::proxied::ProxyView {
                    session,
                    id: id.clone(),
                }),
            };
            let fresh = matches!(field(line, "fresh"), Value::Bool(true));
            let looked = watch
                .step(
                    view.as_ref()
                        .map(|each| each as &dyn car_policy::plug::View),
                    fresh,
                )
                .map_err(raised)?;
            Ok(object([
                (
                    "rows",
                    by_family(
                        looked
                            .rows
                            .into_iter()
                            .map(|(family, row)| (family, Value::Object(row)))
                            .collect(),
                    ),
                ),
                (
                    "events",
                    by_family(
                        looked
                            .events
                            .into_iter()
                            .map(|(family, found)| (family, words_of(found)))
                            .collect(),
                    ),
                ),
                ("reading", looked.reading.unwrap_or(Value::Null)),
            ]))
        }
        "by_time" => Ok(by_family(
            watch
                .by_time()
                .map_err(raised)?
                .into_iter()
                .map(|(family, row)| (family, Value::Object(row)))
                .collect(),
        )),
        "own_reset" => {
            watch
                .own_reset(&family_arg(field(line, "family"))?, field(line, "now"))
                .map_err(raised)?;
            Ok(Value::Null)
        }
        _ => Err(Fault::class("AttributeError")),
    }
}
