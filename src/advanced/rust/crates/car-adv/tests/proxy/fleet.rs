//! Decode the answers of a test's replacements.
use super::{Access, OK, Str, Value, WAITING_WORDS};
use crate::control::fleet::peers::UNSET;

pub(super) fn said(text: &str) -> Value {
    Value::Str(Str::new(text))
}

/// A word a replaced function answered, as this module's own where it is one of them.
pub(super) fn word_said(found: &Str) -> &'static str {
    let text = found.as_str().unwrap_or_default();
    [OK, UNSET]
        .iter()
        .chain(WAITING_WORDS.iter())
        .find(|each| **each == text)
        .copied()
        .unwrap_or_else(|| Box::leak(text.to_owned().into_boxed_str()))
}

pub(super) fn peers(found: Value) -> Result<(Vec<Value>, usize, usize), Access> {
    let Value::Array(parts) = &found else {
        return Err(Access::Other);
    };
    let [kept, ignored, held] = parts.as_slice() else {
        return Err(Access::Other);
    };
    let count = |value: &Value| match value {
        Value::Int(number) => number.as_i64().unwrap_or(0).max(0) as usize,
        _ => 0,
    };
    let kept = match kept {
        Value::Array(items) => items.clone(),
        _ => Vec::new(),
    };
    Ok((kept, count(ignored), count(held)))
}
