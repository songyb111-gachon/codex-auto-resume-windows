//! Bounded decoding shared by the two Windows PowerShell records.
use super::{Fault, Result};
use car_machine::json::{self, Map, Str, Value};

fn members(value: &Value) -> usize {
    match value {
        Value::Object(map) => map.len() + map.values().map(members).sum::<usize>(),
        Value::Array(values) => values.iter().map(members).sum(),
        _ => 0,
    }
}

pub(super) fn parse(bytes: &[u8], limit: u32) -> Result<Map> {
    if bytes.len() > limit as usize {
        return Err(Fault::Damaged);
    }
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let value = json::from_slice_bounded(bytes, 5).map_err(|_| Fault::Damaged)?;
    // The shared reader replaces duplicate keys. Count separators outside
    // strings so even a repeated key spelt with escapes fails closed.
    let (mut quoted, mut escaped, mut count) = (false, false, 0);
    for &byte in bytes {
        if escaped {
            escaped = false;
            continue;
        }
        match byte {
            b'\\' if quoted => escaped = true,
            b'"' => quoted = !quoted,
            b':' if !quoted => count += 1,
            _ => {}
        }
    }
    if count != members(&value) {
        return Err(Fault::Damaged);
    }
    value.into_object().map_err(|_| Fault::Damaged)
}

pub(super) fn field<'a>(map: &'a Map, name: &str) -> Option<&'a Value> {
    map.iter()
        .find(|(k, _)| k.as_str() == Some(name))
        .map(|(_, v)| v)
}

pub(super) fn text(value: &Value) -> Result<&str> {
    match value {
        Value::Str(s) => s.as_str().ok_or(Fault::Damaged),
        _ => Err(Fault::Damaged),
    }
}
pub(super) fn word<'a>(map: &'a Map, name: &str) -> Result<&'a str> {
    text(field(map, name).ok_or(Fault::Damaged)?)
}
pub(super) fn number(value: &Value) -> Result<u64> {
    match value {
        Value::Int(n) => n.as_u64().ok_or(Fault::Damaged),
        _ => Err(Fault::Damaged),
    }
}
pub(super) fn version(map: &Map) -> Result<()> {
    match number(field(map, "version").ok_or(Fault::Damaged)?)? {
        0 => Err(Fault::Damaged),
        1 => Ok(()),
        v => Err(Fault::Newer(v)),
    }
}
pub(super) fn boolean(value: &Value) -> Result<bool> {
    match value {
        Value::Bool(v) => Ok(*v),
        _ => Err(Fault::Damaged),
    }
}
pub(super) fn array<'a>(map: &'a Map, name: &str) -> Result<&'a [Value]> {
    match field(map, name) {
        Some(Value::Array(values)) => Ok(values),
        _ => Err(Fault::Damaged),
    }
}

// ConvertTo-Json uses EscapeHtml for these strings.
pub(super) fn quote(value: &str) -> String {
    let quoted =
        json::to_string(&Value::Str(Str::new(value)), &json::Options::wire()).expect("string");
    quoted
        .replace('\'', r"\u0027")
        .replace('&', r"\u0026")
        .replace('<', r"\u003c")
        .replace('>', r"\u003e")
        .replace('\u{85}', r"\u0085")
        .replace('\u{2028}', r"\u2028")
        .replace('\u{2029}', r"\u2029")
}
