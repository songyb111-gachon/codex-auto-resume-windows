//! Every waiting recovery looked at again, on a person's word, by the watcher's own rules.

use car_store::actions::{RECHECKED, RETIRED, UNRESOLVED};
use car_store::schedule::USAGE_BY_RESCAN;

use super::*;
use crate::host::Judge;

/// A record that moved meanwhile, which Rescan leaves as it is.
pub const CHANGED: &str = "changed";

/// What Rescan found of one waiting recovery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Found {
    Retired,
    Rechecked,
    Unresolved,
    Changed,
}

impl Found {
    /// The judge proves one of two things. Whatever else it says proves nothing.
    fn judged(outcome: &Value) -> Found {
        match pyval::text(outcome) {
            Some(RETIRED) => Found::Retired,
            Some(RECHECKED) => Found::Rechecked,
            _ => Found::Unresolved,
        }
    }

    const fn word(self) -> &'static str {
        match self {
            Found::Retired => RETIRED,
            Found::Rechecked => RECHECKED,
            Found::Unresolved => UNRESOLVED,
            Found::Changed => CHANGED,
        }
    }
}

impl Control {
    /// The Dashboard's Rescan and reconcile, judged by the watcher's own rules.
    pub fn rescan(&self, actor: &str, read_usage: bool) -> Res<Value> {
        let home = std::path::PathBuf::from(&self.paths.home);
        let mut judge = self.host.rescan_judge(&home)?;
        self.rescan_pending(&mut *judge, actor, read_usage)
    }

    /// Every waiting recovery looked at again, each by its own interruption id, retired only on proof of newer work.
    pub fn rescan_pending(
        &self,
        judge: &mut dyn Judge,
        actor: &str,
        read_usage: bool,
    ) -> Res<Value> {
        let everything = self.open_current()?.all_record_rows().map_err(from_store)?;
        let waiting: Vec<&Record> = everything
            .iter()
            .filter(|each| {
                let each = each.as_ref();
                in_state(each, RecordState::is_waiting)
                    && !each.cancel_requested().coerced()
                    && never_submitted(each)
                    && matches!(each.queue_id(), Field::Missing | Field::Null)
            })
            .collect();
        let mut outcomes = Vec::with_capacity(waiting.len());
        let mut found = Vec::with_capacity(waiting.len());
        for each in &waiting {
            let (outcome, reason) = self.rescan_one(judge, each, &everything, actor);
            outcomes.push(outcome);
            found.push(object(vec![
                ("interruption_id", each.field("interruption_id").clone()),
                ("thread_id", each.field("thread_id").clone()),
                ("outcome", Value::from(outcome.word())),
                ("reason", reason),
            ]));
        }
        let count = |wanted| outcomes.iter().filter(|each| **each == wanted).count() as i64;
        let read_usage = read_usage && actor == "gui";
        let (mut usage_check, asked, unwritten) = if read_usage {
            self.ask_usage_for_all()?
        } else {
            (UsageCheck::NotWanted, Vec::new(), 0)
        };
        let woke = (count(Found::Rechecked) > 0 || !asked.is_empty()) && self.wake();
        if !asked.is_empty() && !woke {
            let store = self.open_current()?;
            for key in &asked {
                store.usage_check_taken(key);
            }
            usage_check = UsageCheck::NotRunning;
        }
        let live = everything
            .iter()
            .filter(|each| !in_state(each.as_ref(), RecordState::is_terminal))
            .count() as i64;
        let mut reply = vec![
            ("scanned", Value::from(waiting.len() as i64)),
            ("not_waiting", Value::from(live - waiting.len() as i64)),
            ("retired", Value::from(count(Found::Retired))),
            ("rechecked", Value::from(count(Found::Rechecked))),
            ("unresolved", Value::from(count(Found::Unresolved))),
            ("changed", Value::from(count(Found::Changed))),
            ("records", Value::Array(found)),
            ("woke", Value::Bool(woke)),
        ];
        if read_usage {
            let many = if usage_check == UsageCheck::Asked {
                asked.len() as i64
            } else {
                0
            };
            reply.push(("usage_check", usage_check.to_value()));
            reply.push(("usage_asked", Value::from(many)));
            if unwritten > 0 {
                reply.push(("usage_not_written", Value::from(unwritten)));
            }
        }
        Ok(object(reply))
    }

    /// One waiting recovery judged, and what the judge proved written down - or, where that cannot be written, that
    /// nothing was resolved.
    fn rescan_one(
        &self,
        judge: &mut dyn Judge,
        record: &Record,
        everything: &[Record],
        actor: &str,
    ) -> (Found, Value) {
        let kin: Vec<Map> = everything
            .iter()
            .filter(|other| pyval::eq(other.field("thread_id"), record.field("thread_id")))
            .map(|other| other.to_row().clone())
            .collect();
        let (outcome, reason) = match judge.judge(record.to_row(), &kin) {
            Ok((outcome, reason)) => (Found::judged(&outcome), reason),
            Err(_) => (Found::Unresolved, Value::from("unreadable")),
        };
        let apply = |outcome: Found, reason: &Value| -> Res<bool> {
            self.open_current()?
                .rescan_apply(
                    id_text(record),
                    record.to_row(),
                    outcome.word(),
                    self.host.now(),
                    reason,
                    actor,
                )
                .map_err(|error| match error {
                    StoreError::Store(..) => Failure::of(FaultKind::Store),
                    other => from_store(other),
                })
        };
        match apply(outcome, &reason) {
            Ok(true) => (outcome, reason),
            Ok(false) => (Found::Changed, Value::Null),
            Err(failed) => {
                let busy = matches!(failed, Failure::Control(_))
                    || failed.kind() == Some(FaultKind::Store);
                if let Ok(false) = apply(Found::Unresolved, &Value::Null) {
                    return (Found::Changed, Value::Null);
                }
                let reason = if busy { "state_busy" } else { "apply_failed" };
                (Found::Unresolved, Value::from(reason))
            }
        }
    }

    /// Rescan's reading: what became of it, the ids asked for, and how many could not be.
    fn ask_usage_for_all(&self) -> Res<(UsageCheck, Vec<String>, i64)> {
        let now = self.host.now();
        let store = self.open_current()?;
        let mut open = Vec::new();
        let mut stopped = Vec::new();
        for each in store.all_record_rows().map_err(from_store)? {
            if reads_usage(each.as_ref(), now) {
                match self.not_checked(&store, &each, now)? {
                    None => open.push(id_text(&each).to_owned()),
                    Some(why) => stopped.push(why),
                }
            }
        }
        if open.is_empty() {
            // What stops every conversation is said before what stops one.
            let shared = stopped
                .iter()
                .find(|why| **why != NotChecked::ConversationOff)
                .or(stopped.first());
            return Ok((
                shared.map_or(UsageCheck::NotWanted, |why| UsageCheck::Not(*why)),
                Vec::new(),
                0,
            ));
        }
        let mut asked = Vec::new();
        let mut unwritten = 0;
        for key in open {
            if store
                .ask_usage_check(&key, now, USAGE_BY_RESCAN)
                .map_err(from_store)?
            {
                asked.push(key);
            } else {
                unwritten += 1;
            }
        }
        let check = if asked.is_empty() {
            UsageCheck::NotWritten
        } else {
            UsageCheck::Asked
        };
        Ok((check, asked, unwritten))
    }
}
