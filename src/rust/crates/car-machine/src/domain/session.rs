//! The four facts checked on each read of the persisted session.

use super::states::EPOCH_STORE;
use crate::lax::Number;

/// A session has a valid polling interval and an arming time that is nonzero when enabled.
#[derive(Clone, Debug, PartialEq)]
pub struct SessionSettings {
    enabled: bool,
    armed_at: Number,
    poll_seconds: i64,
    observe_only: bool,
}

impl SessionSettings {
    pub fn new(
        enabled: bool,
        armed_at: Number,
        poll_seconds: i64,
        observe_only: bool,
    ) -> Option<Self> {
        let (low, high) = EPOCH_STORE;
        let at = match &armed_at {
            Number::Int(n) => n.as_i64()? as f64,
            Number::Float(n) => *n,
        };
        if !(low as f64..=high as f64).contains(&at)
            || (enabled && at == 0.0)
            || !(5..=3600).contains(&poll_seconds)
        {
            return None;
        }
        Some(Self {
            enabled,
            armed_at,
            poll_seconds,
            observe_only,
        })
    }

    /// Older rows omit this switch. Check it after the other three facts.
    pub fn with_observe_only(self, observe_only: bool) -> Self {
        Self {
            observe_only,
            ..self
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn armed_at(&self) -> &Number {
        &self.armed_at
    }

    pub fn poll_seconds(&self) -> i64 {
        self.poll_seconds
    }

    pub fn observe_only(&self) -> bool {
        self.observe_only
    }
}
