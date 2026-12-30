//! Borrow the selected buckets in wire order. An invalid modern field precludes legacy fallback.

use super::*;
use car_machine::domain::states::EPOCH_USAGE;
use car_machine::json::{Int, NULL};
use car_machine::pyval;

pub(super) fn field<'a>(row: &'a Map, key: &str) -> &'a Value {
    row.get(key).unwrap_or(&NULL)
}

/// Whether Codex still permits the included usage, where it says so. It overrides only the spend cap, explicit account
/// limits still apply.
pub(super) fn permission(reply: &Map) -> Result<Option<bool>, ()> {
    match field(reply, "ordinaryUsageAllowed") {
        Bool(on) => Ok(Some(*on)),
        Null => Ok(None),
        _ => Err(()),
    }
}

pub(super) fn buckets(reply: &Map) -> impl Iterator<Item = (Bucket, &Value)> {
    let (modern, legacy) = match field(reply, "rateLimitsByLimitId") {
        Object(rows) if !rows.is_empty() => (Some(rows), None),
        Object(_) | Null => (
            None,
            Some(field(reply, "rateLimits")).filter(|row| !matches!(row, Null)),
        ),
        _ => (None, None),
    };
    modern
        .into_iter()
        .flatten()
        .map(|(name, value)| {
            let bucket = match name.as_str() {
                Some("codex") => Bucket::Codex,
                Some("premium") => Bucket::Premium,
                Some("legacy") => Bucket::Legacy,
                _ => Bucket::Other,
            };
            (bucket, value)
        })
        .chain(legacy.map(|value| (Bucket::Legacy, value)))
}

/// Ordered by strength so that a later clear bucket cannot cancel a restriction.
#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum Restriction {
    Clear,
    Unrecognized,
    Reported,
    Spending,
}

pub(super) fn restriction(row: &Map, allowed: bool) -> Option<Restriction> {
    let spending = match field(row, "spendControlReached") {
        Null | Bool(false) => false,
        Bool(true) => !allowed,
        _ => return None,
    };
    let reported = match field(row, "rateLimitReachedType") {
        Null => Restriction::Clear,
        Value::Str(kind) => match kind.as_str() {
            Some("rate_limit_reached") => Restriction::Reported,
            Some(
                "workspace_owner_credits_depleted"
                | "workspace_member_credits_depleted"
                | "workspace_owner_usage_limit_reached"
                | "workspace_member_usage_limit_reached",
            ) => Restriction::Spending,
            _ => Restriction::Unrecognized,
        },
        _ => return None,
    };
    if spending {
        return Some(Restriction::Spending);
    }
    if reported != Restriction::Clear {
        return Some(reported);
    }
    Some(
        if row.iter().all(|(name, value)| {
            if matches!(
                name.as_str(),
                Some(
                    "primary"
                        | "secondary"
                        | "limitId"
                        | "limitName"
                        | "planType"
                        | "credits"
                        | "rateLimitReachedType"
                        | "spendControlReached"
                )
            ) {
                return true;
            }
            let Object(window) = value else { return true };
            // A direct extra limit must be both readable and below exhaustion.
            !window.contains_key("usedPercent")
                || Window::read(window).is_ok_and(|item| item.is_some_and(|w| !w.exhausted()))
        }) {
            Restriction::Clear
        } else {
            Restriction::Unrecognized
        },
    )
}

/// The numeric fields of a directly exposed window, borrowed until output.
pub(super) struct Window<'a> {
    used: UsagePercent<'a>,
    minutes: Option<&'a Int>,
    reset: Option<i64>,
}

impl<'a> Window<'a> {
    pub(super) fn read(row: &'a Map) -> Result<Option<Self>, Fault> {
        let used = field(row, "usedPercent");
        let used = match used {
            Value::Int(n) => {
                if n.as_i64().is_none() {
                    pyval::is_finite(used)?;
                }
                if !positive(n) && n.as_i64() != Some(0) {
                    return Ok(None);
                }
                UsagePercent::Integer(n)
            }
            Value::Float(x) if x.is_finite() && *x >= 0.0 => UsagePercent::Float(*x),
            _ => return Ok(None),
        };
        let minutes = match field(row, "windowDurationMins") {
            Null => None,
            Value::Int(n) if positive(n) => Some(n),
            _ => return Ok(None),
        };
        let reset = match field(row, "resetsAt") {
            Null => None,
            Value::Int(n) => match n.as_i64() {
                Some(t) if (EPOCH_USAGE.0..=EPOCH_USAGE.1).contains(&t) => Some(t),
                _ => return Ok(None),
            },
            _ => return Ok(None),
        };
        Ok(Some(Self {
            used,
            minutes,
            reset,
        }))
    }

    pub(super) fn exhausted(&self) -> bool {
        match self.used {
            UsagePercent::Integer(n) => n.as_i64().is_none_or(|n| n >= 100),
            UsagePercent::Float(x) => x >= 100.0,
        }
    }

    pub(super) fn duration_label(&self) -> String {
        self.minutes
            .map_or_else(|| "unknownm".to_owned(), |n| format!("{n}m"))
    }

    pub(super) fn reset(&self) -> Option<i64> {
        self.reset
    }

    pub(super) fn project(self, bucket: Bucket, slot: WindowSlot) -> Value {
        let id = match bucket {
            Bucket::Codex => "codex",
            Bucket::Premium => "premium",
            Bucket::Other => "other",
            Bucket::Legacy => "legacy",
        };
        let used = match self.used {
            UsagePercent::Integer(n) => Value::Int(n.clone()),
            UsagePercent::Float(x) => Value::Float(x),
        };
        Object(
            [
                (Str::lit("bucket"), Value::lit(id)),
                (Str::lit("window"), Value::lit(slot_name(slot))),
                (Str::lit("used_percent"), used),
                (
                    Str::lit("window_minutes"),
                    self.minutes.cloned().map_or(Null, Value::Int),
                ),
                (Str::lit("reset_at"), self.reset.map_or(Null, Value::from)),
            ]
            .into_iter()
            .collect(),
        )
    }
}

fn positive(n: &Int) -> bool {
    n.as_u64().map_or_else(
        || n.as_i64().is_none() && !n.to_string().starts_with('-'),
        |n| n > 0,
    )
}

fn slot_name(slot: WindowSlot) -> &'static str {
    match slot {
        WindowSlot::Primary => "primary",
        WindowSlot::Secondary => "secondary",
    }
}

pub(super) fn exposed(row: &Map, slot: WindowSlot) -> Option<&Value> {
    row.get(slot_name(slot))
}

#[test]
fn every_bucket_survives_in_order() {
    let raw = car_machine::json::from_str(
        r#"{"rateLimitsByLimitId":{"premium":{},"other":[1]},"rateLimits":{}}"#,
    )
    .unwrap()
    .into_object()
    .unwrap();
    let mut limits = buckets(&raw);
    let (first, value) = limits.next().unwrap();
    assert_eq!(first, Bucket::Premium);
    assert!(matches!(value, Object(_)));
    let (second, odd) = limits.next().unwrap();
    assert_eq!(second, Bucket::Other);
    assert_eq!(odd, &Array(vec![Value::from(1)]));
    assert!(limits.next().is_none());
}
