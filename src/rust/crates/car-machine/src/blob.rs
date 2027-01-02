//! A BLOB in a JSON-shaped value: the bytes a SQLite column holds, as car-store's rows and car-codex's cells carry them.
//!
//! JSON has no type for bytes, so a BLOB is a one-key object of its bytes in hex (`{"\u0000bytes": "01"}`). Whoever asks
//! a cell for its truth, compares, binds or sorts it asks [`blob_bytes`] first: a BLOB is true where it holds a byte,
//! equals only the same bytes, binds back as a BLOB, and is neither a number nor a text.

use crate::json::{Map, Str, Value};

/// The key of a BLOB's value: it starts with a NUL, which no column name and no word of the product holds.
pub const BLOB_KEY: &str = "\u{0}bytes";

/// `bytes` as a cell's value.
pub fn blob(bytes: &[u8]) -> Value {
    let mut hex = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        hex.push(char::from_digit(u32::from(byte >> 4), 16).unwrap_or('0'));
        hex.push(char::from_digit(u32::from(byte & 15), 16).unwrap_or('0'));
    }
    let mut map = Map::with_capacity(1);
    map.insert(Str::new(BLOB_KEY), Value::from(hex.as_str()));
    Value::Object(map)
}

/// The bytes of a BLOB's value (`blob`), or None for any other value.
pub fn blob_bytes(value: &Value) -> Option<Vec<u8>> {
    let Value::Object(map) = value else {
        return None;
    };
    if map.len() != 1 {
        return None;
    }
    let Value::Str(hex) = map.get(BLOB_KEY)? else {
        return None;
    };
    let hex = hex.as_str()?;
    if hex.len() % 2 != 0 {
        return None;
    }
    (0..hex.len() / 2)
        .map(|at| u8::from_str_radix(hex.get(at * 2..at * 2 + 2)?, 16).ok())
        .collect()
}
