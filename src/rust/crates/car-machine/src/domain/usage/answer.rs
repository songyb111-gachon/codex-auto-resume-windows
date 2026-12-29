//! The allowlisted answer after Codex's modern and legacy replies have been resolved.

use super::{EPOCH_USAGE, KEYS, UsageError, field};
use crate::json::Int;
use crate::json::Value::{self, Array, Bool, Float, Int as Integer, Null, Object};
use crate::lax::Fault;
use crate::pyval::{is_finite, text};

/// Only public bucket names survive the server reply.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Bucket {
    Codex,
    Premium,
    Legacy,
    Other,
}

/// A directly exposed window's position within its bucket.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowSlot {
    Primary,
    Secondary,
}

/// A percentage keeps its integer precision or exact floating-point bits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UsagePercent<'a> {
    Integer(&'a Int),
    Float(f64),
}

/// A complete five-field window, including durations and percentages too large to store.
#[derive(Clone, Copy, Debug)]
pub struct UsageWindow<'a> {
    source: &'a Value,
    bucket: Bucket,
    slot: WindowSlot,
    used: UsagePercent<'a>,
    minutes: Option<&'a Int>,
    reset_at: Option<i64>,
}

fn nonnegative(n: &Int) -> bool {
    n.as_u64().is_some() || (n.as_i64().is_none() && !n.to_string().starts_with('-'))
}

impl<'a> UsageWindow<'a> {
    pub fn read(source: &'a Value) -> Result<Option<Self>, Fault> {
        let Object(row) = source else { return Ok(None) };
        if row.len() != KEYS.len() || !KEYS.iter().all(|key| row.contains_key(*key)) {
            return Ok(None);
        }
        let bucket = match text(&row["bucket"]) {
            Some("codex") => Bucket::Codex,
            Some("premium") => Bucket::Premium,
            Some("legacy") => Bucket::Legacy,
            Some("other") => Bucket::Other,
            _ => return Ok(None),
        };
        let slot = match text(&row["window"]) {
            Some("primary") => WindowSlot::Primary,
            Some("secondary") => WindowSlot::Secondary,
            _ => return Ok(None),
        };
        let used = match &row["used_percent"] {
            Integer(n) => {
                // The range check on a very large integer can fail before the duration is read.
                if n.as_i64().is_none() {
                    is_finite(&row["used_percent"])?;
                }
                if !nonnegative(n) {
                    return Ok(None);
                }
                UsagePercent::Integer(n)
            }
            Float(x) if x.is_finite() && *x >= 0.0 => UsagePercent::Float(*x),
            _ => return Ok(None),
        };
        let minutes = match &row["window_minutes"] {
            Null => None,
            Integer(n) if n.as_i64() != Some(0) && nonnegative(n) => Some(n),
            _ => return Ok(None),
        };
        let reset_at = match &row["reset_at"] {
            Null => None,
            Integer(n) => match n.as_i64() {
                Some(t) if (EPOCH_USAGE.0..=EPOCH_USAGE.1).contains(&t) => Some(t),
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        Ok(Some(Self {
            source,
            bucket,
            slot,
            used,
            minutes,
            reset_at,
        }))
    }

    pub fn as_value(self) -> &'a Value {
        self.source
    }
    pub fn bucket(self) -> Bucket {
        self.bucket
    }
    pub fn slot(self) -> WindowSlot {
        self.slot
    }
    pub fn used_percent(self) -> UsagePercent<'a> {
        self.used
    }
    pub fn minutes(self) -> Option<&'a Int> {
        self.minutes
    }
    pub fn reset_at(self) -> Option<i64> {
        self.reset_at
    }

    pub fn exhausted(self) -> bool {
        match self.used {
            UsagePercent::Integer(n) => n.as_i64().is_none_or(|n| n >= 100),
            UsagePercent::Float(x) => x >= 100.0,
        }
    }
}

/// Only a complete positive answer can supply this evidence.
///
/// ```compile_fail
/// use car_machine::domain::usage::{AvailableWindows, UsageDecision};
/// let free = UsageDecision::Available(AvailableWindows(&[]));
/// ```
#[derive(Clone, Copy, Debug)]
pub struct AvailableWindows<'a>(&'a [Value]);

impl<'a> AvailableWindows<'a> {
    pub fn windows(self) -> impl ExactSizeIterator<Item = UsageWindow<'a>> {
        checked_windows(self.0)
    }
}

/// A failed probe and a successful probe with an unknown snapshot count differently.
#[derive(Clone, Copy, Debug)]
pub enum UsageDecision<'a> {
    ProbeUnavailable,
    Unknown,
    NoExposedWindows,
    SpendOrCredits,
    Exhausted { reset_at: Option<i64> },
    Unattributed,
    Available(AvailableWindows<'a>),
}

