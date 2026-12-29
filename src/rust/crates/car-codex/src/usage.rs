//! Codex usage replies expose only public buckets and numeric windows.

mod labels;
mod wire;

use car_machine::domain::usage::{
    Bucket, UsageAnswer, UsageError, UsagePercent, UsageReply, WindowSlot,
};
use car_machine::json::Value::{self, Array, Bool, Null, Object};
use car_machine::json::{Map, Str};
use car_machine::lax::{Fault, FaultKind};
use car_machine::pyval::Py;
use wire::{Restriction, Window};

/// Only a completely understood nonempty set of windows permits availability.
enum Outcome {
    Unknown,
    NamedEmpty,
    Spending,
    Exhausted { reset: Option<i64>, kinds: String },
    Reported,
    OrdinaryBlocked,
    Available,
}

impl Outcome {
    fn write(self, windows: Vec<(Bucket, WindowSlot, Window<'_>)>) -> Value {
        let include_windows = !matches!(self, Self::Unknown);
        let (available, reset, limit, reason) = match self {
            Self::Unknown => (Null, Null, Str::lit("unknown"), "usage_snapshot_unknown"),
            Self::NamedEmpty => (Null, Null, Str::lit("unknown"), "usage_no_exposed_windows"),
            Self::Spending => (
                Bool(false),
                Null,
                Str::lit("spend_or_credits"),
                "account_spend_or_credit_block",
            ),
            Self::Exhausted { reset, kinds } => (
                Bool(false),
                reset.map_or(Null, Into::into),
                kinds.into(),
                "one_or_more_exposed_windows_exhausted_blocking_bucket_not_attributed",
            ),
            Self::Reported => (
                Bool(false),
                Null,
                Str::lit("unattributed"),
                "server_reports_rate_limit_reached",
            ),
            Self::OrdinaryBlocked => (
                Bool(false),
                Null,
                Str::lit("unattributed"),
                "server_reports_ordinary_usage_blocked",
            ),
            Self::Available => (
                Bool(true),
                Null,
                Str::lit("exposed_windows"),
                "exposed_windows_available_specific_model_bucket_not_guaranteed",
            ),
        };
        let mut row = Map::with_capacity(5);
        row.insert(Str::lit("available"), available);
        row.insert(Str::lit("reset_at"), reset);
        row.insert(Str::lit("limit_type"), limit.into());
        row.insert(Str::lit("reason"), Value::lit(reason));
        if include_windows {
            row.insert(Str::lit("windows"), project(windows));
        }
        Object(row)
    }
}

/// The normalized reply owns only the public fields and can outlive the server document.
pub fn usage_reply(value: &Value) -> Result<UsageReply, Fault> {
    let mut windows = Vec::new();
    let outcome = match value {
        Object(reply) => decide(reply, &mut windows, true)?,
        _ => Outcome::Unknown,
    };
    Ok(UsageReply(outcome.write(windows)))
}

fn project(windows: Vec<(Bucket, WindowSlot, Window<'_>)>) -> Value {
    Array(
        windows
            .into_iter()
            .map(|(bucket, slot, window)| window.project(bucket, slot))
            .collect(),
    )
}

/// Reset credits read the exposed numbers independently of permission to spend.
pub fn credit_windows(value: &Value) -> Result<Option<Vec<Value>>, Fault> {
    let Object(reply) = value else {
        return Ok(None);
    };
    let mut windows = Vec::new();
    let outcome = decide(reply, &mut windows, false)?;
    if matches!(outcome, Outcome::Unknown) {
        return Ok(None);
    }
    let rows = project(windows);
    if car_machine::domain::usage::StoredWindows::read(&rows)?.is_some() {
        Ok(rows.into_array().ok())
    } else {
        Ok(None)
    }
}

/// The checked answer borrows the caller's output, independent of the server document.
pub fn usage_answer<'a>(value: &Value, output: &'a mut Value) -> Result<UsageAnswer<'a>, Fault> {
    *output = usage_reply(value)?.0;
    UsageAnswer::try_from(&*output).map_err(|error| match error {
        UsageError::Malformed(_) => Fault::new(FaultKind::InvalidValue, ""),
        UsageError::Fault(fault) => fault,
    })
}

fn decide<'a>(
    reply: &'a Map,
    windows: &mut Vec<(Bucket, WindowSlot, Window<'a>)>,
    check_permission: bool,
) -> Result<Outcome, Fault> {
    // Permission overrides only the spend cap. Explicit account limits still apply.
    let permission = if check_permission {
        match wire::field(reply, "ordinaryUsageAllowed") {
            Bool(on) => Some(*on),
            Null => None,
            _ => return Ok(Outcome::Unknown),
        }
    } else {
        None
    };
    let mut buckets = wire::buckets(reply).peekable();
    let mut named = buckets.peek().is_some();
    let mut restriction = Restriction::Clear;
    let mut kinds = Vec::new();
    let mut latest = Some(0);
    for (bucket, raw) in buckets {
        let Object(row) = raw else {
            return Ok(Outcome::Unknown);
        };
        let Some(limit) = wire::restriction(row, permission == Some(true)) else {
            return Ok(Outcome::Unknown);
        };
        restriction = restriction.max(limit);
        for slot in [WindowSlot::Primary, WindowSlot::Secondary] {
            let Some(raw) = wire::exposed(row, slot) else {
                named = false;
                continue;
            };
            if matches!(raw, Null) {
                continue;
            }
            let Object(fields) = raw else {
                return Ok(Outcome::Unknown);
            };
            let Some(window) = Window::read(fields)? else {
                return Ok(Outcome::Unknown);
            };
            if window.exhausted() {
                latest = latest.zip(window.reset()).map(|(a, b)| a.max(b));
                kinds.push(window.duration_label());
            }
            windows.push((bucket, slot, window));
        }
    }

    // Validate all exposed slots before acting on any block. A proven block
    // survives uncertainty about other limits, but availability never does.
    Ok(if restriction == Restriction::Spending {
        Outcome::Spending
    } else if !kinds.is_empty() {
        Outcome::Exhausted {
            reset: latest,
            kinds: labels::join(kinds),
        }
    } else if restriction == Restriction::Reported {
        Outcome::Reported
    } else if permission == Some(false) {
        Outcome::OrdinaryBlocked
    } else if windows.is_empty() && named {
        Outcome::NamedEmpty
    } else if restriction == Restriction::Clear && !windows.is_empty() {
        Outcome::Available
    } else {
        Outcome::Unknown
    })
}

/// Existing callers take ownership of the same ordered object.
pub fn parse_usage(value: &Value) -> Py<Map> {
    usage_reply(value)
        .map_err(|fault| fault.class())?
        .0
        .into_object()
        .map_err(|_| FaultKind::InvalidValue.class())
}
