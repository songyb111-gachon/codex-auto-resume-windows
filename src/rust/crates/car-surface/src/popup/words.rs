//! Text shared by the popup, notification card and tray.
use car_machine::chars;
use car_machine::json::{Map, Str, Value};
use car_machine::scalar;
use car_words::l10n;

pub fn display_text(text: &Str) -> String {
    String::from_utf8_lossy(text.as_bytes()).into_owned()
}

pub fn display_value(value: &Value) -> String {
    match value {
        Value::Str(text) => display_text(text),
        other => quoted_value(other),
    }
}

pub fn quoted_value(value: &Value) -> String {
    match value {
        Value::Str(text) => quoted_text(text),
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().map(quoted_value).collect();
            format!("[{}]", parts.join(", "))
        }
        Value::Object(map) => {
            let parts: Vec<String> = map
                .iter()
                .map(|(key, item)| format!("{}: {}", quoted_text(key), quoted_value(item)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
        other => scalar::scalar_text(other),
    }
}

// Escape controls, separators and the historical subset of format characters.
fn unprintable(point: u32) -> bool {
    matches!(point,
        0..=0x1F | 0x7F..=0xA0 | 0xAD | 0x600..=0x605 | 0x61C | 0x6DD | 0x70F | 0x180E | 0x1680
        | 0x2000..=0x200F | 0x2028..=0x202F | 0x205F..=0x2064 | 0x2066..=0x206F | 0x3000 | 0xD800..=0xDFFF
        | 0xE000..=0xF8FF | 0xFEFF | 0xFFF9..=0xFFFB | 0xFFFE | 0xFFFF | 0xF0000..)
}

fn quoted_text(text: &Str) -> String {
    let has_single = text.code_points().any(|point| point == u32::from(b'\''));
    let has_double = text.code_points().any(|point| point == u32::from(b'"'));
    let quote = if has_single && !has_double { '"' } else { '\'' };
    let mut out = String::new();
    out.push(quote);
    for point in text.code_points() {
        match point {
            0x5C => out.push_str("\\\\"),
            0x09 => out.push_str("\\t"),
            0x0A => out.push_str("\\n"),
            0x0D => out.push_str("\\r"),
            _ if point == u32::from(quote) => {
                out.push('\\');
                out.push(quote);
            }
            _ if point == 0x20 => out.push(' '),
            _ if unprintable(point) => {
                if point < 0x100 {
                    out.push_str(&format!("\\x{point:02x}"));
                } else if point < 0x10000 {
                    out.push_str(&format!("\\u{point:04x}"));
                } else {
                    out.push_str(&format!("\\U{point:08x}"));
                }
            }
            _ => out.push(char::from_u32(point).unwrap_or('\u{fffd}')),
        }
    }
    out.push(quote);
    out
}

/// `say(strings, key, **fields)`: one string from `strings`, English (or the key) where it has no text for it, every
/// `{name}` given filled in, one after another.
pub fn say(strings: &Map, key: &str, fields: &[(&str, String)]) -> String {
    let mut value = match strings.get(key) {
        Some(Value::Str(text)) if !text.is_empty() => display_text(text),
        _ => l10n::text(key, l10n::DEFAULT, &[]).unwrap_or_else(|| key.to_owned()),
    };
    for (name, supplied) in fields {
        value = value.replace(&format!("{{{name}}}"), supplied);
    }
    value
}

/// `one_line(text, limit)`: a conversation name as a single, bounded line - `flat[:limit - 1]` and an ellipsis past
/// the limit, a slice end below zero counted from the end, as Python's is.
pub fn one_line(text: &Value, limit: i64) -> String {
    let source = display_value(text);
    let mut flat = String::new();
    for word in chars::split(&source) {
        if !flat.is_empty() {
            flat.push(' ');
        }
        flat.push_str(word);
    }
    let length = flat.chars().count() as i64;
    if length <= limit {
        return flat;
    }
    let mut end = limit - 1;
    if end < 0 {
        end = (length + end).max(0);
    }
    let kept: String = flat.chars().take(end.min(length) as usize).collect();
    format!("{kept}\u{2026}")
}

const LOCALE_PROBES: [&str; 4] = [
    "activity.monitoring",
    "popup.nothing",
    "action.pause",
    "popup.open_dashboard",
];

/// `locale_of(strings)`: which shipped catalog a vocabulary is; the language this process speaks (`current`) asked
/// first, and a catalog every probe matches ends the search.
pub fn locale_of(strings: &Map, current: &str) -> &'static str {
    if strings.is_empty() {
        return l10n::DEFAULT;
    }
    let first = l10n::LOCALES.iter().copied().find(|each| *each == current);
    let order = first.into_iter().chain(
        l10n::LOCALES
            .iter()
            .copied()
            .filter(|locale| Some(*locale) != first),
    );
    let (mut best, mut score) = (l10n::DEFAULT, -1i64);
    for locale in order {
        let table = l10n::catalog(locale);
        let found = LOCALE_PROBES
            .iter()
            .filter(|key| match (strings.get(**key), table.get(**key)) {
                (Some(Value::Str(text)), Some(expected)) => {
                    text.as_str() == Some(expected.as_str())
                }
                _ => false,
            })
            .count() as i64;
        if found > score {
            best = locale;
            score = found;
        }
        if found == LOCALE_PROBES.len() as i64 {
            break;
        }
    }
    best
}

/// `kept(strings)`: what keeps a value one left-to-right run in a sentence of the language `strings` speak.
pub fn kept(strings: &Map, current: &str) -> impl Fn(&str) -> String + use<> {
    let locale = locale_of(strings, current);
    move |value: &str| l10n::embedded_text(value, locale)
}

/// `vocabulary(language)`: the catalog a stored Interface language speaks, resolved as the watcher resolves it.
pub fn vocabulary(
    language: &Value,
    environ: l10n::Environ,
    windows: &dyn Fn() -> Vec<String>,
) -> Map {
    let chosen = match language {
        Value::Str(text) => text
            .as_str()
            .filter(|each| l10n::CHOICES.contains(each))
            .unwrap_or(l10n::SYSTEM),
        _ => l10n::SYSTEM,
    };
    let mut made = Map::new();
    for (key, value) in l10n::catalog(l10n::resolve(Some(chosen), environ, windows)) {
        made.insert(key.into(), Value::from(value));
    }
    made
}

impl crate::wire::Activity {
    pub(super) fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Waiting => ("waiting", "activity.waiting"),
            Self::Paused => ("paused", "activity.paused"),
            Self::Recovering => ("recovering", "activity.recovering"),
            Self::Checking => ("checking", "activity.checking"),
            Self::Monitoring => ("monitoring", "activity.monitoring"),
            Self::Attention => ("attention", "activity.attention"),
        }
    }
}
pub(super) fn tier_label(tier: &str) -> &'static str {
    match tier {
        "objection_window" => "choice.objection_window",
        "ask_first" => "choice.ask_first",
        "notify_only" => "choice.notify_only",
        _ => "choice.automatic",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines() {
        assert_eq!(one_line(&Value::from("  a \n b\t"), 120), "a b");
        assert_eq!(one_line(&Value::from("abcdef"), 4), "abc\u{2026}");
        let empty = Map::new();
        assert_eq!(say(&empty, "no.such.key", &[]), "no.such.key");
        assert_eq!(locale_of(&empty, "ko"), "en");
    }
}

/// Keep the age and percentages of a cached reading, even across a reset.
pub(super) fn current_resets(mut reading: Value, now: &Value) -> Value {
    use car_machine::pyval::Num;
    if let Value::Object(map) = &mut reading
        && let Some(Value::Array(windows)) = map.get_mut("windows")
        && let Some(now) = Num::of(now)
    {
        for window in windows {
            if let Value::Object(fields) = window
                && let Some(reset) = fields.get_mut("reset_at")
                && Num::of(reset).is_some_and(|t| t.as_f64() <= now.as_f64())
            {
                *reset = Value::Null;
            }
        }
    }
    reading
}
