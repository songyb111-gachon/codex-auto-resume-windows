//! A stage keeps raw numbers for ordering and previews. Acting requires an integer.

use super::*;
use crate::control::meter::{WindowPair, switched_on};
use crate::vocabulary::OptionKey;
use std::borrow::Cow;

pub(super) struct Wrap<'a> {
    pub thresholds: WindowPair<Option<&'a Value>>,
    pub style: Cow<'a, Value>,
    pub include_reset: bool,
    stops: WindowPair<Cow<'a, Value>>,
}

fn choice<'a>(options: &'a Row, key: &str, default: i64) -> Cow<'a, Value> {
    option(options, key).map_or_else(|| Cow::Owned(default.into()), Cow::Borrowed)
}

impl<'a> Wrap<'a> {
    pub fn read(options: &'a Row) -> Self {
        Self {
            thresholds: WindowPair::thresholds(options, WRAP_UP).expect("registered stage"),
            style: choice(
                options,
                OptionKey::WrapStyle.as_str(),
                wrapwords::DEFAULT_STYLE,
            ),
            include_reset: switched_on(options, OptionKey::WrapResetTime.as_str()),
            stops: WindowPair::read(&STOP_WORDS_OPTIONS, |key| {
                choice(options, key, DEFAULT_STOP_WORDS)
            }),
        }
    }

    pub fn stop(&self, minutes: &Value) -> &Value {
        self.stops.at(minutes).expect("known duration")
    }
}

pub(crate) fn continue_after(options: &Row) -> bool {
    switched_on(options, OptionKey::WrapAfterReset.as_str())
}

pub(super) enum Poll<'a> {
    Skip,
    Minutes(Cow<'a, Value>),
}
impl<'a> Poll<'a> {
    pub fn read(options: &'a Row) -> Self {
        let spacing = choice(options, OptionKey::PollMinutes.as_str(), DEFAULT_POLL);
        match spacing.as_ref() {
            Value::Null | Value::Object(_) => Self::Skip,
            _ => Self::Minutes(spacing),
        }
    }
}

/// Order checks compare raw choices, including unusual numbers and text.
/// Unknown durations historically select the empty key.
pub(super) struct Stages<'a> {
    meter: Option<&'a Row>,
    wrap: Option<&'a Row>,
    pause: Option<&'a Row>,
}

impl<'a> Stages<'a> {
    pub fn read(values: &'a Row) -> Self {
        let stage = |name: &str| match option(values, name) {
            Some(Value::Object(row)) => Some(row),
            _ => None,
        };
        Self {
            meter: stage(METER),
            wrap: stage(WRAP_UP),
            pause: stage(PAUSE),
        }
    }
    pub fn limits(&self, at: &Value) -> [Cow<'a, Value>; 4] {
        let limit = |row: Option<&'a Row>, key: Option<&str>, default: i64| {
            row.and_then(|row| option(row, key.unwrap_or_default()))
                .map_or_else(|| Cow::Owned(default.into()), Cow::Borrowed)
        };
        [
            limit(self.meter, stage_key(METER, at), DEFAULT_WARN),
            limit(self.wrap, stage_key(WRAP_UP, at), DEFAULT_WRAP),
            limit(
                self.wrap,
                crate::control::meter::lookup(&STOP_WORDS_OPTIONS, at),
                DEFAULT_STOP_WORDS,
            ),
            limit(self.pause, stage_key(PAUSE, at), DEFAULT_PAUSE),
        ]
    }
}

/// The parser has already projected the stored windows. Transfer them
/// without copying the array or interpreting credit details again.
pub(in crate::engine) fn take_windows(parsed: Value) -> Value {
    parsed
        .into_object()
        .ok()
        .and_then(|mut row| row.shift_remove("windows"))
        .unwrap_or(Value::Null)
}
