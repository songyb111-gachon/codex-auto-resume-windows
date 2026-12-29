//! `domain/usage.py`: Codex's usage, the last reading: what the watcher keeps of it, and how it is stored.
//!
//! Nothing here reads anything. A reading holds the allowlisted numbers (bucket, window, used_percent,
//! window_minutes, reset_at) and nothing else; one that holds anything else, or is not what these rules make,
//! is no reading at all.

use crate::json::Value::{self, Array, Int, Null, Object, Str as Text};
use crate::json::{Map, Str, from_str};
use crate::lax::Fault;
use crate::pyval::{self, Py};
use crate::vocab_gen::domain_usage::{KEYS, SLOTS};

use super::states::EPOCH_USAGE;

mod answer;
mod stored;
pub use answer::{
    AvailableWindows, Bucket, UsageAnswer, UsageDecision, UsagePercent, UsageWindow, WindowSlot,
};
pub use stored::{StoredWindows, UsageReading};

/// A rejected shape leaves the original available. A failed numeric check keeps its cause.
#[derive(Debug, PartialEq)]
pub enum UsageError<'a> {
    Malformed(&'a Value),
    Fault(Fault),
}

impl From<Fault> for UsageError<'_> {
    fn from(fault: Fault) -> Self {
        Self::Fault(fault)
    }
}

/// Keep even a malformed response intact until a consumer decides what to read.
#[derive(Clone, Debug, PartialEq)]
pub struct UsageReply(pub Value);

impl UsageReply {
    pub fn answer(&self) -> Result<UsageAnswer<'_>, UsageError<'_>> {
        UsageAnswer::try_from(&self.0)
    }

    /// The cache projects only windows, even when the availability fields are malformed.
    pub fn last_usage(&self, at: f64) -> Result<Option<LastUsage>, Fault> {
        Ok(windows_of(&self.0)?.map(|windows| LastUsage { at, windows }))
    }
}

/// Keyed requests keep their original order and values.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UsageRequests(pub Map);

/// The last projected windows and the engine's own clock reading.
#[derive(Clone, Debug, PartialEq)]
pub struct LastUsage {
    pub at: f64,
    pub windows: Vec<Value>,
}

fn field<'a>(source: &'a Value, key: &str) -> Option<&'a Value> {
    match source {
        Object(row) => row.get(key),
        _ => None,
    }
}

pub const MAX_WINDOWS: usize = 8;
pub const MAX_TEXT: usize = 2048;
pub const WEEK_MINUTES: i64 = 7 * 24 * 60;

/// Project only the windows, even when other fields of the reply are unreadable.
pub fn windows_of(reply: &Value) -> Py<Option<Vec<Value>>> {
    let Some(windows) = field(reply, "windows") else {
        return Ok(None);
    };
    kept(windows)
}

fn kept(windows: &Value) -> Py<Option<Vec<Value>>> {
    StoredWindows::read(windows)
        .map(|found| found.map(StoredWindows::ordered))
        .map_err(|fault| fault.class())
}

/// Compact heartbeat text for a reading within the storage limits.
pub fn encode(windows: &Value) -> Py<Option<String>> {
    let Some(checked) = StoredWindows::read(windows).map_err(|fault| fault.class())? else {
        return Ok(None);
    };
    checked.encode().map_err(|fault| fault.class())
}

/// `decode(text)`: the windows the heartbeat stored, or `None` for anything that is not exactly a reading.
pub fn decode(stored: &Value) -> Py<Option<Vec<Value>>> {
    let Text(text) = stored else {
        return Ok(None);
    };
    let Some(text) = text.as_str() else {
        return Ok(None);
    };
    if text.is_empty() || text.chars().count() > MAX_TEXT {
        return Ok(None);
    }
    let Ok(value) = from_str(text) else {
        return Ok(None);
    };
    kept(&value)
}

