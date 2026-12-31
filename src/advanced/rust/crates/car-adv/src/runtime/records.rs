//! `Runtime.records` (P2) and the edition's own records' other points (`runtime.py`).

use std::collections::BTreeSet;

use car_machine::domain::record::RecordRef;
use car_machine::json::Value;
use car_policy::plug::hands::RECORDS_LIMIT;
use car_policy::plug::{KeptRecovery, Point, RecordCandidates, RecordQuery, View};

use super::ask::{hook, null_answer};
use super::{HookFault, HookResult, Runtime, caught, field, key_value, number};
use crate::capabilities::Said;
use crate::engine::chat::CAPABILITY as CHAT;
use crate::engine::promptqueue::CAPABILITY as PROMPT_QUEUE;
use crate::engine::supervise::raised;
use crate::kept::Kept;
use crate::state::resets::{MESSAGE, UNLAUNCHED_AFTER};
use crate::vocabulary::{ArmingState, JournalCode};
use car_adv_policy::cloud::ID as CLOUD;
use car_machine::lax::FaultKind;

mod homes;
mod off;

/// What the looks at the records keep between them: how many looks there were, and which records handed to core are
/// the chat's.
pub(super) struct Handed {
    turn: Kept<usize>,
    chats: Kept<BTreeSet<String>>,
}

impl Default for Handed {
    fn default() -> Handed {
        Handed {
            turn: Kept::new(0),
            chats: Kept::new(BTreeSet::new()),
        }
    }
}

/// A raise of `handed` or `watched` (a row without a key it reads): not a refusal of the state - it goes on out of
/// `records`, as the reference's `except StateError` lets it.
fn raise_on(class: &'static str) -> crate::state::Error {
    crate::state::Error::Python(class, String::new())
}

impl Runtime {
    /// `records(view)`: the records of this edition's own that core is to try, or to watch - every message in flight
    /// (handed back first where its launch never began), then what each capability that is on answers.
    pub fn records(&self, view: &dyn View) -> HookResult<Vec<Value>> {
        self.record_candidates(view.into())
            .map(RecordCandidates::into_values)
    }

