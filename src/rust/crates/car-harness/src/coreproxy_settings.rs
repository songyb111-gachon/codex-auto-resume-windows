//! The core proxy's settings area (seat coreproxy-settings, TESTS-RUST-DESIGN 8 row 3c): the Python `settings` module's
//! functions a test calls under CODEX_AR_CORE=rust are car-policy's own (`car_policy::settings`), answered here from the
//! arguments the test passed - the file a call reads or writes is the file the test wrote, read from disk by Rust, never a
//! copy held by Python (tests/rustdiff/coreproxy/settings.py is the Python side).
//!
//! * `coreproxy.settings.call` {name, args}: one function, named as the Python's (`settings.read`, `settings.coerce`, ...),
//!   its arguments as JSON as `json.loads` reads them. The reply is the value, or `{"raised": class, "message": text, ...}`
//!   (`Unreadable` also carries `reason` and `transient`).
//!
//! The mutation switch (TESTS-RUST-DESIGN 6, "a forward no test kills is not counted"): `CAR_COREPROXY_FAULT` names a
//! forwarded function (`settings.read`); that function's answer is changed (`fault`) before it is written. Read here only:
//! this crate is the dev-only harness, never shipped.

use car_machine::json::{Map, Str, Value};
use car_machine::pyval::Py;
use car_policy::settings::{self, SettingsError, schema};

use crate::coreproxy_settings_config as config_area;
use crate::policy::PlatformOs;

/// The mutation switch's variable (the store's, one switch for every area).
pub use crate::coreproxy_store::FAULT;

pub(crate) static OS: PlatformOs = PlatformOs;

/// A raise as the Python side rebuilds it: `{"raised": class, "message": text, ...extra}`.
pub(crate) fn raise(class: &str, message: &str, extra: Vec<(&str, Value)>) -> Value {
    let mut map = Map::new();
    map.insert(Str::new("raised"), Value::from(class));
    map.insert(Str::new("message"), Value::from(message));
    for (key, value) in extra {
        map.insert(Str::from(key), value);
    }
    Value::Object(map)
}

/// A Python exception of a class that carries nothing (`Py`'s `Err`).
pub(crate) fn raise_class(class: &str) -> Value {
    raise(class, "", Vec::new())
}

pub(crate) fn of_py(found: Py<Value>) -> Value {
    found.unwrap_or_else(raise_class)
}

pub(crate) fn of_settings(refused: &SettingsError) -> Value {
    match refused {
        SettingsError::Refused(text) => raise(
            "SettingsError",
            text.as_str().unwrap_or_default(),
            Vec::new(),
        ),
        SettingsError::Unreadable { reason, transient } => raise(
            "Unreadable",
            refused.message().as_str().unwrap_or_default(),
            vec![
                ("reason", Value::from(reason.as_str())),
                ("transient", Value::Bool(*transient)),
            ],
        ),
        SettingsError::Raised(class) => raise_class(class),
    }
}

fn of_map(found: Result<Map, SettingsError>) -> Value {
    match found {
        Ok(values) => Value::Object(values),
        Err(refused) => of_settings(&refused),
    }
}

pub(crate) fn text(value: Option<&Value>) -> &str {
    value.map(crate::facade::word).unwrap_or_default()
}

fn texts(items: Vec<&str>) -> Value {
    Value::Array(items.into_iter().map(Value::from).collect())
}

/// Whether an answer is a raise.
pub(crate) fn is_raise(value: &Value) -> bool {
    matches!(value, Value::Object(map) if map.contains_key("raised") && map.contains_key("message"))
}

/// The answer changed, as the mutation switch asks: a raise becomes no raise, any value another of its kind.
pub fn fault(value: Value) -> Value {
    if is_raise(&value) {
        Value::Null
    } else {
        crate::coreproxy_store::fault(value)
    }
}

pub(crate) fn faulted(name: &str) -> bool {
    std::env::var(FAULT).is_ok_and(|named| named == name)
}

/// The language this process speaks, asked of the test's own `l10n.current()`.
fn language() -> String {
    match &crate::engine::ask("coreproxy.language", Vec::new()) {
        Ok(Value::Str(found)) => found.as_str().unwrap_or("en").to_owned(),
        _ => "en".to_owned(),
    }
}

