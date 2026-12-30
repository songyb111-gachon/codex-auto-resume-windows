//! `ui/words.py`: words every surface writes the same way: a remaining time, and the usage reading's sentences.
//!
//! Locale-neutral where it can be: digits and a colon read the same in every language. The sentences that are
//! not (the usage line) are said through `say`, the catalog lookup the caller holds (`l10n::text` in a locale), so
//! the popup, the window and the panel say one example one way (`tests/test_usage_reading.py`).

use std::cmp::Ordering;

use car_machine::chars;
use car_machine::json::{Int, Value};
use car_machine::lax::FaultKind;
use car_machine::pyval::{Num, compare, minus, truthy};
use car_machine::scalar;

/// An answer, or why the value it was asked for is none.
pub type Read<T> = Result<T, FaultKind>;

/// `say(key, **fields)`: one sentence of the catalog, formatted. Fields keep the order the sentence is filled in.
pub type Say<'a> = &'a dyn Fn(&str, &[(&str, String)]) -> String;

/// A moment as the clock shows it where the person is: year, month, day, hour, minute.
pub type Tm = (i64, i64, i64, i64, i64);

pub const WEEK_MINUTES: i64 = 7 * 24 * 60;
/// At or under this much left a window reads as a warning.
pub const LOW_LEFT: i64 = 10;

/// A whole number from zero up, of any size, as its decimal digits (`"0"` for zero): a duration of 1e300 seconds shows
/// every one of its digits of hours.
pub struct Whole(String);

impl Whole {
    /// The whole number in `value`, zero for a negative one: a switch as 0 or 1, a float truncated toward zero (NaN is
    /// no number, an infinity past every one), a text as [`scalar::parse_int`] reads it; anything else is refused.
    pub fn of(value: &Value) -> Read<Whole> {
        let (negative, digits) = match value {
            Value::Bool(on) => (false, u8::from(*on).to_string()),
            Value::Int(int) => {
                let text = int.to_string();
                match text.strip_prefix('-') {
                    Some(rest) => (true, rest.to_owned()),
                    None => (false, text),
                }
            }
            Value::Float(x) => return Self::from_float(*x),
            Value::Str(text) => {
                let text = text.as_str().ok_or(FaultKind::InvalidValue)?;
                scalar::parse_int(text, 10).ok_or(FaultKind::InvalidValue)?;
                let digits: String = text
                    .chars()
                    .filter_map(|c| chars::decimal_value(c).and_then(|d| char::from_digit(d, 10)))
                    .collect();
                let negative = chars::strip(text).starts_with('-');
                (negative, digits)
            }
            _ => return Err(FaultKind::WrongKind),
        };
        let digits = digits.trim_start_matches('0');
        Ok(Whole(if negative || digits.is_empty() {
            "0".to_owned()
        } else {
            digits.to_owned()
        }))
    }

    fn from_float(x: f64) -> Read<Whole> {
        if x.is_nan() {
            return Err(FaultKind::InvalidValue);
        }
        if x.is_infinite() {
            return Err(FaultKind::NumberOverflow);
        }
        // The exact whole digits, truncated and never below zero.
        let digits = format!("{:.0}", x.trunc().abs());
        Ok(Whole(if x.is_sign_negative() {
            "0".to_owned()
        } else {
            digits
        }))
    }

    /// The value, where it fits a u64.
    fn small(&self) -> Option<u64> {
        self.0.parse().ok()
    }

    /// `divmod(self, by)`.
    fn divmod(&self, by: u64) -> (Whole, u64) {
        let mut quotient = String::with_capacity(self.0.len());
        let mut rest: u128 = 0;
        for digit in self.0.bytes() {
            rest = rest * 10 + u128::from(digit - b'0');
            let place = rest / u128::from(by);
            rest %= u128::from(by);
            if !(quotient.is_empty() && place == 0) {
                quotient.push(char::from(b'0' + place as u8));
            }
        }
        if quotient.is_empty() {
            quotient.push('0');
        }
        (Whole(quotient), rest as u64)
    }
}

