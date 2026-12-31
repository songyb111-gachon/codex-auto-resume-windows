//! A usage observation from a single home-validated session. The caller must
//! establish the two identities independently. A meter snapshot cannot do so.
use super::credits::get;
use car_adv_policy::cloud::Scope;
use car_adv_policy::cloud_time::{self, Owner, Usage};
use car_machine::domain::usage::{MAX_WINDOWS, UsageDecision};
use car_machine::json::Value::{self, Bool, Float, Int, Null, Object, Str};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Hold {
    Identity,
    Permission,
    Spending,
    Malformed,
    /// No bucket says whether there are credits.
    Credits,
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

/// What a bucket says beside its windows.
struct Terms {
    spending: bool,
    reported: bool,
    credits: Option<bool>,
}

fn terms(bucket: &Value) -> Result<Terms, Hold> {
    let Some(Bool(limit)) = get(bucket, "spendControlReached") else {
        return Err(Hold::Malformed);
    };
    let (reported, spent) = match get(bucket, "rateLimitReachedType") {
        None | Some(Null) => (false, false),
        Some(Str(kind)) => match kind.as_str() {
            Some("rate_limit_reached") => (true, false),
            Some(
                "workspace_owner_credits_depleted"
                | "workspace_member_credits_depleted"
                | "workspace_owner_usage_limit_reached"
                | "workspace_member_usage_limit_reached",
            ) => (false, true),
            _ => return Err(Hold::Malformed),
        },
        _ => return Err(Hold::Malformed),
    };
    let credits = match get(bucket, "credits") {
        None | Some(Null) => None,
        Some(info) => match get(info, "hasCredits") {
            Some(Bool(has)) => Some(*has || matches!(get(info, "unlimited"), Some(Bool(true)))),
            _ => return Err(Hold::Malformed),
        },
    };
    Ok(Terms {
        spending: *limit || spent,
        reported,
        credits,
    })
}

/// The person with the workspace, as the account's reply names it and as the usage's does. None: it does not say, and an
/// address or a plan stands in for neither.
pub fn scopes(account: &Value, usage: &Value) -> (Option<Scope>, Option<Scope>) {
    let name = |found: &_, key| {
        get(found, key)
            .and_then(car_machine::pyval::text)
            .map(str::to_owned)
    };
    let Some(viewer) = name(account, "userId") else {
        return (None, None);
    };
    let signed_in =
        get(account, "workspaceRouting").and_then(|routing| name(routing, "chatgptAccountId"));
    let scope = |workspace: Option<String>| Scope::new(&viewer, &workspace?);
    (scope(signed_in), scope(name(usage, "accountId")))
}

/// One usage reply as the rule by time reads it. It asks for no announced reset: the opening is a reading that is open.
#[derive(Debug, PartialEq)]
pub struct Observed {
    pub reading: cloud_time::Reading,
    /// The fullest ordinary window. The cadence of the readings follows it.
    pub percent: Option<f64>,
    /// When the used up windows are open again, as Codex announces it. Only waking this PC rests on it.
    pub resets_at: Option<i64>,
}

/// Only the ordinary bucket opens or closes. Credits or a spending limit in any bucket are `Paid`. An error is a reading
/// that says nothing and is not kept.
pub fn observe(
    owner: &Owner,
    account: Option<&Scope>,
    usage: Option<&Scope>,
    reply: &Value,
    at: i64,
) -> Result<Observed, Hold> {
    let same = |scope: Option<&Scope>| scope.is_some_and(|s| s.digest() == owner.scope());
    if !same(account) || !same(usage) {
        return Err(Hold::Identity);
    }
    if at <= 0 {
        return Err(Hold::Stale);
    }
    let allowed = match get(reply, "ordinaryUsageAllowed") {
        None | Some(Null) => None,
        Some(Bool(allowed)) => Some(*allowed),
        _ => return Err(Hold::Malformed),
    };
    let mut buckets = Vec::new();
    match get(reply, "rateLimitsByLimitId") {
        None | Some(Null) => {}
        Some(Object(rows)) if rows.len() <= MAX_WINDOWS => {
            buckets.extend(
                rows.iter()
                    .map(|(name, row)| (name.as_str() == Some("codex"), row)),
            );
        }
        _ => return Err(Hold::Malformed),
    }
    // The older field repeats the ordinary bucket. Where the two differ the fuller one counts.
    let older = get(reply, "rateLimits").filter(|row| !matches!(row, Null));
    buckets.extend(older.map(|row| (true, row)));
    let (mut spending, mut reported) = (false, false);
    let (mut credits, mut percent) = (None, None::<f64>);
    let mut resets_at = None;
    for (ordinary, bucket) in buckets {
        let terms = terms(bucket)?;
        spending |= terms.spending;
        if let Some(has) = terms.credits {
            credits = Some(credits.unwrap_or(false) || has);
        }
        if !ordinary {
            continue;
        }
        reported |= terms.reported;
        for slot in ["primary", "secondary"] {
            let Some(window) = get(bucket, slot).filter(|window| !matches!(window, Null)) else {
                continue;
            };
            let used = match get(window, "usedPercent") {
                Some(Int(n)) => n.as_i64().map(|n| n as f64),
                Some(Float(used)) => Some(*used),
                _ => None,
            };
            let used = used.filter(|used| used.is_finite() && *used >= 0.0);
            let used = used.ok_or(Hold::Malformed)?;
            percent = Some(percent.map_or(used, |most| most.max(used)));
            if used >= 100.0
                && let Some(Int(at)) = get(window, "resetsAt")
            {
                resets_at = resets_at.max(at.as_i64());
            }
        }
    }
    let usage = match Usage::of(percent, allowed, credits, spending) {
        // A limit is reported and nothing else says which: neither open nor closed.
        Some(Usage::Open) if reported => return Err(Hold::Permission),
        Some(usage) => usage,
        None if credits.is_none() => return Err(Hold::Credits),
        None => return Err(Hold::Permission),
    };
    Ok(Observed {
        reading: cloud_time::Reading {
            owner: owner.clone(),
            usage,
            at,
        },
        percent,
        resets_at,
    })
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
        let mut check = |bucket| -> Result<(), Hold> {
            let terms = terms(bucket)?;
            if terms.spending {
                return Err(Hold::Spending);
            }
            reported |= terms.reported;
            if let Some(has) = terms.credits {
                credits = Some(credits.unwrap_or(false) || has);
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
                            Some(Int(n)) if n.as_i64().is_some_and(|x| (0..100).contains(&x)) => {}
                            Some(Float(x)) if (0.0..100.0).contains(x) => {}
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
