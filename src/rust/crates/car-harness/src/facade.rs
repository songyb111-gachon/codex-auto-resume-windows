//! Argument and reply conversions for the comparison protocol.

use crate::policy::PlatformOs;
use car_brand::data::Num;
use car_machine::domain::public;
use car_machine::domain::record::PendingRef;
use car_machine::domain::states::{RecordState, plain_move};
use car_machine::json::{Map, NULL, Value};
use car_machine::lax::{Decode, FaultKind};
use car_machine::pyval::{self, Py};
use car_policy::classify::gates::{Limits, Vector};
use car_policy::classify::{failures, reasons};
use car_policy::settings::ownvalues::{Own, OwnKind};
use car_policy::settings::{Settings, SettingsError, SettingsPatch, keys::SettingKey, poweraction};

pub(crate) mod proxy;
pub(crate) mod store;

/// The arguments of one case, read as the Python's `json.loads` reads them.
pub struct Args<'a>(pub &'a [Value]);

impl<'a> Args<'a> {
    pub(crate) fn optional(&self, at: usize) -> Option<&'a Value> {
        self.0.get(at)
    }

    pub fn get(&self, at: usize) -> &'a Value {
        self.optional(at).unwrap_or(&NULL)
    }

    pub fn text(&self, at: usize) -> Py<&'a str> {
        text_of(self.get(at))
    }

    pub fn flag(&self, at: usize) -> bool {
        matches!(self.get(at), Value::Bool(true))
    }

    pub fn int(&self, at: usize) -> Py<i64> {
        match self.get(at) {
            Value::Int(int) => int.as_i64().ok_or(FaultKind::NumberOverflow.class()),
            _ => Err(FaultKind::WrongKind.class()),
        }
    }

    pub fn float(&self, at: usize) -> Py<f64> {
        car_machine::scalar::number_of(self.get(at)).map_err(FaultKind::class)
    }

    /// A float sent as its bits, 16 hex digits (`struct.pack(">d", x).hex()`): every f64, NaN payloads included.
    pub fn bits(&self, at: usize) -> Py<f64> {
        let hex = self.text(at)?;
        u64::from_str_radix(hex, 16)
            .map(f64::from_bits)
            .map_err(|_| FaultKind::InvalidValue.class())
    }

    /// A `bytes` argument, sent as hex.
    pub fn bytes(&self, at: usize) -> Py<Vec<u8>> {
        let hex = self.text(at)?;
        (0..hex.len() / 2)
            .map(|i| {
                u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16)
                    .map_err(|_| FaultKind::InvalidValue.class())
            })
            .collect()
    }

    /// A theme or a design argument, its default when absent.
    pub(crate) fn named(&self, at: usize, default: &'a str) -> Option<&'a str> {
        self.optional(at).map_or(Some(default), pyval::text)
    }

    pub(crate) fn word(&self, at: usize) -> &'a str {
        word(self.get(at))
    }

    pub(crate) fn list(&self, at: usize) -> Option<&'a [Value]> {
        match self.get(at) {
            Value::Array(items) => Some(items),
            _ => None,
        }
    }

    pub(crate) fn words(&self, at: usize) -> Vec<&'a str> {
        self.list(at)
            .unwrap_or_default()
            .iter()
            .filter_map(pyval::text)
            .collect()
    }

    pub(crate) fn strings(&self, at: usize) -> Vec<String> {
        self.list(at)
            .unwrap_or_default()
            .iter()
            .filter_map(pyval::text)
            .map(str::to_owned)
            .collect()
    }

    pub(crate) fn object(&self, at: usize) -> Option<&'a Map> {
        object(self.get(at))
    }

    pub(crate) fn rows(&self, at: usize) -> Vec<Map> {
        self.list(at)
            .unwrap_or_default()
            .iter()
            .filter_map(object)
            .cloned()
            .collect()
    }

    pub(crate) fn spec(&self, at: usize) -> Own {
        let parts = Args(self.list(at).unwrap_or_default());
        let kind = match parts.word(0) {
            "duration" => OwnKind::Duration,
            "clock" => OwnKind::Clock,
            "days" => OwnKind::Days,
            _ => OwnKind::Count,
        };
        let units: Vec<&'static str> = parts
            .list(3)
            .unwrap_or_default()
            .iter()
            .map(|item| proxy::static_word(word(item)))
            .collect();
        Own::new(
            kind,
            parts.int(1).unwrap_or_default(),
            parts.int(2).unwrap_or_default(),
            Box::leak(units.into_boxed_slice()),
        )
        .prefix(proxy::static_word(parts.word(4)))
    }

    /// [kind, items]: a set or tuple ("tuple") as P18/P19 answer it, or any other value ("other").
    pub(crate) fn tuple(&self, at: usize) -> Option<&'a [Value]> {
        match self.list(at)? {
            [kind, Value::Array(items)] if pyval::is(kind, "tuple") => Some(items),
            _ => None,
        }
    }
}

pub(crate) fn word(value: &Value) -> &str {
    pyval::text(value).unwrap_or_default()
}

