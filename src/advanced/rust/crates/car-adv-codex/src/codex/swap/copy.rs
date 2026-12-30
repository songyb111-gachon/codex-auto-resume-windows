//! The sign-in a switch put in, as its intent knows it.

use car_machine::json::Value;

use crate::profiles::{bytes_value, value_bytes};

/// What a put-in is known by: the bytes a switch put there, the intent's digest of them, or anything else an intent
/// file held (which no file in place ever is).
#[derive(Clone, PartialEq)]
pub enum Copy {
    Bytes(Vec<u8>),
    Digest(Value),
    Other(Value),
}

/// A copy is a person's sign-in: only which kind it is may be printed.
impl std::fmt::Debug for Copy {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Copy::Bytes(_) => "Bytes",
            Copy::Digest(_) => "Digest",
            Copy::Other(_) => "Other",
        })
    }
}

impl Copy {
    /// A profile's `auth` (bytes, carried as a list of numbers).
    pub(super) fn auth(value: &Value) -> Copy {
        Copy::Bytes(value_bytes(value).unwrap_or_default())
    }

    /// The intent's `put_in`: None where it has none.
    pub(super) fn kept(value: &Value) -> Option<Copy> {
        match value {
            Value::Null => None,
            Value::Str(_) => Some(Copy::Digest(value.clone())),
            other => Some(Copy::Other(other.clone())),
        }
    }

    pub(super) fn value(&self) -> Value {
        match self {
            Copy::Bytes(data) => bytes_value(data),
            Copy::Digest(found) | Copy::Other(found) => found.clone(),
        }
    }
}
