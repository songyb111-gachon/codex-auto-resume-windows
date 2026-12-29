use super::*;
use car_machine::domain::usage::{Bucket, UsageWindow};

/// Scripted and older readings can contain partial rows. Only the selected
/// fields are required there, at the point the caller actually uses them.
fn identify(window: &Value) -> Option<(Bucket, i64)> {
    if let Ok(Some(found)) = UsageWindow::read(window) {
        return Some((found.bucket(), found.minutes()?.as_i64()?));
    }
    let bucket = match car_machine::pyval::text(field(window, "bucket"))? {
        "codex" => Bucket::Codex,
        "legacy" => Bucket::Legacy,
        _ => return None,
    };
    let duration = field(window, "window_minutes");
    let minutes = [FIVE_HOUR, WEEKLY]
        .into_iter()
        .find(|n| crate::control::meter::num_eq(duration, *n))?;
    Some((bucket, minutes))
}

#[derive(Default)]
pub(super) struct Selected<'a> {
    pub five: Option<&'a Value>,
    pub weekly: Option<&'a Value>,
}

pub(super) fn select(windows: &Value) -> Result<Selected<'_>, &'static str> {
    let items = match windows {
        Value::Array(items) => items,
        Value::Object(_) | Value::Str(_) => return Ok(Selected::default()),
        other if !sql::truthy(other) => return Ok(Selected::default()),
        _ => return Err("TypeError"),
    };
    let mut current = Selected::default();
    let mut legacy = Selected::default();
    for window in items {
        let Some((bucket, minutes)) = identify(window) else {
            continue;
        };
        let pair = match bucket {
            Bucket::Codex => &mut current,
            Bucket::Legacy => &mut legacy,
            _ => continue,
        };
        match minutes {
            FIVE_HOUR => pair.five.get_or_insert(window),
            WEEKLY => pair.weekly.get_or_insert(window),
            _ => continue,
        };
    }
    Ok(if current.five.is_some() {
        current
    } else if legacy.five.is_some() {
        legacy
    } else {
        Selected::default()
    })
}
