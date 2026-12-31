//! `Runtime.eligibility` (P19) and `Runtime.sessions` (P18) (`runtime.py`).

use std::collections::BTreeMap;

use car_policy::plug::{Point, SessionKind, Widening, answers};

use super::{HookResult, Runtime};
use crate::capabilities::Said;
use crate::vocabulary::{ArmingState, JournalCode};

impl Runtime {
    /// `eligibility()`: the Widening words every capability on at ELIGIBILITY names, together - or None (DEFER).
    pub fn eligibility(&self) -> HookResult<Option<Vec<String>>> {
        Ok(self.widenings()?.map(|words| {
            words
                .into_iter()
                .map(|word| word.as_str().to_owned())
                .collect()
        }))
    }

    pub(crate) fn widenings(&self) -> HookResult<Option<Vec<Widening>>> {
        self.words_at(Point::Eligibility, answers::widenings, |word| word.as_str())
    }

    /// `sessions()`: the SessionKind words every capability on at SESSIONS names, together - or None (DEFER).
    pub fn sessions(&self) -> HookResult<Option<Vec<String>>> {
        Ok(self.session_kinds()?.map(|words| {
            words
                .into_iter()
                .map(|word| word.as_str().to_owned())
                .collect()
        }))
    }

    pub(crate) fn session_kinds(&self) -> HookResult<Option<Vec<SessionKind>>> {
        self.words_at(Point::Sessions, answers::session_kinds, |word| {
            word.as_str()
        })
    }

    fn words_at<T>(
        &self,
        point: Point,
        words_of: fn(&[car_machine::json::Value]) -> Vec<T>,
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
            let said = match self.call(definition, |code| {
                if point == Point::Sessions {
                    code.sessions()
                } else {
                    code.eligibility()
                }
            }) {
                Ok(said) => said,
                Err(raised) => {
                    self.try_tripped(definition, None, &raised)?;
                    continue;
                }
            };
            // `kinds_of` / `widening_of`: the words in a set, a frozenset or a tuple, and nothing for anything else.
            let answer = match &said {
                Said::Tuple(items) | Said::Set(items) => words_of(items),
                _ => Vec::new(),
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
