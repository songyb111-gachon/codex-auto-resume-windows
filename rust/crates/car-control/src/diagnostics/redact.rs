//! What a diagnostics bundle hides, and how: ids become aliases valid only inside the one bundle, and paths, the
//! Windows user name and e-mail addresses are replaced.
//!
//! Find redactions on the original text so replacing a name, address or id cannot hide part of another match.

use car_codex::refold;
use car_machine::json::{Map, Str, Value};
use car_machine::pytext::py_str;
use car_policy::classify::text::is_word;

use crate::layer::Control;

/// `ids.INTERRUPTION_ID_LENGTH`.
const KEY_LONGEST: usize = 64;
const UUID_GROUPS: [usize; 5] = [8, 4, 4, 4, 12];

/// `Redactor`: aliases and replacements for one bundle. The key never leaves it.
pub struct Redactor {
    pub(super) key: Vec<u8>,
    pub(super) user: Option<String>,
}

fn word_at(chars: &[char], at: usize) -> bool {
    chars.get(at).is_some_and(|c| is_word(*c as u32))
}

/// `\b` before position `at`.
fn boundary(chars: &[char], at: usize) -> bool {
    let before = at > 0 && word_at(chars, at - 1);
    before != word_at(chars, at)
}

fn hex_any_case(c: char) -> bool {
    c.is_ascii_hexdigit()
}

fn hex_lower(c: char) -> bool {
    c.is_ascii_digit() || ('a'..='f').contains(&c)
}

/// Keep positions in the original line. For instance a mailbox can contain the Windows
/// name, and both can occur inside a path.
fn matches(
    chars: &[char],
    spans: &mut Vec<(usize, usize, String)>,
    matcher: impl Fn(&[char], usize) -> Option<usize>,
    replace: impl Fn(&[char]) -> String,
) {
    let mut at = 0;
    while at < chars.len() {
        if let Some(end) = matcher(chars, at) {
            spans.push((at, end, replace(&chars[at..end])));
            at = end;
        } else {
            at += 1;
        }
    }
}

/// `UUID_RE`: `\b` + the UUID's groups of either case + `\b`.
fn uuid_at(chars: &[char], at: usize) -> Option<usize> {
    if !boundary(chars, at) {
        return None;
    }
    let mut end = at;
    for (index, size) in UUID_GROUPS.iter().enumerate() {
        if index > 0 {
            if chars.get(end) != Some(&'-') {
                return None;
            }
            end += 1;
        }
        for _ in 0..*size {
            if !chars.get(end).is_some_and(|c| hex_any_case(*c)) {
                return None;
            }
            end += 1;
        }
    }
    boundary(chars, end).then_some(end)
}

/// `KEY_RE`: `\b[0-9a-f]{12,64}\b`, the longest that ends at a boundary.
fn key_at(chars: &[char], at: usize) -> Option<usize> {
    if !boundary(chars, at) {
        return None;
    }
    let run = chars[at..].iter().take_while(|c| hex_lower(**c)).count();
    (12..=run.min(KEY_LONGEST))
        .rev()
        .map(|length| at + length)
        .find(|end| boundary(chars, *end))
}

fn email_local(c: char) -> bool {
    c.is_ascii_alphanumeric() || "._%+'-".contains(c)
}

fn email_domain(c: char) -> bool {
    c.is_ascii_alphanumeric() || ".-".contains(c)
}

/// `EMAIL_RE`: `[A-Za-z0-9._%+'-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}`, backtracking as `re` does.
fn email_at(chars: &[char], at: usize) -> Option<usize> {
    let local = chars[at..].iter().take_while(|c| email_local(**c)).count();
    for split in (1..=local).rev() {
        if chars.get(at + split) != Some(&'@') {
            continue;
        }
        let start = at + split + 1;
        let domain = chars[start..]
            .iter()
            .take_while(|c| email_domain(**c))
            .count();
        for length in (1..=domain).rev() {
            let dot = start + length;
            if chars.get(dot) != Some(&'.') {
                continue;
            }
            let letters = chars[dot + 1..]
                .iter()
                .take_while(|c| c.is_ascii_alphabetic())
                .count();
            if letters >= 2 {
                return Some(dot + 1 + letters);
            }
        }
    }
    None
}

fn path_lead(chars: &[char], at: usize) -> Option<usize> {
    match chars[at..] {
        [letter, ':', '\\' | '/', ..] if letter.is_ascii_alphabetic() => Some(3),
        ['\\', '\\', ..] | ['/', '/', ..] => Some(2),
        _ => None,
    }
}

/// Whether what follows the apostrophe at `at` can follow a closing quote.
fn ends_quote(chars: &[char], at: usize) -> bool {
    chars
        .get(at + 1)
        .is_none_or(|next| next.is_whitespace() || ":,;.)]}|".contains(*next))
}

