//! A usage observation from a single home-validated session. The caller must
//! establish the two identities independently. A meter snapshot cannot do so.
use super::credits::get;
use car_adv_policy::cloud::Scope;
use car_machine::domain::usage::{MAX_WINDOWS, UsageDecision};
use car_machine::json::{
    Value,
    Value::{Bool, Null, Object, Str},
};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Hold {
    Identity,
    Permission,
    Spending,
    Malformed,
    Block,
    Reset,
    Stale,
    Unmeasured,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Reading<'a> {
    scope: &'a Scope,
    at: i64,
    allowed: bool,
    blocked: bool,
    reset_at: Option<i64>,
    credits: Option<bool>,
    reported: bool,
}

impl<'a> Reading<'a> {
    pub fn read(
        expected: &'a Scope,
        account: Option<&Scope>,
        usage: Option<&Scope>,
        reply: &Value,
        at: i64,
    ) -> Result<Self, Hold> {
        if account != Some(expected) || usage != Some(expected) {
            return Err(Hold::Identity);
        }
        if at <= 0 {
            return Err(Hold::Stale);
        }
        let Some(Bool(allowed)) = get(reply, "ordinaryUsageAllowed") else {
            return Err(Hold::Permission);
        };
        let mut credits = None;
        let mut reported = false;
        let mut check = |bucket: &Value| -> Result<(), Hold> {
            match get(bucket, "spendControlReached") {
                Some(Bool(true)) => return Err(Hold::Spending),
                Some(Bool(false)) => {}
                _ => return Err(Hold::Malformed),
            }
            match get(bucket, "rateLimitReachedType") {
                None | Some(Null) => {}
                Some(Str(kind)) if kind.as_str() == Some("rate_limit_reached") => reported = true,
                Some(Str(kind))
                    if matches!(
                        kind.as_str(),
                        Some(
                            "workspace_owner_credits_depleted"
                                | "workspace_member_credits_depleted"
                                | "workspace_owner_usage_limit_reached"
                                | "workspace_member_usage_limit_reached"
                        )
                    ) =>
                {
                    return Err(Hold::Spending);
                }
                _ => return Err(Hold::Malformed),
            }
            if let Some(info) = get(bucket, "credits").filter(|v| !matches!(v, Null)) {
                let Some(Bool(has)) = get(info, "hasCredits") else {
                    return Err(Hold::Malformed);
                };
                credits = Some(credits.unwrap_or(true) && *has);
            }
            Ok(())
        };
        let modern = match get(reply, "rateLimitsByLimitId") {
            Some(Object(rows)) if rows.len() <= MAX_WINDOWS => Some(rows),
            None | Some(Null) => None,
            _ => return Err(Hold::Malformed),
        };
        if let Some(rows) = modern {
            for (_, bucket) in rows {
                check(bucket)?;
            }
        }
        let legacy = get(reply, "rateLimits").filter(|v| !matches!(v, Null));
        if let Some(bucket) = legacy {
            check(bucket)?;
            // The ordinary parser selects the modern buckets. A contradictory
            // legacy snapshot must also hold a return.
            if modern.is_some_and(|m| !m.is_empty()) {
                for slot in ["primary", "secondary"] {
                    if let Some(raw) = get(bucket, slot).filter(|v| !matches!(v, Null)) {
                        match get(raw, "usedPercent") {
                            Some(Value::Int(n))
                                if n.as_i64().is_some_and(|x| (0..100).contains(&x)) => {}
                            Some(Value::Float(x)) if (0.0..100.0).contains(x) => {}
                            _ => return Err(Hold::Permission),
                        }
                    }
                }
            }
        }
        let normalized = car_codex::usage::usage_reply(reply).map_err(|_| Hold::Malformed)?;
        let answer = normalized.answer().map_err(|_| Hold::Malformed)?;
        if answer
            .windows()
            .is_some_and(|windows| windows.len() > MAX_WINDOWS)
        {
            return Err(Hold::Malformed);
        }
        let (blocked, reset_at) = match answer.decision() {
            UsageDecision::Available(_) => (reported, None),
            UsageDecision::Exhausted { reset_at } => (true, reset_at),
            UsageDecision::OrdinaryBlocked | UsageDecision::Unattributed => (true, None),
            UsageDecision::SpendOrCredits => return Err(Hold::Spending),
            _ => return Err(Hold::Malformed),
        };
        Ok(Self {
            scope: expected,
            at,
            allowed: *allowed,
            blocked,
            reset_at,
            credits,
            reported,
        })
    }

    pub fn reset_at(&self) -> Option<i64> {
        self.reset_at
    }
    pub fn blocked(&self) -> bool {
        self.blocked
    }

    /// Check both the sampling instant and the launch instant. Waiting with an
    /// early reading cannot turn it into a valid post-reset observation.
    pub fn returned(&self, blocked: &Reading<'_>, now: i64) -> Result<(), Hold> {
        if self.scope != blocked.scope {
            return Err(Hold::Identity);
        }
        if !(0..=30).contains(&now.saturating_sub(self.at)) {
            return Err(Hold::Stale);
        }
        if !blocked.blocked {
            return Err(Hold::Block);
        }
        if !self.allowed || self.blocked {
            return Err(Hold::Permission);
        }
        if blocked
            .reset_at
            .is_none_or(|reset| reset < blocked.at || self.at < reset.saturating_add(15))
        {
            return Err(Hold::Reset);
        }
        // A fresh local allowance alone has not been shown to restore Cloud
        // work in the same conversation. Hold until the return is measured.
        Err(Hold::Unmeasured)
    }
}
