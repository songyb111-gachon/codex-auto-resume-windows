//! What a send came to, and what the checks of the engine file found.

use super::*;

/// The answer of one send. Only [`Receipt::NotStarted`] permits another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Receipt {
    Accepted {
        queue_id: String,
    },
    NotStarted(&'static str),
    Unknown {
        code: &'static str,
        /// What the unconfirmed answer looked like.
        detail: Option<&'static str>,
        exit: Option<i64>,
    },
}

impl Receipt {
    pub(super) fn unknown(code: &'static str) -> Receipt {
        Receipt::Unknown {
            code,
            detail: None,
            exit: None,
        }
    }

    pub(super) fn unconfirmed(detail: &'static str, exit: Option<i64>) -> Receipt {
        Receipt::Unknown {
            code: "queue_response_unconfirmed",
            detail: Some(detail),
            exit,
        }
    }

    pub fn to_map(&self) -> Map {
        let mut pairs = Vec::new();
        match self {
            Receipt::Accepted { queue_id } => {
                pairs.push(("outcome", Value::from("accepted")));
                pairs.push(("queue_id", Value::from(queue_id.as_str())));
            }
            Receipt::NotStarted(code) => {
                pairs.push(("outcome", Value::from("not_started")));
                pairs.push(("error_code", Value::from(*code)));
            }
            Receipt::Unknown { code, detail, exit } => {
                pairs.push(("outcome", Value::from("unknown")));
                pairs.push(("error_code", Value::from(*code)));
                if let Some(detail) = detail {
                    pairs.push(("receipt_detail", Value::from(*detail)));
                }
                if let Some(exit) = exit {
                    pairs.push(("exit_code", Value::from(*exit)));
                }
            }
        }
        object(pairs).into_object().unwrap_or_default()
    }
}

/// The checks of an engine file, with the version and the stamp they were made on. Each word is one of [`PASS`],
/// [`FAIL`] and [`UNAVAILABLE`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineChecks {
    pub official_location: &'static str,
    pub version_runs: &'static str,
    pub queue_flags: &'static str,
    pub version: Option<String>,
    /// The file's size and when it was written.
    pub signature: Option<(u64, u64)>,
}

impl EngineChecks {
    /// Nothing asked yet, of a file outside the official folder.
    pub(super) const REFUSED: EngineChecks = EngineChecks {
        official_location: FAIL,
        version_runs: UNAVAILABLE,
        queue_flags: UNAVAILABLE,
        version: None,
        signature: None,
    };

    /// The stamp as a report names it.
    pub(crate) fn signature_value(&self) -> Option<Value> {
        let (size, written) = self.signature?;
        Some(Value::Array(vec![
            Value::from(size as i64),
            Value::from(written as i64),
        ]))
    }

    pub fn to_map(&self) -> Map {
        let signature = self.signature_value().unwrap_or(Value::Null);
        object(vec![
            ("official_location", Value::from(self.official_location)),
            ("version_runs", Value::from(self.version_runs)),
            ("queue_flags", Value::from(self.queue_flags)),
            (
                "version",
                self.version.as_deref().map_or(Value::Null, Value::from),
            ),
            ("signature", signature),
        ])
        .into_object()
        .unwrap_or_default()
    }
}
