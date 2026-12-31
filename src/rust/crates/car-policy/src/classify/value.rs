//! How the policy reads a stored record, a settings document and a failure's facts, where each may come from an earlier
//! version or from Codex and hold any kind in any place. What the three have in common with every other document
//! (truth, membership, a text) is car-machine's [`pyval`](car_machine::pyval); here is what a row's numbers and a
//! missing document mean. car-store has helpers of its own for its rows: the store reads the policy, never the other
//! way round.

use std::sync::LazyLock;

use car_machine::json::{Int, Map, Str, Value};
use car_machine::pyval::Py;
pub use car_machine::pyval::{get as dict_get, in_set, in_tuple, text, truthy};

/// One record, or one settings dict: a `dict` in the order its keys were put in.
pub type Row = Map;

static NULL: Value = Value::Null;
static EMPTY: LazyLock<Map> = LazyLock::new(Map::new);

/// `row.get(name)`: `None` where the row has no such key.
pub fn get<'a>(row: &'a Row, name: &str) -> &'a Value {
    row.get(name).unwrap_or(&NULL)
}

/// The settings as read from `settings.json`: a file that holds no object says nothing (`values if isinstance(values,
/// dict) else {}`).
pub fn dict_or_empty(value: &Value) -> &Map {
    match value {
        Value::Object(map) => map,
        _ => &EMPTY,
    }
}

/// The settings a continuation is written with: none given is `{}`, anything else that is no document is refused
/// (`(values or {}).get`).
pub fn or_empty(value: &Value) -> Py<&Map> {
    match value {
        Value::Object(map) => Ok(map),
        other if !truthy(other) => Ok(&EMPTY),
        _ => Err("AttributeError"),
    }
}

/// `row[name]` as text, when it is a `str`.
pub fn text_of<'a>(row: &'a Row, name: &str) -> Option<&'a str> {
    text(get(row, name))
}

/// An `int` value.
pub fn int(number: i64) -> Value {
    Value::Int(Int::from(number))
}

/// The number a value is, for arithmetic and comparison: an `int` or a `float`, never a `bool`. An `int` beyond
/// f64 comes back infinite.
pub fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(number) => Some(int_as_f64(number)),
        Value::Float(number) => Some(*number),
        _ => None,
    }
}

/// An `int`'s value as an f64, infinite where it is past one's reach.
fn int_as_f64(number: &Int) -> f64 {
    number
        .as_i64()
        .map(|n| n as f64)
        .or_else(|| number.as_u64().map(|n| n as f64))
        .unwrap_or_else(|| number.to_string().parse::<f64>().unwrap_or(f64::INFINITY))
}

/// The number a stored time or count is, a `bool` counting as 0 or 1: SQLite keeps a flag as a number, and earlier
/// versions wrote either.
pub fn arithmetic(value: &Value) -> Option<f64> {
    match value {
        Value::Bool(on) => Some(f64::from(u8::from(*on))),
        other => number(other),
    }
}

/// A stored time or count, 0 where the row has none (`value or 0`).
pub fn or_zero(value: &Value) -> f64 {
    if truthy(value) {
        arithmetic(value).unwrap_or(0.0)
    } else {
        0.0
    }
}

/// An object whose keys keep the order given, as the Python builds its dicts.
pub fn object<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    let mut map = Map::new();
    for (key, value) in pairs {
        map.insert(Str::new(key), value);
    }
    Value::Object(map)
}

/// A stored attempt count, a setting's maximum or a number of seconds as a whole number: a number or a numeral, one
/// past i128 held at its end; the error is the kind of refusal by its logged name (`int(value)`).
pub fn python_int(value: &Value) -> Py<i128> {
    match value {
        Value::Bool(on) => Ok(i128::from(*on)),
        Value::Int(number) => Ok(number.to_string().parse::<i128>().unwrap_or_else(|_| {
            if number.to_string().starts_with('-') {
                i128::MIN
            } else {
                i128::MAX
            }
        })),
        Value::Float(x) if x.is_nan() => Err("ValueError"),
        Value::Float(x) if x.is_infinite() => Err("OverflowError"),
        Value::Float(x) => Ok(x.trunc() as i128),
        Value::Str(word) => {
            let parsed = car_machine::scalar::parse_int(word.as_str().ok_or("ValueError")?, 10)
                .ok_or("ValueError")?;
            let magnitude = parsed
                .magnitude
                .map_or(i128::MAX, |each| each.min(i128::MAX as u128) as i128);
            Ok(if parsed.negative {
                -magnitude
            } else {
                magnitude
            })
        }
        _ => Err("TypeError"),
    }
}
