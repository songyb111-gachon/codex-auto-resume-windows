//! What a person asks for, and nothing that sends.
//!
//! Every method here changes a flag, a schedule or a budget. None of them hands anything to Codex: the watcher is
//! the only thing that does. A look-now is asked of a running watcher through [`Host::signal`](crate::host::Host),
//! and Rescan's judge is the watcher's own rules, handed in through [`Host::rescan_judge`](crate::host::Host).

use car_config::Which;

use car_machine::domain::newtypes::InterruptionId;
use car_machine::domain::public;
use car_machine::domain::record::{Field, Record, RecordRef, Timestamp};
use car_machine::domain::states::RecordState;
use car_machine::json::{Map, Str, Value};
use car_machine::lax::FaultKind;
use car_machine::pyval;
use car_machine::vocab_gen::domain_vocabulary::FailureCategory;
use car_policy::classify::{gates, power, quiet};
use car_store::Store;
use car_store::errors::Error as StoreError;
use car_store::schedule::USAGE_BY_RETRY;
use car_store::value::{get, number};

use crate::error::{
    Asked, ControlError, Failure, Refused, Res, interruption_id, refuse, thread_id,
};
use crate::host::Event;
use crate::layer::{Control, State, from_store};
use crate::records::{home_text, id_text, in_state, thread_text};

mod cancel;
mod drafts;
mod project;
mod rescan;
pub use rescan::CHANGED;

/// A cancel tries again for this long in total while the watcher is writing.
pub const CANCEL_RETRY_SECONDS: f64 = 30.0;
/// The pause between two tries of a cancel.
pub const CANCEL_PAUSE_SECONDS: f64 = 0.5;

/// What keeps a person's click from having usage read now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NotChecked {
    Paused,
    ConversationOff,
    ObserveOnly,
    QuietHours,
    SettingsUnreadable,
    Offline,
}

impl NotChecked {
    /// The switches in the order the watcher meets them.
    fn by_switches(
        enabled: bool,
        conversation: bool,
        observing: bool,
        quiet: bool,
    ) -> Option<Self> {
        match gates::usage_read_stopped(enabled, conversation, observing, quiet)? {
            "paused" => Some(NotChecked::Paused),
            "conversation_off" => Some(NotChecked::ConversationOff),
            gates::OBSERVE_ONLY => Some(NotChecked::ObserveOnly),
            _ => Some(NotChecked::QuietHours),
        }
    }

    const fn word(self) -> &'static str {
        match self {
            NotChecked::Paused => "paused",
            NotChecked::ConversationOff => "conversation_off",
            NotChecked::ObserveOnly => gates::OBSERVE_ONLY,
            NotChecked::QuietHours => gates::QUIET_HOURS,
            NotChecked::SettingsUnreadable => "settings_unreadable",
            NotChecked::Offline => "offline",
        }
    }

    /// The reason in Retry now's note.
    const fn note(self) -> &'static str {
        match self {
            NotChecked::Paused => "recovery is paused",
            NotChecked::ConversationOff => "recovery is off for this conversation",
            NotChecked::ObserveOnly => "Observe only is on",
            NotChecked::QuietHours => "it is quiet hours",
            NotChecked::SettingsUnreadable => "the settings file could not be read",
            NotChecked::Offline => "Windows reports no internet",
        }
    }
}

/// What became of the usage reading a click may ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UsageCheck {
    /// No recovery here reads usage on a click, or the store did not take the question.
    NotWanted,
    Not(NotChecked),
    /// Every question already stands.
    Held,
    Asked,
    /// Asked, but no watcher runs to answer.
    NotRunning,
}

impl UsageCheck {
    fn to_value(self) -> Value {
        Value::from(match self {
            UsageCheck::NotWanted => return Value::Null,
            UsageCheck::Not(why) => why.word(),
            UsageCheck::Held => "held",
            UsageCheck::Asked => "asked",
            UsageCheck::NotRunning => "not_running",
        })
    }
}

fn object(pairs: Vec<(&str, Value)>) -> Value {
    Value::Object(
        pairs
            .into_iter()
            .map(|(name, value)| (Str::from(name), value))
            .collect(),
    )
}

fn never_submitted(record: RecordRef<'_>) -> bool {
    matches!(
        record.timestamp(Timestamp::Submitted),
        Field::Missing | Field::Null
    )
}