/// `countdown(seconds)`: a short, locale-neutral duration: `45s`, `12:04`, `3:05:00`.
pub fn countdown(seconds: &Value) -> Read<String> {
    Ok(countdown_whole(Whole::of(seconds)?))
}

fn countdown_whole(seconds: Whole) -> String {
    let (hours, rest) = seconds.divmod(3600);
    let (minutes, secs) = (rest / 60, rest % 60);
    if hours.0 != "0" {
        format!("{}:{minutes:02}:{secs:02}", hours.0)
    } else if minutes > 0 {
        format!("{minutes}:{secs:02}")
    } else {
        format!("{secs}s")
    }
}

/// `age(seconds, say)`: how long ago, in the largest unit that is not zero.
pub fn age(total: Whole, say: Say) -> String {
    let Some(small) = total.small() else {
        // Past a u64 only the days are named.
        let count = say("time.days", &[("n", total.divmod(86400).0.0)]);
        return say("time.ago", &[("time", count)]);
    };
    if small < 5 {
        return say("time.just_now", &[]);
    }
    for (limit, key, unit) in [
        (Some(60), "time.seconds", 1),
        (Some(3600), "time.minutes", 60),
        (Some(86400), "time.hours", 3600),
        (None, "time.days", 86400),
    ] {
        if limit.is_none_or(|limit| small < limit) {
            let count = say(key, &[("n", (small / unit).to_string())]);
            return say("time.ago", &[("time", count)]);
        }
    }
    say("time.just_now", &[])
}

/// `clock_time(at, now)`: a moment later today as the clock shows it, and any other with its date. The broken-down
/// local times are the caller's (`time.localtime`, which is the platform's clock and time zone).
pub fn clock_time(moment: Tm, today: Tm) -> String {
    if (moment.0, moment.1, moment.2) == (today.0, today.1, today.2) {
        format!("{:02}:{:02}", moment.3, moment.4)
    } else {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            moment.0, moment.1, moment.2, moment.3, moment.4
        )
    }
}

/// `window_name(minutes, say)`: how a usage window's length is named: weekly, or in days, hours or minutes - "limit"
/// when Codex gave no length.
pub fn window_name(minutes: &Value, say: Say) -> String {
    let Value::Int(int) = minutes else {
        return say("usage.limit", &[]);
    };
    let Some(minutes) = int.as_i64().filter(|each| *each > 0) else {
        return say("usage.limit", &[]);
    };
    if minutes == WEEK_MINUTES {
        return say("usage.weekly", &[]);
    }
    for (size, key) in [(1440, "usage.days"), (60, "usage.hours")] {
        if minutes % size == 0 {
            return say(key, &[("n", (minutes / size).to_string())]);
        }
    }
    say("usage.minutes", &[("n", minutes.to_string())])
}

/// `share(window)`: the share used as a whole number, never rounded up to 100: 99.6% is not used up.
///
/// Nothing said is 0, a whole number is itself, of any size, and a float its exact floor. NaN is no share, and neither is
/// an infinity below zero.
pub fn share(window: &Value) -> Read<Int> {
    let used = field(window, "used_percent")?;
    if !truthy(used) {
        return Ok(Int::from(0));
    }
    let number = Num::of(used).ok_or(FaultKind::WrongKind)?;
    if matches!(
        compare(number, Num::Whole(100)),
        Some(Ordering::Greater | Ordering::Equal)
    ) {
        return Ok(Int::from(100));
    }
    if let Value::Int(whole) = used {
        return Ok(whole.clone());
    }
    let x = number.as_f64();
    if !x.is_finite() {
        return Err(FaultKind::InvalidValue);
    }
    Int::parse(&format!("{:.0}", x.floor())).ok_or(FaultKind::InvalidValue)
}

/// A window's or a reading's field, null where it is absent.
fn field<'a>(record: &'a Value, key: &str) -> Read<&'a Value> {
    let Value::Object(map) = record else {
        return Err(FaultKind::MissingAttribute);
    };
    Ok(map.get(key).unwrap_or(&car_machine::json::NULL))
}

