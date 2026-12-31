//! `Runtime.eligibility` (P19) and `Runtime.sessions` (P18) (`runtime.py`).

use std::collections::BTreeMap;

use car_policy::plug::{Answer, Point, SessionKind, Widening};

use super::{HookResult, Runtime};
use crate::capabilities::{Code, Reply};
use crate::vocabulary::{ArmingState, JournalCode};

impl Runtime {
    /// `eligibility()`: the Widening words every capability on at ELIGIBILITY names, together - or None (DEFER).
    pub(crate) fn widenings(&self) -> HookResult<Option<Vec<Widening>>> {
        self.words_at(
            Point::Eligibility,
            |code| code.eligibility(),
            |word| word.as_str(),
        )
    }

    /// `sessions()`: the SessionKind words every capability on at SESSIONS names, together - or None (DEFER).
    pub(crate) fn session_kinds(&self) -> HookResult<Option<Vec<SessionKind>>> {
        self.words_at(
            Point::Sessions,
            |code| code.sessions(),
            |word| word.as_str(),
        )
    }

    fn words_at<T>(
        &self,
        point: Point,
        ask: fn(&mut dyn Code) -> Reply<Vec<T>>,
        spelling: fn(&T) -> &'static str,
    ) -> HookResult<Option<Vec<T>>> {
        let definitions = self.registry.at(point);
        if definitions.is_empty() {
            return Ok(None);
        }
        let states = self.try_states(false, &[])?;
        let mut found = BTreeMap::new();
        for definition in definitions {
            let state = states.state_of(&definition.id);
            if state == ArmingState::Off {
                continue;
            }
            let answer = match self.call(definition, ask) {
                Ok(Answer::Is(answer)) => answer,
                Ok(Answer::Defer) => continue,
                Err(raised) => {
                    self.try_tripped(definition, None, &raised)?;
                    continue;
                }
            };
            if answer.is_empty() {
                continue;
            }
            if state == ArmingState::Shadow {
                self.once(
                    JournalCode::WouldHave,
                    definition,
                    point,
                    point.as_str(),
                    None,
                )?;
                continue;
            }
            self.once(JournalCode::Acted, definition, point, point.as_str(), None)?;
            found.extend(answer.into_iter().map(|word| (spelling(&word), word)));
        }
        Ok(if found.is_empty() {
            None
        } else {
            Some(found.into_values().collect())
        })
    }
}