/// Whether a person's click reads Codex's usage for `record`: a usage limit still waiting for a reset ahead of it,
/// that nothing postpones or holds.
pub fn reads_usage(record: RecordRef<'_>, now: f64) -> bool {
    record.category() == Field::Present(FailureCategory::UsageLimit)
        && in_state(record, RecordState::is_waiting)
        && !record.cancel_requested().coerced()
        && never_submitted(record)
        && record.timestamp(Timestamp::Reset).or_zero() > now
        && record.timestamp(Timestamp::NotBefore).or_zero() <= now
        && !record.held()
}

fn record(store: &Store, key: &str) -> Res<Option<Record>> {
    store
        .record(&InterruptionId::new(Str::from(key)))
        .map_err(from_store)
}

/// The record a row's click names, refused if it is gone, finished or another conversation's.
fn bound_record(store: &Store, key: &str, thread: &str) -> Res<Record> {
    let found = record(store, key)?.ok_or(Refused::UnknownRecord)?;
    if thread_text(&found) != thread {
        return Err(Refused::ThreadMismatch.into());
    }
    if in_state(found.as_ref(), RecordState::is_terminal) {
        return Err(Refused::Finished.into());
    }
    Ok(found)
}

impl Control {
    /// The running watcher told to look now. Whatever stops the signal is "not woken".
    fn wake(&self) -> bool {
        self.host
            .signal(Event::Wake, &self.state_dir())
            .unwrap_or(false)
    }

    /// Global pause and resume.
    pub fn set_enabled(&self, enabled: bool) -> Res<Value> {
        if enabled && self.managed().disable_auto_resume {
            return refuse(
                "recovery is paused by your administrator",
                "managed_by_policy",
            );
        }
        let now = self.host.now();
        let on = match self.open_switch(enabled)? {
            State::Current(store) => {
                store.set_enabled(enabled, now).map_err(from_store)?;
                store.settings_facts().map_err(from_store)?.enabled
            }
            State::Legacy(store) => {
                store.set_enabled(enabled, now).map_err(from_store)?;
                pyval::truthy(get(&store.settings().map_err(from_store)?, "enabled"))
            }
        };
        Ok(object(vec![("enabled", Value::Bool(on))]))
    }

    /// One conversation's recovery on or off.
    pub fn set_thread_enabled(&self, thread: &Value, enabled: bool, actor: &str) -> Res<Value> {
        let thread = thread_id(thread)?;
        let on = match self.open_switch(enabled)? {
            State::Current(store) => {
                store
                    .set_thread_enabled(&thread, enabled, actor, None)
                    .map_err(from_store)?;
                store.thread_enabled(&thread).map_err(from_store)?
            }
            State::Legacy(store) => {
                store
                    .set_thread_enabled(&thread, enabled)
                    .map_err(from_store)?;
                store.thread_enabled(&thread).map_err(from_store)?
            }
        };
        if !enabled {
            self.plug().conversation_off(&thread);
        }
        Ok(object(vec![
            ("thread_id", Value::from(thread.as_str())),
            ("enabled", Value::Bool(on)),
        ]))
    }

    /// A conversation's recovery off, and what it has stopped.
    pub fn cancel_thread(&self, thread: &Value, actor: &str) -> Res<Value> {
        let thread = thread_id(thread)?;
        let now = self.host.now();
        match self.open(true)? {
            State::Current(store) => store
                .cancel_thread(&thread, now, actor)
                .map_err(from_store)?,
            State::Legacy(store) => store.cancel_thread(&thread, now).map_err(from_store)?,
        }
        self.plug().conversation_off(&thread);
        Ok(object(vec![("thread_id", Value::from(thread.as_str()))]))
    }

    /// An exhausted interruption's attempts given back.
    pub fn reset_recovery_budget(&self, id: &Value, actor: &str) -> Res<Value> {
        let key = interruption_id(id)?;
        let store = self.open_current()?;
        let found = record(&store, &key)?.ok_or(Refused::UnknownRecord)?;
        let (restored, detail) = store
            .restore_budget_detailed(
                &key,
                self.host.now(),
                actor,
                car_store::actions::MAX_BUDGET_RESETS,
            )
            .map_err(from_store)?;
        if !restored {
            let mut why = Refused::read(&detail);
            // A finished recovery was never exhausted. Say how it finished instead.
            if why == Some(Refused::NotExhausted)
                && in_state(found.as_ref(), RecordState::is_terminal)
            {
                why = Some(if found.as_ref().cancel_requested().coerced() {
                    Refused::CancelRequested
                } else {
                    Refused::Finished
                });
            }
            return Err(Asked::Restore.refused(why));
        }
        let on = store
            .thread_enabled(thread_text(&found))
            .map_err(from_store)?;
        let note = Value::from(if on {
            "every safety check still applies"
        } else {
            "automatic recovery is off for this conversation; switch it on for this recovery to run; every safety check still applies"
        });
        let state = record(&store, &key)?
            .ok_or(Failure::of(FaultKind::WrongKind))?
            .field("state")
            .clone();
        Ok(object(vec![
            ("interruption_id", Value::from(key.as_str())),
            ("state", state),
            ("note", note),
        ]))
    }