fn settings_call(name: &str, args: &[Value]) -> Option<Value> {
    use crate::facade;
    let a = facade::Args(args);
    let path = |index: usize| std::path::PathBuf::from(a.word(index));
    Some(match name {
        "settings.defaults" => Value::Object(settings::defaults()),
        "settings.coerce" => Value::Object(facade::settings(a.get(0)).into_map()),
        "settings.validate_update" => of_map(facade::validate(a.get(0))),
        "settings.whole_text" => Value::Bool(settings::whole_text(a.get(0))),
        "settings.is_custom_text" => Value::Bool(settings::is_custom_text(a.word(0))),
        "settings.field_type" => Value::from(settings::field_type(a.word(0))),
        "settings.timing_ladder" => Value::Array(
            car_policy::classify::ladder::ladder(a.get(0))
                .into_iter()
                .map(Value::from)
                .collect(),
        ),
        "settings.high_limits" => texts(settings::high_limits(a.get(0))),
        "settings.theme_preference" => facade::preference(a.get(0), settings::keys::theme()),
        "settings.design_preference" => facade::preference(a.get(0), settings::keys::design()),
        "settings.tier_of" => settings::tier_of(a.get(0), a.get(1)),
        "settings.category_enabled" => {
            of_py(settings::category_enabled(a.get(0), a.word(1)).map(Value::Bool))
        }
        "settings.notification_enabled" => {
            of_py(settings::notification_enabled(a.get(0), a.word(1)).map(Value::Bool))
        }
        "settings.describe" => Value::Array(schema::describe(&language)),
        "settings.read" => of_map(settings::read(&OS, &path(0))),
        "settings.load" => of_map(settings::load(&OS, &path(0))),
        "settings.kept" => of_map(settings::kept(&OS, &path(0))),
        "settings.save" => of_map(settings::save(&OS, &path(0), a.get(1))),
        "settings.update" => of_map(settings::update(&OS, &path(0), a.get(1))),
        _ => return None,
    })
}

/// `managed.*` and `own.*`: the policy keys and a field's own values.
fn managed_call(name: &str, args: &[Value]) -> Option<Value> {
    use car_policy::settings::{managed, ownvalues};
    let a = crate::facade::Args(args);
    let held = |index: usize| crate::bridge::managed_of(a.optional(index));
    // A spec is named by its field; none (the reference's `spec=None`) is no spec.
    let spec = |index: usize| match a.optional(index) {
        Some(Value::Str(field)) => Some(settings::own(field.as_str().unwrap_or_default())),
        _ => None,
    };
    Some(match name {
        "managed.parse" => crate::policy::managed_value(&managed::parse(a.get(0))),
        "managed.fields" => texts(managed::fields(&held(0))),
        "managed.ceilings" => Value::Object(managed::ceilings(&held(0))),
        "managed.clamp" => Value::Object(managed::clamp(&crate::facade::row(a.get(0)), &held(1))),
        "managed.admit" => {
            let (kept, refused) = managed::admit(
                &crate::facade::row(a.get(0)),
                &crate::facade::row(a.get(1)),
                &held(2),
            );
            Value::Array(vec![
                Value::Object(kept),
                refused.map_or(Value::Null, Value::Str),
            ])
        }
        "managed.quiet_sources" => Value::Array(managed::quiet_sources(a.get(0), &held(1))),
        "managed.quiet_window" => {
            managed::quiet_window(a.get(0)).map_or(Value::Null, Value::Object)
        }
        "own.amount" => match spec(0) {
            Some(Some(found)) => crate::policy::measured(ownvalues::amount(found, a.get(1))),
            _ => raise_class("KeyError"),
        },
        "own.canonical" | "own.coerce" => {
            let (value, choices, at) = if name == "own.canonical" {
                (1, 2, 0)
            } else {
                (0, 2, 3)
            };
            let found_spec = match spec(at) {
                Some(Some(found)) => Some(found),
                Some(None) => return Some(raise_class("KeyError")),
                None => None,
            };
            let words = a.words(choices);
            if name == "own.canonical" {
                ownvalues::canonical(found_spec, a.get(value), &words).unwrap_or(Value::Null)
            } else {
                match found_spec {
                    Some(found) => ownvalues::coerce(a.get(0), a.get(1), &words, found),
                    None => a.get(1).clone(),
                }
            }
        }
        "own.published" | "own.pattern" => match spec(0) {
            Some(Some(found)) if name == "own.published" => ownvalues::published(found),
            Some(Some(found)) => Value::from(ownvalues::pattern(found)),
            _ => raise_class("KeyError"),
        },
        _ => return None,
    })
}

/// One named function, answered by whichever crate the name belongs to.
fn call(request: &Map) -> Value {
    let name = text(request.get("name")).to_owned();
    let args = match request.get("args") {
        Some(Value::Array(items)) => items.clone(),
        _ => Vec::new(),
    };
    let found = settings_call(&name, &args)
        .or_else(|| managed_call(&name, &args))
        .or_else(|| config_area::call(&name, &args))
        .or_else(|| crate::coreproxy_settings_control::call(&name, &args, request));
    let Some(found) = found else {
        return crate::rejected("this call is not ported", crate::NOT_PORTED);
    };
    if faulted(&name) { fault(found) } else { found }
}

/// `coreproxy.settings.<op>`.
pub fn answer(op: &str, request: &Map) -> Value {
    match op {
        "call" => call(request),
        _ => crate::rejected("this call is not ported", crate::NOT_PORTED),
    }
}
