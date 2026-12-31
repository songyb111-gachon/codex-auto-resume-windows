//! The keys of arming's answers: a registry word is lent, any other lives as long as the answer.
use super::*;
use crate::registry::PLACES;
use car_machine::json::Str;

pub(super) fn state((id, state): &(String, ArmingState)) -> (Str, Value) {
    let key = PLACES
        .get_key_value(id.as_str())
        .map_or_else(|| Str::new(id), |(&word, _)| Str::lit(word));
    (key, text(state.as_str()))
}

pub(super) fn fields(
    keys: &[WordingKey],
    found: &BTreeMap<WordingKey, Option<String>>,
    shown: &[(i64, Option<String>)],
) -> (Value, Value) {
    let wordings = keyed(keys.iter().map(|key| {
        let words = found.get(key).and_then(Option::as_deref);
        (Str::lit(key.as_str()), maybe_text(words))
    }));
    let previews =
        keyed(shown.iter().map(|(minutes, words)| {
            (Str::from(minutes.to_string()), maybe_text(words.as_deref()))
        }));
    (wordings, previews)
}

#[cfg(test)]
#[path = "arming_keys_tests.rs"]
mod tests;