    /// A waiting interruption made eligible at once, and - for a person's click on a usage limit whose reset is still
    /// ahead - usage read once at the look it brings forward.
    pub fn request_retry_now(&self, id: &Value, actor: &str) -> Res<Value> {
        let key = interruption_id(id)?;
        let (found, eligible, asked) = {
            let store = self.open_current()?;
            let found = record(&store, &key)?.ok_or(Refused::UnknownRecord)?;
            let (accepted, detail) = store
                .request_retry_now(&key, self.host.now(), actor)
                .map_err(from_store)?;
            let now = self.host.now();
            let asked = if !(accepted && actor == "gui" && reads_usage(found.as_ref(), now)) {
                UsageCheck::NotWanted
            } else if let Some(why) = self.not_checked(&store, &found, now)? {
                UsageCheck::Not(why)
            } else if store
                .ask_usage_check(&key, now, USAGE_BY_RETRY)
                .map_err(from_store)?
            {
                UsageCheck::Asked
            } else {
                UsageCheck::NotWanted
            };
            if !accepted {
                return Err(Asked::Retry.refused(Refused::read(&detail)));
            }
            (found, detail, asked)
        };
        let woke = self.wake();
        let usage_check = if asked == UsageCheck::Asked && !woke {
            self.open_current()?.usage_check_taken(&key);
            UsageCheck::NotRunning
        } else {
            asked
        };
        let now = self.host.now();
        let later = number(&eligible).filter(|at| *at > now + 1.0);
        let reset = found.as_ref().timestamp(Timestamp::Reset).or_zero();
        let note = match (usage_check, later) {
            (UsageCheck::Not(why), _) => format!(
                "usage was not checked: {}; it waits for the reset Codex gave; every safety check still applies",
                why.note()
            ),
            (UsageCheck::Asked, _) => {
                "checking usage now: if Codex says the limit has lifted, the recovery goes on through every safety \
                 check; otherwise it waits for the reset Codex gave"
                    .to_owned()
            }
            (UsageCheck::NotRunning, _) => {
                "the watcher is not running, so usage was not checked; it waits for the reset Codex gave; every safety check still applies"
                    .to_owned()
            }
            (UsageCheck::NotWanted | UsageCheck::Held, Some(at)) if reset >= at => {
                "the usage reset is at a later time; the watcher checks then, and every safety check still applies"
                    .to_owned()
            }
            (UsageCheck::NotWanted | UsageCheck::Held, Some(_)) => {
                "it is postponed to a later time, which this does not shorten; the watcher checks then, and every \
                 safety check still applies"
                    .to_owned()
            }
            (UsageCheck::NotWanted | UsageCheck::Held, None) if woke => {
                "checking now; every safety check still applies".to_owned()
            }
            (UsageCheck::NotWanted | UsageCheck::Held, None) => {
                "the watcher checks at its next poll; every safety check still applies".to_owned()
            }
        };
        Ok(object(vec![
            ("interruption_id", Value::from(key.as_str())),
            ("state", found.field("state").clone()),
            ("eligible_at", eligible),
            ("woke", Value::Bool(woke)),
            ("note", Value::from(note)),
            ("usage_check", usage_check.to_value()),
        ]))
    }

    /// What would stop the watcher reading usage for `record` now, or None.
    fn not_checked(&self, store: &Store, record: &Record, now: f64) -> Res<Option<NotChecked>> {
        let stored = store.settings_facts().map_err(from_store)?;
        let held = self.managed();
        let os = self.host.os();
        let Ok(own) = car_policy::settings::read(&*os, &self.settings_path()) else {
            return Ok(Some(NotChecked::SettingsUnreadable));
        };
        let values = Value::Object(car_policy::settings::managed::clamp(&own, &held));
        let enabled = stored.enabled && !held.disable_auto_resume;
        let conversation_on = store
            .thread_enabled(thread_text(record))
            .map_err(from_store)?;
        let observing =
            stored.observe_only || pyval::get(&values, "observe_only").is_ok_and(pyval::truthy);
        let clock = self.host.local_clock();
        let mut quiet = false;
        for source in car_policy::settings::managed::quiet_sources(&Value::Object(own), &held) {
            if quiet::quiet_until(&Value::Float(now), &source, &*clock)
                .map_err(Failure::from)?
                .is_some()
            {
                quiet = true;
                break;
            }
        }
        if let Some(stopped) = NotChecked::by_switches(enabled, conversation_on, observing, quiet) {
            return Ok(Some(stopped));
        }
        if power::waits_for_network(&values)
            && let Ok(Some(false)) = self.host.internet()
        {
            return Ok(Some(NotChecked::Offline));
        }
        Ok(None)
    }

