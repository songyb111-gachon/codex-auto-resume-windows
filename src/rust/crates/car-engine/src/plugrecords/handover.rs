//! The one hand-over to a channel of the plug's, and what stands for one that was refused.
use car_machine::json::{
    Map, Str,
    Value::{self, Bool},
};
use car_machine::pyval::Py;
use car_policy::plug::{Edition, RecordPurpose};

use super::{Engine, FINAL, purpose_is, text_field, text_of};
use crate::seam::{GuardBody, GuardReply, LaunchGuard};

/// The launch guard of a record of the plug's own: `store.record_guard(record, plug, now)`, entered when the send
/// enters it.
pub(super) struct RecordGuard<'a> {
    pub(super) engine: &'a Engine,
    pub(super) app: &'a Value,
    pub(super) latest: &'a Map,
    pub(super) record: &'a Map,
    pub(super) now: f64,
    pub(super) channel: bool,
    pub(super) opening: std::cell::Cell<bool>,
    pub(super) check_age: std::cell::Cell<bool>,
    pub(super) usage: crate::launches::LaunchUsage,
    pub(super) idle: std::cell::Cell<Option<bool>>,
}

impl RecordGuard<'_> {
    // Tell the ledger why the claim is going back, outside its write lock.
    // The usual not_started receipt still releases it.
    fn changed_image(&self) {
        let mut record = self.record.clone();
        record.insert("gate".into(), "usage".into());
        record.insert("reason".into(), "usage_recheck_failed".into());
        self.engine.plug.moved(&Value::Object(record), "waiting");
    }
}

impl LaunchGuard for RecordGuard<'_> {
    fn prepared(&self) -> bool {
        let Ok(proof) = Engine::record_proof(self.record) else {
            return false;
        };
        self.idle.set(None);
        self.engine.launch_current(
            self.record,
            Some(self.app),
            &proof,
            |latest| {
                if self.check_age.get() {
                    self.idle.set(Some(
                        text_of(latest, "status").is_some_and(|s| FINAL.contains(&s)),
                    ));
                }
                // Opening a session can change idle status. The ledger checks that
                // separately under lock, but the turn must still be the same.
                latest == self.latest
                    || (self.channel
                        && !self.opening.get()
                        && latest.len() == self.latest.len()
                        && latest.iter().all(|(key, value)| {
                            key == &Str::from("status") || self.latest.get(key) == Some(value)
                        }))
            },
            || {
                // Keep the requirement through consent even if a file starts
                // reading again during the independent queue/history check.
                if self.engine.documented_reads() {
                    self.check_age.set(true);
                }
                let current = if self.check_age.get() {
                    self.usage.refresh(self.engine)
                } else {
                    self.engine.same_image()
                };
                if !current {
                    self.changed_image();
                }
                current
            },
        )
    }

    fn enter(&self, body: &mut dyn FnMut(bool) -> Value) -> Py<Value> {
        self.try_enter(body).map_err(|e| e.class())
    }
    fn try_enter(&self, body: GuardBody<'_, bool>) -> GuardReply {
        let mut record = self.record.clone();
        if self.opening.replace(false) {
            record.insert("opening".into(), Bool(true));
        }
        if self.engine.plug.edition() == Edition::Advanced
            && purpose_is(&record, RecordPurpose::Message)?
        {
            let idle = if let Some(idle) = self.idle.take() {
                // The witnessed answer already passed the full turn comparison.
                idle
            } else {
                let thread = text_field(&record, "thread_id")?;
                let Ok(Some(row)) = self.engine.source.try_latest(thread) else {
                    return Ok(body(false));
                };
                let row = row.as_ref().to_row();
                if ["turn_id", "ordinal"]
                    .iter()
                    .any(|key| row.get(*key) != self.latest.get(*key))
                {
                    return Ok(body(false));
                }
                text_of(row, "status").is_some_and(|s| FINAL.contains(&s))
            };
            record.insert("turn_idle".into(), Bool(idle));
        }
        let mut changed = false;
        let record = car_machine::domain::record::Record::from_row(record);
        let result = self.engine.store.try_record_guard(
            record.as_ref(),
            &self.engine.plug,
            self.now,
            &mut |permitted| {
                changed = permitted && !self.engine.same_image();
                // The ordinary submission guard checks usage under final consent
                // too. No helper or file read belongs inside this transaction.
                let current =
                    !self.check_age.get() || self.usage.fresh(self.engine, self.engine.now());
                body(!changed && current && self.engine.launch_now(permitted))
            },
        );
        if changed {
            self.changed_image();
        }
        result
    }
}

/// `plughands.Channel.send(thread, prompt, launch_guard=guard, client_id=client)`: the guard entered first, and the
/// plug's channel called only where it permitted the launch. A channel that first starts a session of its own asks the
/// guard again once that is open: recheck the turn, queue and consent before hand-over.
pub(crate) fn guarded_send(
    channel: &dyn car_policy::plug::Channel,
    thread_id: &str,
    words: &Str,
    client_id: Option<&str>,
    guard: &dyn LaunchGuard,
) -> Py<Value> {
    if !guard.prepared()
        || !matches!(
            guard.try_enter(&mut Bool).map_err(|e| e.class())?,
            Bool(true)
        )
    {
        return Ok(refused_launch());
    }
    let still = || guard.prepared() && matches!(guard.try_enter(&mut Bool), Ok(Bool(true)));
    Ok(channel.send(thread_id, words, client_id, &still))
}

/// What a channel or a route answers when its launch guard refused it.
pub(crate) fn refused_launch() -> Value {
    Value::Object(crate::py::row(vec![
        ("outcome", Value::from("not_started")),
        ("error_code", Value::from("queue_consent_refused")),
    ]))
}

#[cfg(test)]
#[path = "../../tests/r6_seam_panics/handover.rs"]
mod checks;