/// A checked Codex answer borrows its ordered representation and never grants on partial data.
#[derive(Clone, Copy, Debug)]
pub struct UsageAnswer<'a> {
    source: &'a Value,
    decision: UsageDecision<'a>,
    windows: Option<&'a [Value]>,
}

pub(super) fn checked_windows(rows: &[Value]) -> impl ExactSizeIterator<Item = UsageWindow<'_>> {
    rows.iter().map(|row| {
        UsageWindow::read(row)
            .expect("checked percentage")
            .expect("checked window")
    })
}

impl<'a> UsageAnswer<'a> {
    pub fn as_value(self) -> &'a Value {
        self.source
    }
    pub fn decision(self) -> UsageDecision<'a> {
        self.decision
    }
    pub fn windows(self) -> Option<impl ExactSizeIterator<Item = UsageWindow<'a>>> {
        self.windows.map(checked_windows)
    }
}

impl<'a> TryFrom<&'a Value> for UsageAnswer<'a> {
    type Error = UsageError<'a>;

    fn try_from(source: &'a Value) -> Result<Self, Self::Error> {
        let malformed = || UsageError::Malformed(source);
        let Object(row) = source else {
            return Err(malformed());
        };
        let available = field(source, "available").ok_or_else(malformed)?;
        let reset = field(source, "reset_at").ok_or_else(malformed)?;
        let limit = field(source, "limit_type")
            .and_then(text)
            .ok_or_else(malformed)?;
        let reason = field(source, "reason")
            .and_then(text)
            .ok_or_else(malformed)?;
        let windows = match field(source, "windows") {
            None if row.len() == 4 => None,
            Some(Array(items)) if row.len() == 5 => Some(items.as_slice()),
            _ => return Err(malformed()),
        };
        let mut exhausted = false;
        let mut latest = Some(0);
        for item in windows.unwrap_or_default() {
            let window = UsageWindow::read(item)?.ok_or_else(malformed)?;
            if window.exhausted() {
                exhausted = true;
                latest = latest.zip(window.reset_at).map(|(a, b)| a.max(b));
            }
        }
        let decision = match (available, reset, limit, reason, windows) {
            (Null, Null, "unknown", "usage_probe_unavailable", None) => {
                UsageDecision::ProbeUnavailable
            }
            (Null, Null, "unknown", "usage_snapshot_unknown", None) => UsageDecision::Unknown,
            (Null, Null, "unknown", "usage_no_exposed_windows", Some([])) => {
                UsageDecision::NoExposedWindows
            }
            (Bool(false), Null, "spend_or_credits", "account_spend_or_credit_block", Some(_)) => {
                UsageDecision::SpendOrCredits
            }
            (
                Bool(false),
                _,
                _,
                "one_or_more_exposed_windows_exhausted_blocking_bucket_not_attributed",
                Some(rows),
            ) if exhausted && valid_exhaustion(rows, limit, reset, latest) => {
                UsageDecision::Exhausted { reset_at: latest }
            }
            (Bool(false), Null, "unattributed", "server_reports_rate_limit_reached", Some(_))
                if !exhausted =>
            {
                UsageDecision::Unattributed
            }
            (
                Bool(true),
                Null,
                "exposed_windows",
                "exposed_windows_available_specific_model_bucket_not_guaranteed",
                Some(rows),
            ) if !exhausted && !rows.is_empty() => UsageDecision::Available(AvailableWindows(rows)),
            _ => return Err(malformed()),
        };
        Ok(Self {
            source,
            decision,
            windows,
        })
    }
}

// The producer sorts and deduplicates the duration labels, including the suffix.
// Check both directions without collecting a second list of windows.
fn valid_exhaustion(rows: &[Value], limit: &str, reset: &Value, latest: Option<i64>) -> bool {
    match (reset, latest) {
        (Null, None) => {}
        (Integer(n), Some(t)) if n.as_i64() == Some(t) => {}
        _ => return false,
    }
    let blocked = || checked_windows(rows).filter(|window| window.exhausted());
    let matches = |window: UsageWindow, label: &str| match window.minutes {
        None => label == "unknownm",
        Some(n) => label.strip_suffix('m').is_some_and(|digits| {
            if let Some(minutes) = n.as_u64() {
                !digits.starts_with(['0', '+']) && digits.parse() == Ok(minutes)
            } else {
                digits == n.to_string()
            }
        }),
    };
    let mut previous = "";
    for label in limit.split(',') {
        if label <= previous || !blocked().any(|window| matches(window, label)) {
            return false;
        }
        previous = label;
    }
    blocked().all(|window| limit.split(',').any(|label| matches(window, label)))
}
