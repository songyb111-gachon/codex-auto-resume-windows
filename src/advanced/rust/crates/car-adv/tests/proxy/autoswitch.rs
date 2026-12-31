//! The probe reads the episode after each look.
use super::{AutoSwitch, Map, Scoped, Str, Value, lock, text};
use crate::capabilities::Spoke;
use crate::capabilities::anycode::{on_record, said};
use car_policy::plug::ScheduleQuestion;

impl AutoSwitch {
    /// `schedule(record, eligible_at)` on this capability's own `Scoped`.
    pub fn schedule_in(&self, scoped: &Scoped<'_>, record: &Value, eligible_at: &Value) -> Spoke {
        said(on_record(record, |record| {
            let q = ScheduleQuestion::from_due(record, eligible_at);
            super::schedule(&lock(&self.inner), scoped, q)
        }))
    }

    /// The fields a diff compares after a look: the episode, the last switch, the notice, the others counted, what
    /// was told.
    pub fn memory(&self) -> Value {
        let inner = lock(&self.inner);
        let mut found = Map::new();
        found.insert(
            Str::new("episode"),
            inner.episode.as_ref().map_or(Value::Null, |each| {
                let mut sorted = each.clone();
                sorted.sort_by_key(car_machine::scalar::scalar_text);
                Value::Array(sorted)
            }),
        );
        found.insert(
            Str::new("switched_at"),
            inner.switched_at.map_or(Value::Null, Value::Float),
        );
        found.insert(
            Str::new("notice"),
            inner.notice.clone().unwrap_or(Value::Null),
        );
        found.insert(Str::new("others"), Value::from(inner.others));
        found.insert(
            Str::new("told"),
            Value::Array(
                inner
                    .told
                    .iter()
                    .map(|(word, from, to, put_in, step)| {
                        Value::Array(vec![
                            text(word),
                            from.clone(),
                            to.clone(),
                            put_in.clone(),
                            step.clone(),
                        ])
                    })
                    .collect(),
            ),
        );
        found.insert(
            Str::new("looked"),
            inner.looked.map_or(Value::Null, Value::Float),
        );
        Value::Object(found)
    }
}