/// `left(window)`: the share LEFT as a whole number, 0 to 100: `max(0, min(100, 100 - share(window)))`.
pub fn left(window: &Value) -> Read<i64> {
    let used = share(window)?;
    Ok(match used.as_i64() {
        Some(used) => (100 - i128::from(used)).clamp(0, 100) as i64,
        // Past an i64: a used share far below zero leaves 100, one far above leaves nothing.
        None if used.to_string().starts_with('-') => 100,
        None => 0,
    })
}

/// `usage_windows(windows, say, now, keep)`: each window of a reading: its length, the share left of it, and when it
/// resets where Codex said. `keep` is given each reset time before it goes into its sentence.
pub fn usage_windows(
    windows: &Value,
    say: Say,
    now: &Value,
    local: &dyn Fn(f64) -> Tm,
    keep: &dyn Fn(&str) -> String,
) -> Read<String> {
    let mut parts = Vec::new();
    let empty = Vec::new();
    let listed = match windows {
        Value::Array(items) => items,
        Value::Null => &empty,
        _ => return Err(FaultKind::WrongKind),
    };
    let today = Num::of(now).ok_or(FaultKind::WrongKind)?.as_f64();
    for window in listed {
        let name = window_name(field(window, "window_minutes")?, say);
        let reset = field(window, "reset_at")?;
        let percent = left(window)?.to_string();
        if truthy(reset) {
            let at = Num::of(reset).ok_or(FaultKind::WrongKind)?.as_f64();
            let time = keep(&clock_time(local(at), local(today)));
            parts.push(say(
                "usage.window_resets",
                &[("window", name), ("percent", percent), ("time", time)],
            ));
        } else {
            parts.push(say(
                "usage.window",
                &[("window", name), ("percent", percent)],
            ));
        }
    }
    Ok(parts.join(" \u{b7} "))
}

/// `usage_line(reading, say, now, keep)`: the last usage reading as one line, with its age - or `None` when there is none.
pub fn usage_line(
    reading: &Value,
    say: Say,
    now: &Value,
    local: &dyn Fn(f64) -> Tm,
    keep: &dyn Fn(&str) -> String,
) -> Read<Option<String>> {
    let (Ok(windows), Ok(read_at)) = (field(reading, "windows"), field(reading, "read_at")) else {
        return Ok(None);
    };
    if !truthy(windows) || !truthy(read_at) {
        return Ok(None);
    }
    let ago = age(
        Whole::from_float(minus(now, read_at).map_err(|_| FaultKind::WrongKind)?)?,
        say,
    );
    let lines = usage_windows(windows, say, now, local, keep)?;
    Ok(Some(say("usage.line", &[("age", ago), ("windows", lines)])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use car_machine::json::from_str;

    fn v(text: &str) -> Value {
        from_str(text).unwrap()
    }

    #[test]
    fn countdowns() {
        assert_eq!(countdown(&v("45")).unwrap(), "45s");
        assert_eq!(countdown(&v("724.9")).unwrap(), "12:04");
        assert_eq!(countdown(&v("11100")).unwrap(), "3:05:00");
        assert_eq!(countdown(&v("-5")).unwrap(), "0s");
    }

    #[test]
    fn shares() {
        assert_eq!(
            share(&v("{\"used_percent\": 99.6}")).unwrap(),
            Int::from(99)
        );
        assert_eq!(left(&v("{\"used_percent\": 99.6}")).unwrap(), 1);
        assert_eq!(left(&v("{\"used_percent\": 250}")).unwrap(), 0);
        assert_eq!(left(&v("{}")).unwrap(), 100);
        assert_eq!(left(&v("{\"used_percent\": -0.5}")).unwrap(), 100);
    }

    #[test]
    fn clocks() {
        assert_eq!(
            clock_time((2026, 11, 25, 9, 5), (2026, 11, 25, 1, 1)),
            "09:05"
        );
        assert_eq!(
            clock_time((2026, 11, 26, 9, 5), (2026, 11, 25, 1, 1)),
            "2026-11-26 09:05"
        );
    }
}