/// Whether the apostrophe at `at` closes a path. One within a component is legal: O'Neil, but also
/// Users' Files, which only what comes after it tells from a closing quote.
fn closes(chars: &[char], at: usize) -> bool {
    if !ends_quote(chars, at) {
        return false;
    }
    for later in at + 1..chars.len() {
        let c = chars[later];
        let before = chars[later - 1];
        let opens = before.is_whitespace() || "'\"([{=,:;".contains(before);
        if matches!(c, '\r' | '\n' | '"')
            || (opens && (c == '\'' || path_lead(chars, later).is_some()))
        {
            return true;
        }
        if matches!(c, '\\' | '/') || (c == '\'' && ends_quote(chars, later)) {
            return false;
        }
    }
    true
}

/// A space can be part of any component, even the last one. In an unquoted path
/// prefer losing extra prose to exposing a suffix. A colon followed by whitespace
/// introduces an error message, unlike the drive colon in an extended path.
fn path_at(chars: &[char], at: usize) -> Option<usize> {
    let mut end = at + path_lead(chars, at)?;
    let quote = at
        .checked_sub(1)
        .map(|i| chars[i])
        .filter(|c| matches!(c, '"' | '\''));
    while let Some(&c) = chars.get(end) {
        if matches!(c, '\r' | '\n') {
            break;
        }
        if let Some(q) = quote {
            if c == q && (q == '"' || closes(chars, end)) {
                break;
            }
        } else if matches!(c, '"' | '<' | '>' | '|' | '\t')
            || (c == ':' && chars.get(end + 1).is_some_and(|c| c.is_whitespace()))
            || (c == ' ' && path_lead(chars, end + 1).is_some())
        {
            break;
        }
        end += 1;
    }
    Some(end)
}

impl Redactor {
    /// `Redactor()`: a key of 16 random bytes, and the Windows user name when it is three characters or more.
    pub fn new(control: &Control) -> Redactor {
        let user = control.host.environ("USERNAME").unwrap_or_default();
        Redactor {
            key: control.host.token_bytes(16),
            user: (user.chars().count() >= 3).then_some(user),
        }
    }

    /// `Redactor()` whose key is `key` (the bundle's own, handed to `checkup.for_bundle`'s check): no random bytes
    /// are asked for.
    pub fn with_key(control: &Control, key: &[u8]) -> Redactor {
        let user = control.host.environ("USERNAME").unwrap_or_default();
        Redactor {
            key: key.to_vec(),
            user: (user.chars().count() >= 3).then_some(user),
        }
    }

    pub fn key(&self) -> &[u8] {
        &self.key
    }

    /// `alias(value, prefix)`.
    pub fn alias(&self, value: &Value, prefix: &str) -> String {
        let mut data = self.key.clone();
        data.extend_from_slice(py_str(value).to_lowercase().as_bytes());
        let digest = car_machine::hash::hex(&car_machine::hash::sha256(&data));
        format!("{prefix}-{}", &digest[..8])
    }

    pub(super) fn alias_text(&self, value: &str, prefix: &str) -> String {
        self.alias(&Value::from(value), prefix)
    }

    /// `text(value)`: a log line or any other text, redacted.
    pub fn text(&self, value: &str) -> String {
        let chars: Vec<char> = value.chars().collect();
        let mut spans = Vec::new();
        if let Some(user) = &self.user {
            let points = refold::points(value);
            matches(
                &chars,
                &mut spans,
                |_, at| refold::literal(&points, at, user),
                |_| "<user>".into(),
            );
        }
        matches(&chars, &mut spans, path_at, |_| "<path>".into());
        matches(&chars, &mut spans, email_at, |_| "<email>".into());
        matches(&chars, &mut spans, uuid_at, |s| {
            self.alias_text(&s.iter().collect::<String>(), "thread")
        });
        matches(&chars, &mut spans, key_at, |s| {
            self.alias_text(&s.iter().collect::<String>(), "record")
        });

        // Keep the outer replacement and suppress the union of overlapping matches.
        spans.sort_by_key(|&(start, end, _)| (start, std::cmp::Reverse(end)));
        let mut out = String::new();
        let mut cursor = 0;
        for (start, end, replacement) in spans {
            if start >= cursor {
                out.extend(&chars[cursor..start]);
                out.push_str(&replacement);
            }
            cursor = cursor.max(end);
        }
        out.extend(&chars[cursor..]);
        out
    }

    /// `_redacted(value, redact)`: a plug's fields with every word in them - keys too - redacted.
    pub fn redacted(&self, value: &Value) -> Value {
        match value {
            Value::Str(text) => Value::from(self.text(&text.as_str().map_or_else(
                || String::from_utf8_lossy(text.as_bytes()).into_owned(),
                str::to_owned,
            ))),
            Value::Array(items) => {
                Value::Array(items.iter().map(|item| self.redacted(item)).collect())
            }
            Value::Object(map) => {
                let mut out = Map::new();
                for (key, item) in map {
                    let key = self.text(&key.as_str().map_or_else(
                        || String::from_utf8_lossy(key.as_bytes()).into_owned(),
                        str::to_owned,
                    ));
                    out.insert(Str::from(key), self.redacted(item));
                }
                Value::Object(out)
            }
            other => other.clone(),
        }
    }
}
