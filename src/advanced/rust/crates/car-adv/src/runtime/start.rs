//! `Runtime.start_route` (P9), `Runtime.supervise` (P13) and `_held_start` (`runtime.py`).

use car_machine::json::{Str, Value};
use car_policy::plug::{
    Answer, Point, StartRequest, StartRoute, SupervisionDecision, SupervisionFacts, held_value,
};

use super::ask::{StrValue, null_answer};
use super::{HELD_WORDS, HookResult, Kept, Runtime, caught, field};
use crate::capabilities::Said;
use crate::registry::CapabilityDef;
use crate::vocabulary::{ArmingState, OffReason};

pub(super) struct HeldReasons {
    start: Kept<Option<Str>>,
    supervise: Kept<Option<Str>>,
}

impl HeldReasons {
    pub(super) fn new() -> Self {
        Self {
            start: Kept::new(None),
            supervise: Kept::new(None),
        }
    }
}

impl Runtime {
    pub(crate) fn read_start_held(&self) -> Option<Str> {
        self.held.start.borrow().clone()
    }

    pub(crate) fn read_supervise_held(&self) -> Option<Str> {
        self.held.supervise.borrow().clone()
    }

    pub(crate) fn start_request(
        &self,
        request: StartRequest<'_>,
    ) -> HookResult<Answer<Box<dyn StartRoute>>> {
        Ok(match self.start_route(request.fields)? {
            Said::StartRoute(route) => Answer::Is(route),
            _ => Answer::Defer,
        })
    }

    pub(crate) fn supervision_question(
        &self,
        facts: SupervisionFacts<'_>,
    ) -> HookResult<Answer<SupervisionDecision>> {
        Ok(crate::plug::decided(self.supervise(facts.fields)?).decision())
    }

    /// `start_route(request)`: P9, asked where Codex has just started this plugin's MCP server. What every capability
    /// here stands at is read afresh, with a fresh check of Codex for those stored on or watched; where none names a
    /// route, why is kept for core's line (`start_held`).
    pub fn start_route(&self, request: &Value) -> HookResult<Said> {
        let definitions = self.registry.at(Point::StartRoute);
        *self.held.start.borrow_mut() = None;
        if definitions.is_empty() {
            return Ok(null_answer(Point::StartRoute));
        }
        let live: Vec<&str> = definitions
            .iter()
            .map(|definition| definition.id.as_str())
            .collect();
        self.try_states(true, &live)?;
        let answer = self.ask(Point::StartRoute, &[request])?;
        if answer.is_defer() {
            *self.held.start.borrow_mut() = self.held_start(&definitions)?;
        }
        Ok(answer)
    }

    /// `start_held()`.
    pub fn start_held(&self) -> Value {
        held_value(self.read_start_held())
    }

    /// `supervise(facts)`: P13, asked by the launcher before it runs the watcher and once a watcher it ran has ended.
    pub fn supervise(&self, facts: &Value) -> HookResult<Said> {
        let definitions = self.registry.at(Point::Supervision);
        *self.held.supervise.borrow_mut() = None;
        if definitions.is_empty() {
            return Ok(null_answer(Point::Supervision));
        }
        let live: Vec<&str> = definitions
            .iter()
            .map(|definition| definition.id.as_str())
            .collect();
        self.try_states(true, &live)?;
        let answer = self.ask(Point::Supervision, &[facts])?;
        if answer.is_defer() && field(facts, "phase").as_str_value() == Some("start") {
            *self.held.supervise.borrow_mut() = self.held_start(&definitions)?;
        }
        Ok(answer)
    }

    /// `supervise_held()`.
    pub fn supervise_held(&self) -> Value {
        held_value(self.read_supervise_held())
    }

    /// `_held_start(definitions)`: why no capability named a route, as one word, for the first stored on or watched at
    /// the read; None where every one was stored off. One only held back gets its `held` line here.
    fn held_start(&self, definitions: &[&CapabilityDef]) -> HookResult<Option<Str>> {
        if self.unreadable.get() {
            return Ok(Some("unreadable".into()));
        }
        let why = self.arming().why();
        for definition in definitions {
            let word = match why.iter().find(|(id, _)| id == &definition.id) {
                Some((_, word)) => word.clone(),
                None => {
                    if self.since_of(&definition.id).is_none() {
                        continue; // stored off: nothing of it was on
                    }
                    if self.standing(&definition.id) == ArmingState::Armed {
                        "refused".to_owned() // asked, and named nothing core can carry out
                    } else {
                        OffReason::HookException.as_str().to_owned() // tripped off as it was asked
                    }
                }
            };
            if HELD_WORDS.contains(&word.as_str()) {
                caught(self.state.counted(
                    &Value::Str(definition.id.as_str().into()),
                    &Value::Str("held".into()),
                    &Value::Float(self.now()),
                ))?;
            }
            return Ok(Some(word.into()));
        }
        Ok(None)
    }
}
