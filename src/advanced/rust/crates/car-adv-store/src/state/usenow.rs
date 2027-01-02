//! "Use a banked reset now": a credit's rule that is due from its first moment, made in one write.

use car_machine::json::NULL;

use super::errors::{Error, Result};
use super::resets::{CREDIT, CREDIT_RULES_LIMIT, PENDING, family};
use super::session::AdvancedState;
use super::sql::{self, float, string};
use crate::vocabulary::{Refusal, RuleState};

impl AdvancedState {
    /// The id of the new rule for the window filled now, `due` at the person's word. A refusal leaves no rule: one still
    /// counting would spend a credit although the person was told that nothing was done.
    pub fn add_ready_credit(
        &self,
        home: &str,
        source: Option<i64>,
        bucket: &str,
        minutes: i64,
        due: f64,
    ) -> Result<i64> {
        if home.is_empty() {
            return Err(Error::stale());
        }
        let (bucket, minutes) = family(&string(bucket), &minutes.into())?;
        let now = self.now(&NULL)?;
        self.writing(|connection| {
            if let Some(id) = source {
                // Keep the family selected by the click. Recheck ownership and
                // cancellation in the same write that makes the approval.
                let ready = "SELECT 1 FROM reset_rules WHERE rule_id=?
                    AND capability='reset_credit' AND state='ready'";
                if !super::homes::here(connection, "main", CREDIT, id, Some(home.to_owned()))?
                    || !sql::exists(connection, ready, &[id.into()])?
                {
                    return Err(Error::refused(Refusal::UnknownRule.as_str()));
                }
                // An older ready rule may have no owner yet.
                let owner = "SELECT 1 FROM options WHERE capability='reset_credit'
                             AND choice GLOB 'home:*' AND value=?";
                if !sql::exists(connection, owner, &[id.into()])? {
                    super::homes::save(connection, CREDIT, id, home)?;
                }
            }
            let mut waiting = vec![CREDIT.into()];
            waiting.extend(sql::words(PENDING));
            let count = sql::number(
                connection,
                "SELECT count(*) FROM reset_rules WHERE capability=? AND state IN (?,?,?)",
                &waiting,
            )?;
            if count >= CREDIT_RULES_LIMIT {
                return Err(Error::refused(Refusal::ResetsFull.as_str()));
            }
            let id = sql::insert(
                connection,
                "INSERT INTO reset_rules (capability, bucket, minutes, ordinal, repeat, ask_first, created_at, state, \
                 due_at) VALUES (?,?,?,0,0,0,?,?,?)",
                &[
                    CREDIT.into(),
                    bucket.clone(),
                    minutes.clone(),
                    float(now),
                    RuleState::Ready.as_str().into(),
                    float(due),
                ],
            )?;
            super::homes::save(connection, CREDIT, id, home)?;
            Ok(id)
        })
    }
}
