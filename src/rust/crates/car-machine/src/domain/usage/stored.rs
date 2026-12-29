//! The heartbeat keeps a bounded projection, independent of the availability decision.

use super::answer::checked_windows;
use super::{KEYS, MAX_TEXT, MAX_WINDOWS, UsagePercent, UsageWindow, WEEK_MINUTES, field};
use crate::json::Value::{Array, Float, Object};
use crate::json::{Options, Str, Value, to_string};
use crate::lax::Fault;

/// One to eight complete windows within the heartbeat's numeric limits.
#[derive(Clone, Copy, Debug)]
pub struct StoredWindows<'a> {
    source: &'a Value,
    rows: &'a [Value],
}

impl<'a> StoredWindows<'a> {
    pub fn read(source: &'a Value) -> Result<Option<Self>, Fault> {
        let Array(rows) = source else { return Ok(None) };
        if rows.is_empty() || rows.len() > MAX_WINDOWS {
            return Ok(None);
        }
        for row in rows {
            let Some(window) = UsageWindow::read(row)? else {
                return Ok(None);
            };
            let fits = match window.used_percent() {
                UsagePercent::Integer(n) => n.as_i64().is_some_and(|n| n <= 10_000),
                UsagePercent::Float(x) => x <= 10_000.0,
            };
            if !fits
                || window
                    .minutes()
                    .is_some_and(|duration| duration.as_i64().is_none_or(|n| n > 10 * WEEK_MINUTES))
            {
                return Ok(None);
            }
        }
        Ok(Some(Self { source, rows }))
    }

    pub fn as_value(self) -> &'a Value {
        self.source
    }

    pub fn windows(self) -> impl ExactSizeIterator<Item = UsageWindow<'a>> {
        checked_windows(self.rows)
    }

    // Only the output boundary needs owned rows, in the heartbeat's key order.
    pub(super) fn ordered(self) -> Vec<Value> {
        self.rows
            .iter()
            .map(|item| {
                let Object(row) = item else {
                    unreachable!("checked window")
                };
                Object(
                    KEYS.iter()
                        .map(|&key| (Str::lit(key), row[key].clone()))
                        .collect(),
                )
            })
            .collect()
    }

    pub fn encode(self) -> Result<Option<String>, Fault> {
        let options = Options::new().separators(",", ":");
        let written = to_string(&Array(self.ordered()), &options)
            .map_err(|_| Fault::from_class("ValueError"))?;
        Ok((written.chars().count() <= MAX_TEXT).then_some(written))
    }
}

/// The heartbeat's status projection always has a finite floating-point time and stored windows.
#[derive(Clone, Copy, Debug)]
pub struct UsageReading<'a> {
    source: &'a Value,
    read_at: f64,
    windows: StoredWindows<'a>,
}

impl<'a> TryFrom<&'a Value> for UsageReading<'a> {
    type Error = &'a Value;

    fn try_from(source: &'a Value) -> Result<Self, Self::Error> {
        let Object(row) = source else {
            return Err(source);
        };
        let Some(Float(read_at)) = field(source, "read_at") else {
            return Err(source);
        };
        if row.len() != 2 || !read_at.is_finite() {
            return Err(source);
        }
        let windows = StoredWindows::read(field(source, "windows").ok_or(source)?)
            .ok()
            .flatten()
            .ok_or(source)?;
        Ok(Self {
            source,
            read_at: *read_at,
            windows,
        })
    }
}

impl<'a> UsageReading<'a> {
    pub fn as_value(self) -> &'a Value {
        self.source
    }
    pub fn read_at(self) -> f64 {
        self.read_at
    }
    pub fn windows(self) -> StoredWindows<'a> {
        self.windows
    }
}