// ------------------------------------------------------------------------------- the v0.6.26 final's additions
// `newest` and `meter_windows` came with the v0.6.26 final (car-surface's S6.0 ported them beside this beta.2 port as a
// seam; Integration 7 moved them here unchanged). The small Python helpers they read are this module's own.

/// `newest(reading, added)`: the watcher's own `reading`, or the advanced edition's meter's where it read later and
/// its shape is one `windows_of` keeps (v0.6.26 final).
pub fn newest(reading: &Value, added: &Value) -> Py<Value> {
    Ok(newest_made(reading, added)?.unwrap_or_else(|| reading.clone()))
}

/// `newest(reading, added)` as its callers that test by identity read it (`control/watcher.py` `get_status`: `if newest
/// is not watcher.get("usage")`): `Some` with the reading the rule made - a new object - where it made one, `None`
/// where it answered the very `reading` it was given. Equality would not do: a reading whose `read_at` is `true` equals
/// a meter's `1` in Python and is still not the object the rule hands back.
pub fn newest_made(reading: &Value, added: &Value) -> Py<Option<Value>> {
    let Some(meter) = field(added, "meter") else {
        return Ok(None);
    };
    let (Some(found @ Array(_)), Some(read_at)) =
        (field(meter, "windows"), field(meter, "read_at"))
    else {
        return Ok(None);
    };
    if !pyval::is_number(read_at) {
        return Ok(None);
    }
    if let Some(own_at) = field(reading, "read_at")
        && pyval::is_number(own_at)
        && !pyval::less(own_at, read_at)?
        && pyval::order(own_at, read_at)?.is_some()
    {
        return Ok(None);
    }
    Ok(meter_windows(found, reading)?.map(|windows| {
        Object(
            [
                (Str::lit("read_at"), read_at.clone()),
                (Str::lit("windows"), Array(windows)),
            ]
            .into_iter()
            .collect(),
        )
    }))
}

/// A dict keyed by a pair of values, as Python keys one.
fn find<'a, T>(entries: &'a [((Value, Value), T)], key: &(Value, Value)) -> Option<&'a T> {
    entries
        .iter()
        .find(|((a, b), _)| pyval::eq(a, &key.0) && pyval::eq(b, &key.1))
        .map(|(_, value)| value)
}

fn get(window: &Value, key: &str) -> Value {
    field(window, key).cloned().unwrap_or(Null)
}

