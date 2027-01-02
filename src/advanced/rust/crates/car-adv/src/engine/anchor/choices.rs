use super::*;

pub(super) struct Schedule {
    slots: [Option<i64>; 3],
    pub after_reset: bool,
}

impl Schedule {
    pub fn read(options: &Value) -> Self {
        let slots = TIME_OPTIONS.map(|key| int(field(options, key.as_str())));
        let after_reset = match options {
            Value::Object(map) => {
                crate::control::meter::switched_on(map, OptionKey::AnchorAfterReset.as_str())
            }
            _ => true,
        };
        Self { slots, after_reset }
    }

    /// A reset-only check never needs to decode or sort the clock slots.
    pub fn times(&self) -> Vec<i64> {
        let mut times: Vec<_> = self
            .slots
            .into_iter()
            .flatten()
            .filter_map(minute)
            .collect();
        times.sort_unstable();
        times.dedup();
        times
    }

    pub fn slot_due(
        &self,
        now: f64,
        done: &Value,
        local: &dyn LocalClock,
    ) -> Result<Option<i64>, &'static str> {
        let mut due: Option<i64> = None;
        for minute in self.times() {
            for days in [0, -1] {
                let found = occurrence(now, days, minute, local)?;
                if (found as f64) <= now && now < (found + SLOT_GRACE) as f64 && after(found, done)?
                {
                    due = Some(due.map_or(found, |due| due.max(found)));
                }
            }
        }
        Ok(due)
    }

    pub fn reset_due(
        &self,
        now: f64,
        seen: &Value,
        done: &Value,
    ) -> Result<Option<i64>, &'static str> {
        let Some(seen) = int(seen) else {
            return Ok(None);
        };
        if !self.after_reset || now < (seen + AFTER_RESET) as f64 {
            return Ok(None);
        }
        if !matches!(done, Value::Null) && !after(seen, done)? {
            return Ok(None);
        }
        Ok(Some(seen))
    }
}

pub(super) fn minute(value: i64) -> Option<i64> {
    (TIME_SHIFT..=TIME_RANGE.1)
        .contains(&value)
        .then_some(value - TIME_SHIFT)
}
