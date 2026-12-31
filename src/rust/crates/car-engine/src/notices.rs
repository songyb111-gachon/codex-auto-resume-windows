//! Needs-you notices (v0.6.11), as the engine raises them: once, and never as a recovery (`engine/notices.py`).
//!
//! A failure this product will not resume, and a turn that has recorded nothing new for a time a person chose, are told
//! through the one notification path there is - one event, NEEDS_YOU - and kept in the notices table so each is told
//! once, restarts included. At the defaults it reads nothing and writes nothing.

use car_machine::domain::ids;
use car_machine::domain::record::Timestamp;
use car_machine::json::{Map, Value};
use car_machine::pyval::Py;
use car_policy::classify::needsyou;
use car_scheduler::TurnRow;

use crate::py::{WRONG_KIND, get, row};
use crate::rec::columns;
use crate::{Detection, Engine};

impl Engine {
    /// `tell_needs_you(failures, since)`: raise each notice not raised before. A notice that cannot be raised costs
    /// its notice; a failure a record holds needs no notice of its own.
    pub fn tell_needs_you(&mut self, failures: &[TurnRow], since: f64) {
        let values = self.policy();
        if !needsyou::told(&values) {
            return;
        }
        let now = self.now();
        if self.needs_you(failures, since, now).is_err() {
            self.log(None, "needs_you_unavailable", Value::Null);
        }
    }

    fn needs_you(&mut self, failures: &[TurnRow], since: f64, now: f64) -> Py<()> {
        let kinds = needsyou::kinds(&self.policy());
        for failure in failures {
            let turn = failure.as_ref();
            let category = turn.category_text().or_empty();
            let thread = turn.thread_id().or_empty();
            let Some(done) = turn
                .timestamp(Timestamp::Completed)
                .arithmetic()
                .filter(|at| at.is_finite())
            else {
                // Without its time nobody can say whether it is still news: the missing notice is said instead.
                if kinds.contains(&category) && self.store.thread_enabled(thread)? {
                    let id = get(turn.to_row(), "turn_id");
                    self.unjudged(thread, id, "needs_you_unavailable");
                }
                continue;
            };
            if kinds.contains(&category)
                && now - done <= needsyou::WINDOW_SECONDS as f64
                && self.store.thread_enabled(thread)?
            {
                let found = Detection::from_row(turn.to_row().clone());
                let keyed = self.known_here(Some(found))?.ok_or(WRONG_KIND)?;
                match self.store.get(keyed.as_ref().id().or_empty()) {
                    Ok(None) => {
                        let key = turn.id().or_empty();
                        self.notice(key, thread, category, now, Map::new())?;
                    }
                    Ok(Some(_)) => {}
                    Err(error) if !self.damaged(thread) => return Err(error),
                    Err(_) => {
                        let id = get(turn.to_row(), "turn_id");
                        self.unjudged(thread, id, "needs_you_unavailable");
                    }
                }
            }
        }
        let Some(quiet) = needsyou::stall_seconds(&self.policy()) else {
            return Ok(());
        };
        let start = since.max(now - needsyou::WINDOW_SECONDS as f64);
        for turn in self.source.stalled_turns(start, quiet as f64, now)? {
            let thread = columns(&turn).thread_id().or_empty();
            if self.store.thread_enabled(thread)? {
                let key = ids::stalled_id(
                    get(&turn, "thread_id"),
                    get(&turn, "turn_id"),
                    &Value::from(self.home_key.as_str()),
                )?;
                let minutes = needsyou::minutes(&Value::from(quiet))?;
                let detail = row(vec![("minutes", Value::from(minutes as i64))]);
                self.notice(&key, thread, needsyou::STALLED, now, detail)?;
            }
        }
        Ok(())
    }

    /// `_notice(key, thread_id, kind, now, **detail)`: one notice, kept and told the first time only.
    fn notice(&mut self, key: &str, thread_id: &str, kind: &str, now: f64, detail: Map) -> Py<()> {
        if !self.store.raise_notice(key, thread_id, kind, now)? {
            return Ok(());
        }
        self.log(Some(thread_id), "needs_you_notice", Value::from(key));
        let told = row(vec![
            ("interruption_id", Value::from(key)),
            ("thread_id", Value::from(thread_id)),
            ("category", Value::from(kind)),
        ]);
        self.announce(needsyou::EVENT, &told, detail);
        Ok(())
    }
}