    /// The per-task checkbox.
    pub fn set_interruption_recovery(
        &self,
        id: &Value,
        thread: &Value,
        enabled: bool,
        actor: &str,
    ) -> Res<Value> {
        let key = interruption_id(id)?;
        let thread = thread_id(thread)?;
        let store = self.open_current()?;
        let Some(row) = store
            .set_bound_enabled(&key, &thread, enabled, actor)
            .map_err(from_store)?
        else {
            bound_record(&store, &key, &thread)?;
            return Err(Refused::CancelRequested.into());
        };
        let found = object(vec![
            ("interruption_id", Value::from(key.as_str())),
            ("thread_id", Value::from(thread.as_str())),
            ("enabled", Value::Bool(enabled)),
            ("state", get(&row, "state").clone()),
        ]);
        drop(store);
        if !enabled {
            self.plug().conversation_off(&thread);
        }
        Ok(found)
    }

    /// The one time a postponement asks for.
    fn postpone_until(
        &self,
        now: f64,
        until: &Value,
        preset: &Value,
        minutes: &Value,
    ) -> Res<Value> {
        let asked = [until, preset, minutes];
        let mut given = asked.iter().filter(|each| !matches!(each, Value::Null));
        if given.next().is_none() || given.next().is_some() {
            return Err(Refused::InvalidTime.into());
        }
        let when = match (preset, minutes) {
            (Value::Null, Value::Null) => Some(until.clone()),
            (Value::Null, Value::Int(count)) if pyval::greater(minutes, &Value::from(0))? => {
                let count = car_machine::scalar::whole_as_float(count).map_err(Failure::of)?;
                Some(Value::Float(now + 60.0 * count))
            }
            (Value::Str(_), _) => {
                let clock = self.host.local_clock();
                quiet::postpone_time(&Value::Float(now), preset, &*clock)?.map(Value::Float)
            }
            _ => None,
        };
        when.ok_or_else(|| Refused::InvalidTime.into())
    }

    /// One recovery not sent before a time: `until`, a `preset` or a count of `minutes`, exactly one of them given.
    pub fn postpone(
        &self,
        id: &Value,
        thread: &Value,
        until: &Value,
        preset: &Value,
        minutes: &Value,
        actor: &str,
    ) -> Res<Value> {
        let key = interruption_id(id)?;
        let thread = thread_id(thread)?;
        let now = self.host.now();
        let when = self.postpone_until(now, until, preset, minutes)?;
        let (accepted, detail, state) = {
            let store = self.open_current()?;
            let (accepted, detail) = store
                .postpone(&key, &thread, &when, now, actor)
                .map_err(from_store)?;
            let state =
                record(&store, &key)?.map_or(Value::Null, |found| found.field("state").clone());
            (accepted, detail, state)
        };
        if !accepted {
            return Err(Asked::Postpone.refused(Refused::read(&detail)));
        }
        Ok(object(vec![
            ("interruption_id", Value::from(key.as_str())),
            ("thread_id", Value::from(thread.as_str())),
            ("state", state),
            ("not_before", detail),
            (
                "note",
                Value::from("not sent before then; every safety check still applies"),
            ),
        ]))
    }

    /// A person's own postponement taken away.
    pub fn unpostpone(&self, id: &Value, thread: &Value, actor: &str) -> Res<Value> {
        let key = interruption_id(id)?;
        let thread = thread_id(thread)?;
        let (accepted, detail, found) = {
            let store = self.open_current()?;
            let (accepted, detail) = store
                .unpostpone(&key, &thread, self.host.now(), actor)
                .map_err(from_store)?;
            let found = if accepted {
                record(&store, &key)?
            } else {
                None
            };
            (accepted, detail, found)
        };
        if !accepted {
            return Err(Asked::Unpostpone.refused(Refused::read(&detail)));
        }
        let woke = self.wake();
        let (state, eligible) = match &found {
            Some(found) => (
                found.field("state").clone(),
                public::eligible_at(found.as_value())?,
            ),
            None => (Value::Null, Value::Null),
        };
        Ok(object(vec![
            ("interruption_id", Value::from(key.as_str())),
            ("thread_id", Value::from(thread.as_str())),
            ("state", state),
            ("not_before", detail),
            ("eligible_at", eligible),
            ("woke", Value::Bool(woke)),
            (
                "note",
                Value::from("no longer postponed; every safety check still applies"),
            ),
        ]))
    }