    pub(crate) fn record_candidates(&self, q: RecordQuery<'_>) -> HookResult<RecordCandidates> {
        let view = q.view;
        let now = |runtime: &Runtime| Value::Float(runtime.now());
        let after = Value::Float(UNLAUNCHED_AFTER);
        // What an off could not end is over before anything is offered.
        let owing = caught(self.end_owed())?.is_none();
        // A claim whose launch never began is handed back first (state/resets.release_unlaunched); tried again at the
        // next P2 where the state refuses.
        if !view.watch_only() {
            let released = (|| -> Result<(), crate::state::Error> {
                self.state.release_unlaunched(&now(self))?;
                self.state
                    .release_unlaunched_continuations(&after, &now(self))?;
                self.state.release_unlaunched_prompts(&after, &now(self))?;
                self.state.release_unlaunched_chats(&after, &now(self))?;
                Ok(())
            })();
            caught(released)?;
        }
        // A read a test replaced on the runtime's state (`runtime.state.messages_in_flight = lambda: []`) is the test's
        // (runtime/faults.rs `Faults::replaced`, a test seam); the state's own otherwise.
        let read = |method: &str,
                    own: &dyn Fn() -> Result<Vec<crate::state::sql::Row>, crate::state::Error>| {
            match self.faults.replaced(method) {
                Some(replaced) => replaced(),
                None => own(),
            }
        };
        let mut unproven = Vec::new();
        let mut over = Vec::new();
        let flying = (|| -> Result<Vec<Option<Value>>, crate::state::Error> {
            let mut flying: Vec<Option<Value>> = Vec::new();
            let home = std::cell::OnceCell::new();
            let current = || {
                home.get_or_init(|| crate::codex::home::codex_home(&self.paths).ok())
                    .clone()
            };
            let rules = read("messages_in_flight", &|| self.state.messages_in_flight())?;
            let mut rules = self.at_home(MESSAGE, rules, current(), &mut over)?;
            let at_launch = |rule: &crate::state::sql::Row| {
                let at = |name: &str| number(crate::state::sql::get(rule, name));
                at("launching_at").filter(|_| at("sent_at").is_none())
            };
            if rules.iter().any(|rule| at_launch(rule).is_some()) {
                // Also with reset messages off: from its launch on, one a watcher that ended left there is watched.
                let _ = self.state.settle_launched_messages();
            }
            for rule in &mut rules {
                if let Some(launched) = at_launch(rule) {
                    rule.insert("sent_at".into(), launched.into());
                }
            }
            for rule in rules {
                flying.push(crate::engine::resetmessage::handed(&rule).map_err(raise_on)?);
            }
            for row in read("continuations_in_flight", &|| {
                self.state.continuations_in_flight()
            })? {
                flying.push(crate::engine::continued::handed(&Value::Object(row)));
            }
            let prompts = read("prompts_in_flight", &|| self.state.watched_prompts(current))?;
            if let (false, Some(definition)) = (prompts.is_empty(), self.registry.get(PROMPT_QUEUE))
            {
                let _ = self.call_own(definition, |code| {
                    code.recall(&prompts);
                    Some(Ok(()))
                });
            }
            if prompts.iter().any(|row| {
                let none = |name: &str| matches!(crate::state::sql::get(row, name), Value::Null);
                none("sent_at") && !none("launching_at")
            }) {
                // Where the state refuses, the next look asks again.
                let _ = self.state.settle_launched_prompts();
            }
            for row in prompts {
                if !row.contains_key("home_note") || current().is_none() {
                    continue;
                }
                if crate::state::prompts::matches_home(&row, current) {
                    flying.push(crate::engine::promptqueue::handed(&Value::Object(row)));
                } else if let Some(sent) = row.get("sent_at").and_then(number) {
                    // No queue or history query in the other home. The next ordinary
                    // look retries a failed write, including when watching only.
                    let at = self.now();
                    if at - sent >= crate::engine::promptqueue::DUE_FOR
                        && matches!(self.state.finish_unwatched(row.clone(), at), Ok(true))
                    {
                        unproven.push(row);
                    }
                }
            }
            // v0.6.19: the chat's messages in flight - none taken back in a queue the forced stop paused (v0.6.26, M1).
            let chats = read("chats_in_flight", &|| self.state.chats_in_flight())?;
            *self.records.chats.borrow_mut() = chats
                .iter()
                .map(|row| key_value(crate::state::sql::get(row, "record_id")))
                .collect();
            for row in self.at_home(CHAT, chats, current(), &mut over)? {
                let thread = row.get("thread_id").cloned().unwrap_or(Value::Null);
                let stops: Vec<Value> = self
                    .state
                    .continuations(&Value::Null, &thread, &Value::Null)?
                    .into_iter()
                    .map(Value::Object)
                    .collect();
                flying.push(
                    crate::engine::chat::watched(&Value::Object(row), self.now(), &stops)
                        .map_err(raise_on)?,
                );
            }
            Ok(flying)
        })();
        // Told even where a later read above was refused: these rows are not seen again.
        // A scheduled message this edition ended unproven itself, because another home is driven: what follows is what
        // follows core's own word for one.
        for mut row in unproven {
            let capability = Value::from(PROMPT_QUEUE);
            let at = Value::Float(self.now());
            caught(
                self.state
                    .counted(&capability, &Value::from("unknown"), &at),
            )?;
            row.insert("capability".into(), capability);
            row.insert("trip".into(), Value::Bool(true));
            self.follow_move(&row, "unproven")?;
        }
        for record in over {
            self.record_moved(&record.into(), "unproven")?;
        }
        let flying = caught(flying)?.unwrap_or_default();
        // P2's eight: the longest in flight first, from a place that moves on each tick when there are more than core
        // takes; then one due of each capability in the registry's order, then the rest.
        let mut flying: Vec<Value> = flying.into_iter().flatten().collect();
        let sent_at = |record: &Value| {
            number(field(record, "sent_at"))
                .filter(|at| *at != 0.0)
                .unwrap_or(0.0)
        };
        flying.sort_by(|a, b| {
            sent_at(a)
                .partial_cmp(&sent_at(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let turn = self.records.turn.get();
        if flying.len() > RECORDS_LIMIT {
            let start = (turn * RECORDS_LIMIT) % flying.len();
            flying.rotate_left(start);
        }
        self.records.turn.set(turn + 1);
        if view.watch_only() || owing {
            flying.truncate(RECORDS_LIMIT);
            return Ok(RecordCandidates::new(flying));
        }
        let states = self.try_states(false, &[])?;
        let mut due: Vec<Vec<Value>> = Vec::new();
        for definition in self.registry.at(Point::Records) {
            let state = states.state_of(&definition.id);
            if state == ArmingState::Shadow {
                self.watched_records(definition, view)?;
                continue;
            }
            if state != ArmingState::Armed {
                continue;
            }
            let answer = match self.call(definition, |code| code.records(view)) {
                Ok(answer) => answer,
                Err(raised) => {
                    self.try_tripped(definition, None, &raised)?;
                    continue;
                }
            };
            let found = match answer {
                Said::Value(value) => value.into_array().ok(),
                Said::Tuple(found) => Some(found),
                _ => None,
            };
            if definition.id == CHAT {
                let ids = found.iter().flatten();
                let ids = ids.map(|record| key_value(field(record, "record_id")));
                self.records.chats.borrow_mut().extend(ids);
            }
            due.extend(found);
        }
        // More than core takes: each answer from one place on every look, so none waits behind others that cannot go.
        if flying.len() + due.iter().map(Vec::len).sum::<usize>() > RECORDS_LIMIT {
            for answer in due.iter_mut().filter(|answer| !answer.is_empty()) {
                let start = (turn + 1) % answer.len();
                answer.rotate_left(start);
            }
        }
        let firsts = due.iter().filter_map(|answer| answer.first()).cloned();
        let rest = due.iter().flat_map(|answer| answer.iter().skip(1)).cloned();
        let held = self.holders(&states)?;
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut found = Vec::new();
        for record in flying.into_iter().chain(firsts).chain(rest) {
            let key = match &record {
                Value::Object(map) => map
                    .get("record_id")
                    .filter(|key| !matches!(key, Value::Null))
                    .map(key_value),
                _ => None,
            };
            let Some(key) = key else {
                continue;
            };
            if self.held(&held, &record) {
                continue; // held back this tick (usage_pause's `holds`)
            }
            if seen.insert(key) {
                found.push(record);
            }
        }
        Ok(RecordCandidates::new(found))
    }

    /// `_holders(states)`: the `holds` of every capability on (v0.6.16-beta.3, usage_pause); each says whether a record
    /// of the edition's own waiting is held back this tick, True only. One that raises holds nothing; a code without
    /// `holds` answers None and holds nothing. The codes are made here, as `_own(self._code_of(definition), ...)` is.
    fn holders(&self, states: &crate::arming::States) -> HookResult<Vec<String>> {
        let mut found = Vec::new();
        for definition in self.registry.iter() {
            if states.state_of(&definition.id) != ArmingState::Armed {
                continue;
            }
            self.code_of(definition)?;
            found.push(definition.id.clone());
        }
        Ok(found)
    }

    /// The recoveries this edition keeps in a place of its own, while what sends them is on.
    pub fn recoveries(&self) -> HookResult<Vec<KeptRecovery>> {
        let on = || {
            self.try_states(false, &[])
                .map(|states| states.state_of(CLOUD))
        };
        let mut ticking = self.registry.at(Point::Tick).into_iter();
        let Some(definition) = ticking.find(|each| each.id == CLOUD) else {
            return Ok(Vec::new());
        };
        if on()? != ArmingState::Armed {
            return Ok(Vec::new());
        }
        Ok(self
            .call_own(definition, |code| {
                let kept = code.recoveries()?;
                Some(kept.map_err(|error| raised(&error)))
            })?
            .transpose()?
            .unwrap_or_default())
    }

    /// Whether a capability that is on, other than `asking`, holds a continuation of this edition back now.
    pub(crate) fn holds_back(&self, asking: &str) -> bool {
        let states = self.states.borrow().clone();
        let waiting = [("state", "waiting"), ("purpose", "continuation")]
            .map(|(name, word)| (name.into(), Value::from(word)));
        let on = |id: &&String| states.state_of(id) == ArmingState::Armed && *id != asking;
        let holders = self.registry.iter().map(|definition| &definition.id);
        let holders: Vec<_> = holders.filter(on).cloned().collect();
        self.held(&holders, &Value::Object(waiting.into_iter().collect()))
    }

    /// Whether one of `holders` holds `record` back this tick (`holds(dict(record)) is True`).
    fn held(&self, holders: &[String], record: &Value) -> bool {
        holders.iter().any(|id| {
            self.registry.get(id).is_some_and(|definition| {
                matches!(
                    self.call_own(definition, |code| code.holds(record)),
                    Ok(Some(Ok(Value::Bool(true))))
                )
            })
        })
    }

    /// `_watched_records(definition, view)`: P2 for a watched capability - each row it would hand core now, as its
    /// code decides it (`watched_due`, looked up with `getattr`), journalled once as what it would have sent.
    fn watched_records(
        &self,
        definition: &crate::registry::CapabilityDef,
        view: &dyn View,
    ) -> HookResult<()> {
        let keys = match self.call_own(definition, |code| code.watched_due(view)) {
            Err(raised) => return Err(raised.into()),
            Ok(None) => return Ok(()),
            Ok(Some(Err(_))) => return Ok(()), // a watched one's look costs nothing, and trips nothing
            Ok(Some(Ok(keys))) => keys,
        };
        // `for key in keys or ()`: a false answer is none; one that is not iterable raises out of P2.
        let keys: Vec<Value> = if !keys.truthy() {
            Vec::new()
        } else {
            let items = match keys {
                Said::Tuple(items) | Said::Set(items) => Some(items),
                Said::Value(value) => match value.into_array() {
                    Ok(items) => Some(items),
                    Err(value) => match &value {
                        Value::Object(map) => {
                            Some(map.keys().map(|key| Value::Str(key.clone())).collect())
                        }
                        Value::Str(text) => Some(
                            text.as_str()
                                .unwrap_or_default()
                                .chars()
                                .map(|each| Value::Str(each.to_string().into()))
                                .collect(),
                        ),
                        _ => None,
                    },
                },
                _ => None,
            };
            items.ok_or(HookFault::of(FaultKind::WrongKind))?
        };
        for key in keys {
            if let Value::Str(_) = key {
                let mut record = car_machine::json::Map::new();
                record.insert("interruption_id".into(), key);
                let record = Value::Object(record);
                self.once(
                    JournalCode::WouldHave,
                    definition,
                    Point::Records,
                    Point::Records.as_str(),
                    Some(&record),
                )?;
            }
        }
        Ok(())
    }

    /// `_own_record_answer(point, arguments)`: P5 and P15 for a record of this edition's own - the prompt queue's
    /// pictures, the chat's own channel while chat is on, and NULL's answer for everything else.
    pub(crate) fn own_record_answer(
        &self,
        point: Point,
        record: RecordRef<'_>,
    ) -> HookResult<Said> {
        if let Some(pictured) = self.pictured_answer(point, record)? {
            return Ok(pictured);
        }
        let armed = self.try_states(false, &[])?.state_of(CHAT) == ArmingState::Armed;
        if point == Point::Delivery || (point == Point::Sender && armed) {
            let definition = self.registry.get(CHAT);
            // One handed out as a chat's stays one while its row cannot be read: looked for under another proof, it
            // would seem somebody else's, and be over while Codex still holds it.
            let id = field(record.as_value(), "record_id");
            let owned = definition.is_some()
                && (self.records.chats.borrow().contains(&key_value(id))
                    || matches!(caught(self.state.chat_by_record(id)), Ok(Some(Some(_)))));
            if let (true, Some(definition)) = (owned, definition) {
                return Ok(self.call(definition, |code| hook(code, point, &[record.as_value()]))?);
            }
        }
        Ok(null_answer(point))
    }

    /// `_pictured_answer(point, arguments)`: P5 and P15 for a scheduled message with pictures (v0.6.20).
    fn pictured_answer(&self, point: Point, record: RecordRef<'_>) -> HookResult<Option<Said>> {
        if !matches!(point, Point::Sender | Point::Delivery) {
            return Ok(None);
        }
        let Some(definition) = self.registry.get(PROMPT_QUEUE) else {
            return Ok(None);
        };
        if point == Point::Sender
            && self.try_states(false, &[])?.state_of(PROMPT_QUEUE) != ArmingState::Armed
        {
            return Ok(None);
        }
        // `if not code.images_of(record.as_value())`: inside the reference's try, so a raise - or no code - is None.
        match self.call_own(definition, |code| code.images_of(record.as_value())) {
            Ok(Some(Ok(images))) if images.truthy() => {}
            _ => return Ok(None),
        }
        Ok(self
            .call(definition, |code| hook(code, point, &[record.as_value()]))
            .ok())
    }
}
