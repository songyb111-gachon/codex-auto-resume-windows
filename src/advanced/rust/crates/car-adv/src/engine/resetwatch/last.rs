//! What reset_credit asks last, right before the one request that spends a credit.

use car_machine::json::Value;

use super::{CREDIT, Failed, Resets, get, is_word};
use crate::vocabulary::RuleState;

/// The mark of a spend written down and not asked for yet.
fn unasked(spend: &Value) -> String {
    format!("unasked:{}", car_machine::pytext::py_str(spend))
}

impl Resets {
    // The bounds cover every home. Only this home's fills can satisfy its rules.
    pub(crate) fn spends(
        &self,
        since: &Value,
    ) -> Result<(Vec<super::Row>, Vec<super::Row>), Failed> {
        self.call(|scoped| {
            let all = scoped.state.credit_spends(since)?;
            let Ok(home) = crate::codex::home::codex_home(&scoped.state.paths) else {
                return Ok((all, Vec::new()));
            };
            if home.is_empty() {
                return Ok((all, Vec::new()));
            }
            let others = scoped.state.elsewhere(CREDIT, &home)?;
            Ok(all.into_iter().partition(|row| others.has(row)))
        })
    }

    pub(crate) fn local_spends(&self, since: &Value) -> Result<Vec<super::Row>, Failed> {
        self.spends(since).map(|(_, local)| local)
    }

    /// Whether the capability is on, as the tick read it.
    pub fn on(&self) -> bool {
        self.bound
            .with(|scoped| scoped.handle().is_on())
            .unwrap_or(false)
    }

    /// Whether a rule may still spend: the capability not turned off since the tick, the rule neither cancelled nor over
    /// nor still counting.
    pub fn stands(&self, rule_id: &Value) -> Result<bool, Failed> {
        if self.call(|scoped| scoped.handle().turned_off())? {
            return Ok(false);
        }
        self.call(|scoped| {
            let Ok(home) = crate::codex::home::codex_home(&scoped.state.paths) else {
                return Ok(false);
            };
            let others = scoped.state.elsewhere(CREDIT, &home)?;
            Ok(scoped.state.reset_rule(rule_id)?.is_some_and(|rule| {
                !home.is_empty()
                    && !others.has(&rule)
                    && [RuleState::Ready.as_str(), RuleState::Held.as_str()]
                        .iter()
                        .any(|word| is_word(get(&rule, "state"), word))
            }))
        })
    }

    /// `spend` is written down; Codex was not asked for it yet.
    pub fn mark_unasked(&self, spend: &Value) -> Result<(), Failed> {
        self.call(|scoped| scoped.state.set_mark(CREDIT, &unasked(spend), Some(1)))
    }

    /// Codex is about to be asked for `spend`, or it is gone.
    pub fn mark_asked(&self, spend: &Value) -> Result<(), Failed> {
        self.call(|scoped| scoped.state.set_mark(CREDIT, &unasked(spend), None))
    }

    /// Whether Codex was certainly never asked for `spend`.
    pub fn never_asked(&self, spend: &Value) -> bool {
        self.call(|scoped| scoped.state.mark(CREDIT, &unasked(spend)))
            .is_ok_and(|mark| mark.is_some())
    }
}

impl super::Watch<'_> {
    /// The window may have gone when its last rule ended. Its spent occasions still exist.
    pub(super) fn reopened(&self, family: &super::Family) -> Result<super::Row, super::Raised> {
        let mut row = super::blank(&family.0, &family.1);
        let spends = self
            .resets
            .local_spends(&car_machine::json::NULL)
            .map_err(Failed::raised)?;
        let last = spends
            .iter()
            .filter(|r| super::family_of(r) == *family)
            .filter_map(|r| match get(r, "occasion") {
                Value::Int(n) => n.as_i64(),
                _ => None,
            })
            .max()
            .unwrap_or(0);
        row.insert("hits".into(), last.into());
        Ok(row)
    }
}
