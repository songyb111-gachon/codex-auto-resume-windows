//! The heartbeat keeps a bounded projection, independent of the availability decision.

use super::answer::checked_windows;
use super::{
    KEYS, MAX_TEXT, MAX_WINDOWS, UsageError, UsagePercent, UsageWindow, WEEK_MINUTES, field,
};
use crate::domain::record::NumberRef;
use crate::domain::states::{EPOCH_STORE, epoch};
use crate::json::Value::{self, Array, Float, Int, Object};
use crate::json::{Options, Str, to_string};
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

/// Finished readings borrow their original fields. Only the heartbeat always supplies a float.
#[derive(Clone, Copy, Debug)]
pub struct UsageReading<'a, T = f64> {
    source: &'a Value,
    read_at: T,
    windows: StoredWindows<'a>,
}

impl<'a> TryFrom<&'a Value> for UsageReading<'a> {
    type Error = UsageError<'a>;

    fn try_from(source: &'a Value) -> Result<Self, Self::Error> {
        Self::read(source, |at| match at {
            Float(x) if x.is_finite() => Some(*x),
            _ => None,
        })
    }
}

impl<'a> UsageReading<'a, NumberRef<'a>> {
    /// The selected meter keeps the original number, even outside the store epoch.
    pub fn meter(source: &'a Value) -> Result<Self, UsageError<'a>> {
        Self::read(source, Self::number)
    }

    fn number(at: &'a Value) -> Option<NumberRef<'a>> {
        match at {
            Int(n) => Some(NumberRef::Int(n)),
            Float(x) => Some(NumberRef::Float(*x)),
            _ => None,
        }
    }

    /// The finished status file checks key order and epoch before inspecting the windows.
    pub fn status(source: &'a Value) -> Result<Self, UsageError<'a>> {
        let Object(row) = source else {
            return Err(UsageError::Malformed(source));
        };
        if !row
            .keys()
            .map(Str::as_str)
            .eq([Some("read_at"), Some("windows")])
            || !epoch(&row["read_at"], EPOCH_STORE.0, EPOCH_STORE.1, false, true)
                .map_err(Fault::from_class)?
        {
            return Err(UsageError::Malformed(source));
        }
        Self::read(source, Self::number)
    }
}

impl<'a, T> UsageReading<'a, T> {
    fn read(
        source: &'a Value,
        time: impl FnOnce(&'a Value) -> Option<T>,
    ) -> Result<Self, UsageError<'a>> {
        let malformed = || UsageError::Malformed(source);
        let (Object(row), Some(at), Some(raw)) =
            (source, field(source, "read_at"), field(source, "windows"))
        else {
            return Err(malformed());
        };
        if row.len() != 2 {
            return Err(malformed());
        }
        let read_at = time(at).ok_or_else(malformed)?;
        let windows = StoredWindows::read(raw)?.ok_or_else(malformed)?;
        Ok(Self {
            source,
            read_at,
            windows,
        })
    }

    pub fn as_value(self) -> &'a Value {
        self.source
    }
    pub fn read_at(self) -> T {
        self.read_at
    }
    pub fn windows(self) -> StoredWindows<'a> {
        self.windows
    }
}
