//! Conversions still required by callers that read stored or externally supplied cells.
use car_machine::lax::FaultKind;

use car_machine::json::{Map, Str, Value};
use car_machine::pyval::{self, Py};

pub use crate::popup::words::{
    display_text as text_of, display_value as str_of, quoted_value as repr,
};

/// `iter(value)` as a list: a list's items, a text's characters, a dict's keys; anything else is not iterable.
pub fn items(value: &Value) -> Py<Vec<Value>> {
    match value {
        Value::Array(found) => Ok(found.clone()),
        Value::Str(text) => Ok(text
            .code_points()
            .map(|point| Value::Str(Str::from_code_points([point]).unwrap_or_default()))
            .collect()),
        Value::Object(map) => Ok(map.keys().map(|key| Value::Str(key.clone())).collect()),
        _ => Err(FaultKind::WrongKind.class()),
    }
}

/// `a, b = value`: the two items of anything iterable of exactly two.
pub fn pair(value: &Value) -> Py<(Value, Value)> {
    let pair: [Value; 2] = items(value)?
        .try_into()
        .map_err(|_| FaultKind::InvalidValue.class())?;
    let [left, right] = pair;
    Ok((left, right))
}

/// `dict(value)`: a dict as it is, or a dict of the pairs an iterable gives.
pub fn dict(value: &Value) -> Py<Map> {
    match value {
        Value::Object(map) => Ok(map.clone()),
        Value::Array(_) | Value::Str(_) => {
            let mut made = Map::new();
            for entry in items(value)? {
                let (name, cell) = pair(&entry)?;
                let key = match &name {
                    Value::Str(key) => key.clone(),
                    Value::Array(_) | Value::Object(_) => return Err(FaultKind::WrongKind.class()),
                    // A dict of a JSON document is keyed by texts; a key of another kind is not one this port keeps.
                    other => Str::from(str_of(other)),
                };
                made.insert(key, cell);
            }
            Ok(made)
        }
        _ => Err(FaultKind::WrongKind.class()),
    }
}

/// `needle in container`, for a text needle: a substring of a text, an item of a list, a key of a dict.
pub fn contains(container: &Value, needle: &str) -> Py<bool> {
    match container {
        Value::Str(text) => Ok(text_of(text).contains(needle)),
        Value::Array(found) => Ok(found.iter().any(|item| pyval::is(item, needle))),
        Value::Object(map) => Ok(map.contains_key(needle)),
        _ => Err(FaultKind::WrongKind.class()),
    }
}

/// `set(value)` of texts: what `value` holds, a TypeError for anything unhashable in it.
pub fn text_set(value: &Value) -> Py<Vec<Value>> {
    let found = items(value)?;
    for item in &found {
        pyval::hashable(item)?;
    }
    Ok(found)
}

/// Whether `set(value)` shares a member with `members` (`members & set(value)`).
pub fn meets(value: &Value, members: &[&str]) -> Py<bool> {
    Ok(text_set(value)?
        .iter()
        .any(|item| pyval::text(item).is_some_and(|word| members.contains(&word))))
}

/// `value or fallback`.
pub fn or<'a>(value: &'a Value, fallback: &'a Value) -> &'a Value {
    if pyval::truthy(value) {
        value
    } else {
        fallback
    }
}

/// `a == b` with a text.
pub fn eq_text(value: &Value, text: &str) -> bool {
    pyval::is(value, text)
}

/// `dict.get(key)` of a dict that must be one: `{}` stands in for a falsy value (`value or {}`), and anything else
/// truthy has no `.get`.
pub fn get_or_empty<'a>(value: &'a Value, key: &str) -> Py<&'a Value> {
    if !pyval::truthy(value) {
        return Ok(&car_machine::json::NULL);
    }
    pyval::get(value, key)
}

pub use crate::notifier::count::{Whole, from_integer as whole_of_int};

// ------------------------------------------------------------------------------- sorted
/// `sorted(items, key=...)`: stable, comparing keys with `<` only, as CPython's sort does; a comparison that raises
/// stops it with that exception. Binary insertion, which is CPython's own sort for the lengths a popup lists.
pub fn sorted_by<T: Clone>(found: &[T], less: &dyn Fn(&T, &T) -> Py<bool>) -> Py<Vec<T>> {
    let mut out: Vec<T> = Vec::with_capacity(found.len());
    for item in found {
        // The first place whose element is greater than `item` (bisect_right), so equal ones keep their order.
        let (mut low, mut high) = (0, out.len());
        while low < high {
            let middle = (low + high) / 2;
            if less(item, &out[middle])? {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        out.insert(low, item.clone());
    }
    Ok(out)
}

/// `a < b` of two tuples of values, as Python compares tuples: the first pair that is not `==` decides.
pub fn tuple_less(a: &[Value], b: &[Value]) -> Py<bool> {
    for (p, q) in a.iter().zip(b) {
        if !pyval::eq(p, q) {
            return pyval::less(p, q);
        }
    }
    Ok(a.len() < b.len())
}

/// `min(values)`: the first of the smallest.
pub fn min_of<'a>(values: &[&'a Value]) -> Py<&'a Value> {
    let mut best = *values.first().ok_or(FaultKind::InvalidValue.class())?;
    for candidate in &values[1..] {
        if pyval::less(candidate, best)? {
            best = candidate;
        }
    }
    Ok(best)
}

/// A `Map` from pairs, in order.
pub fn object<const N: usize>(pairs: [(&str, Value); N]) -> Value {
    let mut map = Map::new();
    for (key, value) in pairs {
        map.insert(Str::from(key), value);
    }
    Value::Object(map)
}

/// A list of texts.
pub fn strings<S: AsRef<str>>(found: impl IntoIterator<Item = S>) -> Value {
    Value::Array(
        found
            .into_iter()
            .map(|each| Value::from(each.as_ref()))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use car_machine::json::from_str;

    #[test]
    fn reprs() {
        assert_eq!(
            str_of(&from_str("[1, \"a\", null]").unwrap()),
            "[1, 'a', None]"
        );
        assert_eq!(
            str_of(&from_str("{\"a\": [true]}").unwrap()),
            "{'a': [True]}"
        );
        assert_eq!(repr(&from_str("\"it's\"").unwrap()), "\"it's\"");
        assert_eq!(repr(&from_str("\"a\\nb\\u00a0\"").unwrap()), "'a\\nb\\xa0'");
    }

    #[test]
    fn wholes() {
        assert_eq!(
            Whole::of(&from_str("-2.5").unwrap()).unwrap().to_string(),
            "-2"
        );
        assert_eq!(
            Whole::of(&from_str("\" 1_000 \"").unwrap())
                .unwrap()
                .to_string(),
            "1000"
        );
        assert_eq!(
            Whole::of(&from_str("1e30").unwrap()).unwrap().digits,
            "1000000000000000019884624838656"
        );
        assert!(Whole::of(&Value::Null).is_err());
    }

    #[test]
    fn sorting_is_stable() {
        let found = vec![(2, 'a'), (1, 'b'), (2, 'c'), (1, 'd')];
        let less = |a: &(i32, char), b: &(i32, char)| Ok(a.0 < b.0);
        let sorted = sorted_by(&found, &less).unwrap();
        assert_eq!(sorted, vec![(1, 'b'), (1, 'd'), (2, 'a'), (2, 'c')]);
    }
}
