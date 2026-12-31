//! Only registry words have static storage. Other keys live as long as the answer.
use super::*;
use crate::registry::PLACES;
use car_machine::json::Str;

fn object_with_keys(pairs: impl Iterator<Item = (Str, Value)>) -> Value {
    Value::Object(pairs.collect())
}

pub(super) fn states(states: &States) -> Value {
    object_with_keys(states.0.iter().map(|(id, state)| {
        let key = PLACES
            .get_key_value(id.as_str())
            .map_or_else(|| Str::new(id), |(&word, _)| Str::lit(word));
        (key, text(state.as_str()))
    }))
}

pub(super) fn fields(
    keys: &[WordingKey],
    found: &BTreeMap<WordingKey, Option<String>>,
    shown: &[(i64, Option<String>)],
) -> (Value, Value) {
    let wordings = object_with_keys(keys.iter().map(|key| {
        let words = found.get(key).and_then(Option::as_deref);
        (Str::lit(key.as_str()), maybe_text(words))
    }));
    let previews =
        object_with_keys(shown.iter().map(|(minutes, words)| {
            (Str::from(minutes.to_string()), maybe_text(words.as_deref()))
        }));
    (wordings, previews)
}

#[cfg(test)]
#[path = "arming_keys_tests.rs"]
mod tests;
