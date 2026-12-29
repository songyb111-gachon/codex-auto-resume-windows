//! Bounded decoding shared by the two Windows PowerShell records.
use super::{Fault, Result};
use car_machine::json;

pub(super) fn input(bytes: &[u8], limit: u32) -> Result<(&[u8], usize)> {
    if bytes.len() > limit as usize {
        return Err(Fault::Damaged);
    }
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    Ok((bytes, members(bytes)))
}

fn members(bytes: &[u8]) -> usize {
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
    count
}

// Only a future format has an unknown number of nested fields. In that
// case compare with the decoded document, where duplicate keys collapsed.
pub(super) fn newer(bytes: &[u8], number: u64) -> Fault {
    if let Ok(document) = json::from_slice_bounded(bytes, 5)
        && let Ok(unique) = json::to_string(&document, &json::Options::wire())
        && members(bytes) == members(unique.as_bytes())
    {
        Fault::Newer(number)
    } else {
        Fault::Damaged
    }
}

pub(super) fn version(bytes: &[u8], number: u64) -> Result<()> {
    match number {
        0 => Err(Fault::Damaged),
        1 => Ok(()),
        v => Err(newer(bytes, v)),
    }
}

// ConvertTo-Json uses EscapeHtml for these strings.
pub(super) fn quote(value: &str) -> String {
    let quoted = json::to_string(&value.into(), &json::Options::wire()).expect("string");
    quoted
        .replace('\'', r"\u0027")
        .replace('&', r"\u0026")
        .replace('<', r"\u003c")
        .replace('>', r"\u003e")
        .replace('\u{85}', r"\u0085")
        .replace('\u{2028}', r"\u2028")
        .replace('\u{2029}', r"\u2029")
}