/// `meter_windows(found, reading)`: the meter's windows as core keeps a window, or None.
pub fn meter_windows(found: &Value, reading: &Value) -> Py<Option<Vec<Value>>> {
    let Array(found) = found else {
        return Ok(None);
    };
    // Only array elements can be rows. Characters and object keys never supply slots.
    let own = match field(reading, "windows") {
        Some(Array(items)) => items.as_slice(),
        None | Some(Text(_) | Object(_)) => &[],
        Some(value) if !pyval::truthy(value) => &[],
        _ => return Err("TypeError"),
    };
    let mut known: Vec<((Value, Value), Value)> = Vec::new();
    for window in own {
        if let Object(_) = window {
            let key = (get(window, "bucket"), get(window, "window_minutes"));
            pyval::hashable(&key.0)?;
            pyval::hashable(&key.1)?;
            let slot = get(window, "window");
            match known
                .iter_mut()
                .find(|((a, b), _)| pyval::eq(a, &key.0) && pyval::eq(b, &key.1))
            {
                Some(entry) => entry.1 = slot,
                None => known.push((key, slot)),
            }
        }
    }
    let mut lengths: Vec<(Value, Vec<Value>)> = Vec::new();
    for window in found {
        if !matches!(window, Object(_)) {
            return Ok(None);
        }
        let bucket = get(window, "bucket");
        pyval::hashable(&bucket)?;
        let minutes = get(window, "window_minutes");
        match lengths
            .iter_mut()
            .find(|(each, _)| pyval::eq(each, &bucket))
        {
            Some(entry) => entry.1.push(minutes),
            None => lengths.push((bucket, vec![minutes])),
        }
    }
    let mut shaped = Vec::new();
    for window in found {
        let bucket = get(window, "bucket");
        let minutes = get(window, "window_minutes");
        let mut slot = find(&known, &(bucket.clone(), minutes.clone()))
            .cloned()
            .unwrap_or(Null);
        if !SLOTS.iter().any(|each| pyval::is(&slot, each)) {
            let listed = lengths
                .iter()
                .find(|(each, _)| pyval::eq(each, &bucket))
                .map(|(_, listed)| listed.clone())
                .ok_or("KeyError")?;
            // `sorted(lengths, key=lambda each: (each is None, each if type(each) is int else 0))`.
            let key = |each: &Value| -> (i64, Value) {
                let none = i64::from(matches!(each, Null));
                let number = match each {
                    Int(_) => each.clone(),
                    _ => Value::from(0),
                };
                (none, number)
            };
            let ordered = sorted_by(&listed, &|a: &Value, b: &Value| {
                let (p, q) = (key(a), key(b));
                tuple_less(&[Value::from(p.0), p.1], &[Value::from(q.0), q.1])
            })?;
            let first = ordered
                .iter()
                .position(|each| pyval::eq(each, &minutes))
                .ok_or("ValueError")?;
            slot = Value::from(if first == 0 { SLOTS[0] } else { SLOTS[1] });
        }
        let mut made = Map::new();
        made.insert(Str::from("bucket"), bucket);
        made.insert(Str::from("window"), slot);
        made.insert(Str::from("used_percent"), get(window, "used_percent"));
        made.insert(Str::from("window_minutes"), minutes);
        made.insert(Str::from("reset_at"), get(window, "reset_at"));
        shaped.push(Object(made));
    }
    kept(&Array(shaped))
}

/// `sorted(items, key=...)`: stable, comparing keys with `<` only, as CPython's sort does; a comparison that raises
/// stops it with that exception (binary insertion).
fn sorted_by<T: Clone>(found: &[T], less: &dyn Fn(&T, &T) -> Py<bool>) -> Py<Vec<T>> {
    let mut out: Vec<T> = Vec::with_capacity(found.len());
    for item in found {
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
fn tuple_less(a: &[Value], b: &[Value]) -> Py<bool> {
    for (p, q) in a.iter().zip(b) {
        if !pyval::eq(p, q) {
            return pyval::less(p, q);
        }
    }
    Ok(a.len() < b.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_reading() {
        let own = from_str(r#"{"read_at": 100, "windows": []}"#).unwrap();
        let added = from_str(
            r#"{"meter": {"read_at": 200, "windows": [{"bucket": "codex", "window_minutes": 300, "used_percent": 5, "reset_at": null}]}}"#,
        )
        .unwrap();
        let found = newest(&own, &added).unwrap();
        let Value::Object(found) = &found else {
            panic!("a reading")
        };
        assert_eq!(found["read_at"], Value::from(200));
        let Value::Array(windows) = &found["windows"] else {
            panic!("windows")
        };
        let Value::Object(first) = &windows[0] else {
            panic!("a window")
        };
        assert_eq!(first["window"], Value::from("primary"));
        let later = from_str(r#"{"read_at": 300, "windows": []}"#).unwrap();
        assert_eq!(newest(&later, &added).unwrap(), later);
    }

    #[test]
    fn a_meter_of_two_windows_with_a_band_is_kept_in_cores_shape() {
        let added = from_str(
            r#"{"meter": {"read_at": 1799655000, "notices": [], "windows": [{"bucket": "codex", "window_minutes": 300, "used_percent": 12, "reset_at": 1800003600, "band": "none"}, {"bucket": "codex", "window_minutes": 10080, "used_percent": 2, "reset_at": 1800086400, "band": "warn"}]}}"#,
        )
        .unwrap();
        let made = newest_made(&Value::Null, &added).unwrap();
        assert!(made.is_some(), "{made:?}");
    }
}