    /// One exact held recovery let continue.
    pub fn release_hold(&self, id: &Value, thread: &Value, actor: &str) -> Res<Value> {
        let key = interruption_id(id)?;
        let thread = thread_id(thread)?;
        let (released, detail) = {
            let store = self.open_current()?;
            store
                .release_hold(&key, &thread, self.host.now(), actor)
                .map_err(from_store)?
        };
        if !released {
            return Err(Asked::Release.refused(Refused::read(&detail)));
        }
        let woke = self.wake();
        Ok(object(vec![
            ("interruption_id", Value::from(key.as_str())),
            ("thread_id", Value::from(thread.as_str())),
            ("state", detail),
            ("woke", Value::Bool(woke)),
            (
                "note",
                Value::from("nothing is sent now; every safety check still applies"),
            ),
        ]))
    }

    /// How much one conversation asks first.
    pub fn set_thread_tier(
        &self,
        thread: &Value,
        tier: &Value,
        id: &Value,
        actor: &str,
    ) -> Res<Value> {
        let thread = thread_id(thread)?;
        let tiers = car_policy::settings::vocab_gen::settings::TIERS;
        let known = match tier {
            Value::Null => true,
            Value::Str(text) => text.as_str().is_some_and(|word| tiers.contains(&word)),
            _ => false,
        };
        if !known {
            return refuse("invalid tier", "invalid_tier");
        }
        let store = self.open_current()?;
        if !matches!(id, Value::Null) {
            let key = interruption_id(id)?;
            bound_record(&store, &key, &thread)?;
        }
        let result = store
            .set_thread_tier(&thread, tier, self.host.now(), actor)
            .map_err(from_store)?;
        Ok(object(vec![
            ("thread_id", Value::from(thread.as_str())),
            ("tier", get(&result, "tier").clone()),
            ("held", get(&result, "held").clone()),
        ]))
    }

    /// Every pending recovery stopped, one exact interruption at a time.
    pub fn cancel_all_pending(&self, actor: &str) -> Res<Value> {
        let records = self.open_current()?.pending_records().map_err(from_store)?;
        let (mut cancelled, mut finished, mut failed) = (0i64, 0i64, 0i64);
        for each in &records {
            match self.cancel_interruption(each.field("interruption_id"), actor) {
                Err(Failure::Control(_)) => failed += 1,
                Err(other) => return Err(other),
                Ok(result) => {
                    if pyval::get(&result, "changed").is_ok_and(pyval::truthy) {
                        cancelled += 1;
                    } else {
                        finished += 1;
                    }
                }
            }
        }
        Ok(object(vec![
            ("requested", Value::from(records.len() as i64)),
            ("cancelled", Value::from(cancelled)),
            ("already_finished", Value::from(finished)),
            ("failed", Value::from(failed)),
        ]))
    }

    /// Finished recoveries hidden from History; nothing deleted.
    pub fn clear_history(&self, actor: &str) -> Res<Value> {
        self.clear_asked(&Map::new(), actor)
    }

    /// The Dashboard says what its question was about: `recoveries`, or `through`, when it was put. Without either, all.
    pub(crate) fn clear_asked(&self, asked: &Map, actor: &str) -> Res<Value> {
        let invalid = |what| {
            Failure::Control(ControlError::plain(format!(
                "clear-history: invalid {what}"
            )))
        };
        let recoveries = match asked.get("recoveries") {
            None => None,
            Some(Value::Array(ids)) => Some(
                ids.iter()
                    .map(|id| Ok(interruption_id(id)?.as_str().to_owned()))
                    .collect::<Res<Vec<_>>>()?,
            ),
            Some(_) => return Err(invalid("recoveries")),
        };
        let through = match asked.get("through") {
            None => None,
            Some(at) => match number(at).filter(|at| at.is_finite()) {
                Some(at) => Some(at),
                None => return Err(invalid("through")),
            },
        };
        let question = car_store::actions::Question {
            recoveries,
            through,
        };
        let store = self.open_current()?;
        let hidden = store
            .hide_asked(self.host.now(), actor, &question)
            .map_err(from_store)?;
        Ok(Value::Object(hidden))
    }
}