fn object(value: &Value) -> Option<&Map> {
    match value {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

pub(crate) fn row(value: &Value) -> Map {
    object(value).cloned().unwrap_or_default()
}

pub(crate) fn brand_number(value: &Value) -> Py<Num> {
    match value {
        Value::Int(int) => int
            .as_i64()
            .map(Num::I)
            .ok_or(FaultKind::NumberOverflow.class()),
        Value::Float(x) => Ok(Num::F(*x)),
        Value::Bool(flag) => Ok(Num::I(i64::from(*flag))),
        _ => Err(FaultKind::WrongKind.class()),
    }
}

pub(crate) fn real(value: &Value) -> Py<f64> {
    brand_number(value).map(Num::f)
}

/// A value looked up as a dict's key: its text, None for a hashable non-str, TypeError for a list or a dict.
pub(crate) fn looked_up(value: &Value) -> Py<Option<&str>> {
    pyval::hashable(value)?;
    Ok(pyval::text(value))
}

pub(crate) fn text_of(value: &Value) -> Py<&str> {
    match value {
        Value::Str(text) => text.as_str().ok_or(FaultKind::InvalidValue.class()),
        _ => Err(FaultKind::WrongKind.class()),
    }
}

/// `state in a_frozenset`: an unhashable value raises; anything but one of the 27 words is no state.
fn state(value: &Value) -> Py<Option<RecordState>> {
    Ok(looked_up(value)?.and_then(RecordState::parse))
}

pub(crate) fn may_be_queued(state_value: &Value, queue_id: &Value) -> Py<bool> {
    let owns_queue_row = !matches!(queue_id, Value::Null);
    Ok(state(state_value)?.is_some_and(|each| each.may_be_queued(owns_queue_row)))
}

/// `old == new` first (any kinds), then hashing, then the typed move.
pub(crate) fn plain_move_allowed(old: &Value, new: &Value) -> Py<bool> {
    if pyval::eq(old, new) {
        return Ok(true);
    }
    let (from, to) = (state(old)?, state(new)?);
    Ok(match (from, to) {
        (Some(from), Some(to)) => plain_move(from, to),
        _ => false,
    })
}

pub(crate) fn public_code(value: &Value) -> Py<&'static str> {
    let Value::Object(row) = value else {
        return Err(FaultKind::MissingAttribute.class());
    };
    public::pending_code(PendingRef::from_row(row))
}

pub(crate) fn preference<T: Decode>(values: &Value, key: SettingKey<T>) -> Value {
    let value = match values {
        Value::Object(map) => key.lookup(map),
        _ => None,
    };
    value
        .and_then(T::decode)
        .unwrap_or_else(|| key.default_value())
        .encode()
}

pub(crate) fn item_is_ours(payload: &Value, proof: &str) -> bool {
    car_codex::payload::UserMessage::read(payload).is_some_and(|item| item.copies(proof) > 0)
}

pub(crate) fn reported_version(view: &Value) -> Option<&str> {
    let Value::Object(view) = view else {
        return None;
    };
    let Value::Object(engine) = view.get("engine")? else {
        return None;
    };
    if pyval::is(view.get("status")?, "ok") && pyval::truthy(engine.get("found")?) {
        pyval::text(engine.get("version")?)
    } else {
        None
    }
}

pub(crate) fn float(value: &Value) -> f64 {
    car_policy::classify::value::number(value).unwrap_or(0.0)
}

pub(crate) fn limits(value: &Value) -> Option<Limits> {
    let Value::Object(map) = value else {
        return None;
    };
    let number = |name: &str| map.get(name).and_then(car_policy::classify::value::number);
    Some(Limits {
        max_no_progress: number("max_no_progress").unwrap_or(0.0),
        max_chain_continuations: number("max_chain_continuations").unwrap_or(0.0),
        max_recovery_attempts: number("max_recovery_attempts").unwrap_or(0.0),
        max_chain_seconds: number("max_chain_seconds"),
        managed_max_recovery_attempts: None,
    })
}

pub(crate) fn vector(value: &Value) -> Vector {
    let mut found = Vector::default();
    if let Value::Object(map) = value {
        for (name, pair) in map {
            if let (Some(name), Value::Array(pair)) = (name.as_str(), pair)
                && let [Value::Str(result), Value::Str(reason)] = pair.as_slice()
            {
                found.set(
                    name,
                    (
                        result.as_str().unwrap_or_default().to_owned(),
                        reason.as_str().unwrap_or_default().to_owned(),
                    ),
                );
            }
        }
    }
    found
}

pub(crate) fn reason(value: &Value) -> Py<&'static reasons::Reason> {
    Ok(reasons::get(looked_up(value)?.unwrap_or(failures::UNKNOWN)))
}

pub(crate) fn settings(raw: &Value) -> Settings {
    Settings::read(&PlatformOs, raw)
}

pub(crate) fn validate(raw: &Value) -> Result<Map, SettingsError> {
    SettingsPatch::validate(&PlatformOs, raw).map(SettingsPatch::into_map)
}

pub(crate) fn facts(value: &Value) -> poweraction::Facts {
    let map = row(value);
    let get = |key: &str| map.get(key).cloned();
    let mut facts = poweraction::Facts::new(get("now").unwrap_or(Value::Float(0.0)));
    if let Some(read) = get("read") {
        facts.read = word(&read).to_owned();
    }
    if let Some(found) = get("document") {
        facts.document = found;
    }
    if let Some(found) = get("managed") {
        facts.managed = found;
    }
    if let Some(found) = get("ok") {
        facts.ok = found;
    }
    if let Some(found) = get("paused") {
        facts.paused = found;
    }
    if let Some(rows) = get("rows").and_then(|v| v.into_array().ok()) {
        facts.rows = rows;
    }
    if let Some(Value::Bool(saw)) = get("saw_open") {
        facts.saw_open = saw;
    }
    if let Some(found) = get("follow_window") {
        facts.follow_window = found;
    }
    if let Some(found) = get("tasks") {
        facts.tasks = found;
    }
    facts
}

#[cfg(test)]
mod tests;
