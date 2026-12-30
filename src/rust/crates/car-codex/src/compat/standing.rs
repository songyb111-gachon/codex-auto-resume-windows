//! `compat/standing.py`: what a document says about a version - whether it may be used, which claim wins, and on
//! what evidence. Pure.

use car_machine::compat::model::{
    Advisory, Document, FUTURE_SKEW_SECONDS, MAX_SEQUENCE_LEAD, parse_version, product_key,
};
use car_machine::json::{Map, Value};
use car_machine::pyval::{self, Py};

use super::facts::{Capabilities, Checks, Standing, Verdict, word_of};

pub const VERIFIED: &str = "VERIFIED";
pub const CHECKED: &str = "CHECKED";
pub const COMPATIBLE: &str = "COMPATIBLE";
pub const FAILED_HERE: &str = "FAILED_HERE";
pub const INCOMPATIBLE: &str = "INCOMPATIBLE";
pub const UNKNOWN: &str = "UNKNOWN";
pub const PASS: &str = "PASS";
pub const FAIL: &str = "FAIL";
pub const UNAVAILABLE: &str = "UNAVAILABLE";
pub const NOT_APPLICABLE: &str = "NOT_APPLICABLE";
pub const RESULTS: [&str; 4] = [PASS, FAIL, UNAVAILABLE, NOT_APPLICABLE];

/// capability -> (the local checks that prove it, tier), in the reference's order.
pub const CAPABILITIES: [(&str, &[&str], &str); 16] = [
    (
        "engine_present",
        &["official_location", "version_runs", "single_candidate"],
        "conservative",
    ),
    (
        "exact_thread_recovery",
        &["official_location", "version_runs", "queue_flags"],
        "conservative",
    ),
    (
        "usage_limit_detection",
        &["history_schema", "state_schema"],
        "conservative",
    ),
    (
        "usage_reset_hint",
        &["history_schema", "sessions_directory"],
        "conservative",
    ),
    (
        "usage_probe",
        &["version_runs", "protocol_usage_method"],
        "conservative",
    ),
    (
        "thread_eligibility",
        &["state_schema", "sessions_directory"],
        "conservative",
    ),
    (
        "loaded_state_detection",
        &["lock_directory", "restart_manager"],
        "conservative",
    ),
    (
        "recovery_turn_tracking",
        &["history_schema", "queue_schema", "projection_table"],
        "conservative",
    ),
    (
        "queue_withdraw",
        &["version_runs", "protocol_delete_method", "queue_schema"],
        "conservative",
    ),
    ("outcome_observation", &["history_schema"], "conservative"),
    (
        "transient_classification",
        &["history_schema"],
        "conservative",
    ),
    (
        "projection_freshness",
        &["projection_table", "sessions_directory"],
        "conservative",
    ),
    ("empty_response_recovery", &[], "unsupported"),
    ("not_loaded_recovery", &[], "unsupported"),
    ("goal_continuation", &[], "unsupported"),
    ("subagent_recovery", &[], "unsupported"),
];

/// The engine-level checks of a backend the watcher accepted.
pub const ACCEPTED_CHECKS: [(&str, &str); 4] = [
    ("official_location", PASS),
    ("version_runs", PASS),
    ("queue_flags", PASS),
    ("single_candidate", PASS),
];

/// NU11 (NU11-13-DESIGN 1.4): the beta check `protocol_queue_add_method` - the engine's own generated schema offers
/// `thread/queue/add` (threadId, input) and `thread/queue/delete` - beside the generated vocabulary (vocab_gen's CHECKS
/// stay the tag's), as GF1 kept its words. Made only where `codex queue --help` ran and no longer offers the flags.
pub const QUEUE_ADD_CHECK: &str = "protocol_queue_add_method";
/// A database check and the read that can stand in for that one check.
pub const READ_CHECKS: [(&str, &str); 2] = [
    ("history_schema", "documented_history_read"),
    ("queue_schema", "documented_queue_read"),
];
pub const BETA_CHECKS: [&str; 3] = [QUEUE_ADD_CHECK, READ_CHECKS[0].1, READ_CHECKS[1].1];

pub(super) fn needs_read(checks: &Checks, key: &str) -> bool {
    matches!(checks.get(key), Some(Verdict::Fail | Verdict::Unavailable))
}

fn read_instead(checks: &Checks, capability: &str, key: &str) -> bool {
    if !crate::documented::on() || !needs_read(checks, key) {
        return false;
    }
    // Only recorded turns. The reduced history has no reset byte offset,
    // and a queue listing cannot establish ownership for withdrawal.
    if !matches!(
        (capability, key),
        (
            "recovery_turn_tracking",
            "history_schema" | "queue_schema" | "projection_table"
        ) | (
            "outcome_observation" | "transient_classification",
            "history_schema"
        ) | ("projection_freshness", "projection_table")
    ) {
        return false;
    }
    // Documented history uses the measured lag for freshness. An isolated
    // projection failure on readable history still blocks the capability.
    let db = if key == "projection_table" {
        "history_schema"
    } else {
        key
    };
    READ_CHECKS.iter().any(|&(schema, read)| {
        db == schema && needs_read(checks, schema) && checks.is(read, Verdict::Pass)
    })
}

/// Whether `checks` accept the engine by A2's second way: `queue_flags` FAIL and `protocol_queue_add_method` PASS.
/// `exact_thread_recovery` is then proven by official_location + version_runs + the schema, and capped at COMPATIBLE:
/// the registry's VERIFIED and CHECKED were made on `codex queue`, never on this route; its INCOMPATIBLE still wins.
pub fn second_way(checks: &Checks) -> bool {
    checks.is("queue_flags", Verdict::Fail) && checks.is(QUEUE_ADD_CHECK, Verdict::Pass)
}

/// Worst first: `_ORDER`.
pub fn order(state: &str) -> Option<u8> {
    Some(match state {
        INCOMPATIBLE => 0,
        FAILED_HERE => 1,
        UNKNOWN => 2,
        COMPATIBLE => 3,
        CHECKED => 4,
        VERIFIED => 5,
        _ => return None,
    })
}

/// `COARSE`: the heartbeat's word for a state.
pub fn coarse(state: &str) -> &'static str {
    match state {
        VERIFIED => "verified",
        CHECKED => "checked",
        COMPATIBLE => "structurally_compatible",
        FAILED_HERE => "failed_here",
        INCOMPATIBLE => "incompatible",
        _ => "unknown",
    }
}

/// `_OWN_REASON.get(state)`.
pub fn own_reason(state: &str) -> Option<&'static str> {
    match state {
        VERIFIED => Some("registry_verified"),
        CHECKED => Some("registry_checked"),
        FAILED_HERE => Some("local_check_failed_here"),
        _ => None,
    }
}

/// One of the documents in force, as `compat.evidence_for` weighs them: its name, the document (or none), and
/// whether it may verify.
pub type Source<'a> = (&'a str, Option<&'a Document>, bool);

/// `document_standing(document, product=, bundled=, now=, role=)`: whether a validated document may be used.
pub fn document_standing(
    document: &Document,
    product: &str,
    bundled: Option<&Document>,
    now: f64,
    role_bundled: bool,
) -> &'static str {
    if let Some(ours) = product_key(&Value::from(product))
        && document.min_product > ours
    {
        return "from_newer_product";
    }
    if role_bundled {
        return "ok";
    }
    if let Some(bundled) = bundled {
        if document.sequence < bundled.sequence {
            return "superseded";
        }
        if document.sequence > bundled.sequence + MAX_SEQUENCE_LEAD {
            return "rejected";
        }
        // `requires_signature`: a document that sets it is rejected whole, so neither side carries it.
    }
    if document.published_at > now + FUTURE_SKEW_SECONDS as f64 {
        return "from_the_future";
    }
    match document.expires_at {
        Some(expires) if expires > now => "ok",
        _ => "expired",
    }
}

/// `combine(results)`: several check results to one.
pub fn combine(results: &[&Value]) -> &'static str {
    combined(results.iter().map(|each| Verdict::of(each)))
}

fn combined(results: impl Iterator<Item = Verdict>) -> &'static str {
    let results: Vec<Verdict> = results
        .map(|each| {
            if each.is_result() {
                each
            } else {
                Verdict::Unavailable
            }
        })
        .collect();
    if results.is_empty() {
        return NOT_APPLICABLE;
    }
    [Verdict::Fail, Verdict::Unavailable, Verdict::NotApplicable]
        .into_iter()
        .find(|each| results.contains(each))
        .unwrap_or(Verdict::Pass)
        .word()
}

/// `resolve(local, evidence)`: (state, reason) for one capability.
pub fn resolve(local: &str, evidence: Option<&str>) -> (&'static str, &'static str) {
    let local = RESULTS
        .iter()
        .copied()
        .find(|word| *word == local)
        .unwrap_or(UNAVAILABLE);
    let evidence = evidence.filter(|word| [VERIFIED, CHECKED, INCOMPATIBLE].contains(word));
    if local == FAIL {
        return if matches!(evidence, Some(VERIFIED | CHECKED)) {
            (FAILED_HERE, "local_check_failed_here")
        } else {
            (INCOMPATIBLE, "local_check_failed")
        };
    }
    if evidence == Some(INCOMPATIBLE) {
        return (INCOMPATIBLE, "registry_incompatible");
    }
    if local == UNAVAILABLE || local == NOT_APPLICABLE {
        return (UNKNOWN, "local_check_unavailable");
    }
    match evidence {
        Some(VERIFIED) => (VERIFIED, "registry_verified"),
        Some(CHECKED) => (CHECKED, "registry_checked"),
        _ => (COMPATIBLE, "local_checks_passed"),
    }
}

/// `_in_range(key, advisory)`.
pub fn in_range(key: Option<[i64; 6]>, advisory: &Advisory) -> bool {
    let Some(key) = key else {
        return false;
    };
    if advisory.low.is_some_and(|low| key < low) {
        return false;
    }
    if advisory.high.is_some_and(|high| key >= high) {
        return false;
    }
    true
}

fn claim<'a>(
    document: &'a Document,
    version: &str,
    capability: &str,
) -> Option<&'a car_machine::compat::model::Claim> {
    document
        .engines
        .iter()
        .find(|(each, _)| each == version)
        .and_then(|(_, claims)| claims.iter().find(|(name, _)| name == capability))
        .map(|(_, claim)| claim)
}

/// `evidence_for(capability, version, sources)`: (state, source, registry_reason) from the documents in force.
pub fn evidence_for<'a>(
    capability: &str,
    version: &Value,
    sources: &[Source<'a>],
) -> (Option<&'static str>, Option<&'a str>, Option<String>) {
    let key = parse_version(version);
    let version_text = match version {
        Value::Str(text) => text.as_str(),
        _ => None,
    };
    for (name, document, _) in sources {
        let Some(document) = document else { continue };
        if let Some(found) = version_text.and_then(|version| claim(document, version, capability))
            && found.state == INCOMPATIBLE
        {
            return (Some(INCOMPATIBLE), Some(name), Some(found.reason.clone()));
        }
        for advisory in &document.advisories {
            if advisory.capabilities.iter().any(|each| each == capability)
                && in_range(key, advisory)
            {
                return (
                    Some(INCOMPATIBLE),
                    Some(name),
                    Some(advisory.reason.clone()),
                );
            }
        }
    }
    if key.is_none() {
        return (None, None, None);
    }
    let mut best: (Option<&'static str>, Option<&'a str>, Option<String>) = (None, None, None);
    for (name, document, verified_allowed) in sources {
        let found = match (document, verified_allowed) {
            (Some(document), true) => version_text.and_then(|v| claim(document, v, capability)),
            _ => None,
        };
        if let Some(found) = found {
            if found.state == VERIFIED {
                return (Some(VERIFIED), Some(name), None);
            }
            if found.state == CHECKED && best.0.is_none() {
                best = (Some(CHECKED), Some(name), None);
            }
        }
    }
    best
}

/// `evaluate(checks, version=, sources=)`: every capability's state.
pub fn evaluate(checks: &Map, version: &Value, sources: &[Source<'_>]) -> Map {
    evaluate_typed(&Checks::of_map(checks), version, sources).to_map()
}

pub fn evaluate_typed(checks: &Checks, version: &Value, sources: &[Source<'_>]) -> Capabilities {
    let second = second_way(checks);
    let standing = |(name, needed, tier): (&'static str, &[&str], &'static str)| {
        let routed = second && name == "exact_thread_recovery";
        let local = combined(needed.iter().map(|check| {
            if (routed && *check == "queue_flags") || read_instead(checks, name, check) {
                Verdict::Pass
            } else {
                checks.get(check).unwrap_or(Verdict::Unavailable)
            }
        }));
        let (mut evidence, mut origin, why) = evidence_for(name, version, sources);
        if routed && matches!(evidence, Some(VERIFIED | CHECKED)) {
            (evidence, origin) = (None, None);
        }
        let (state, mut reason) = resolve(local, evidence);
        if needed.is_empty() && reason == "local_check_unavailable" {
            reason = "not_implemented";
        }
        Standing {
            name,
            state,
            reason,
            source: if reason.starts_with("registry_") {
                origin.map(str::to_owned)
            } else {
                Some("local".to_owned())
            },
            tier,
            registry_reason: why.filter(|_| reason == "registry_incompatible"),
        }
    };
    Capabilities(CAPABILITIES.into_iter().map(standing).collect())
}

/// `aggregate(capabilities, names=SEND_GATE)`: the worst state over `names`, as the heartbeat stores it.
pub fn aggregate(capabilities: &Value, names: &[&str]) -> Py<&'static str> {
    let mut states = Vec::new();
    for name in names {
        let entry = match capabilities {
            Value::Object(map) => map.get(*name),
            _ => None,
        };
        let state = match entry {
            Some(Value::Object(entry)) => entry.get("state").unwrap_or(&car_machine::json::NULL),
            _ => &car_machine::json::NULL,
        };
        pyval::hashable(state)?;
        states
            .push(word_of(state, car_machine::vocab_gen::compat_model::STATES).unwrap_or(UNKNOWN));
    }
    Ok(worst(states.into_iter()))
}

/// The heartbeat's word for the worst of `states`.
pub(super) fn worst(states: impl Iterator<Item = &'static str>) -> &'static str {
    coarse(
        states
            .chain([VERIFIED])
            .min_by_key(|state| order(state))
            .unwrap_or(UNKNOWN),
    )
}

/// The send gate's capabilities.
pub const SEND_GATE: [&str; 2] = ["engine_present", "exact_thread_recovery"];

/// `accepted_word(version, sources)`: the gate's word for an engine that passed its local checks.
pub fn accepted_word(version: &Value, sources: &[Source<'_>]) -> &'static str {
    accepted_word_on(version, sources, false)
}

/// [`accepted_word`] for an engine accepted by the route it takes: `second` where it was accepted by A2's second way
/// (NU11: `queue_flags` FAIL, `protocol_queue_add_method` PASS - at most COMPATIBLE).
pub fn accepted_word_on(version: &Value, sources: &[Source<'_>], second: bool) -> &'static str {
    let mut checks = Checks::default();
    for (name, result) in ACCEPTED_CHECKS {
        checks.put(name, Verdict::of_word(result));
    }
    if second {
        checks.put("queue_flags", Verdict::Fail);
        checks.put(QUEUE_ADD_CHECK, Verdict::Pass);
    }
    let version = match version {
        Value::Str(_) => version.clone(),
        _ => Value::Null,
    };
    evaluate_typed(&checks, &version, sources).overall()
}

/// `verified_versions(document)`: exact versions a document marks VERIFIED for sending, sorted.
pub fn verified_versions(document: Option<&Document>) -> Vec<String> {
    let Some(document) = document else {
        return Vec::new();
    };
    let mut found: Vec<String> = document
        .engines
        .iter()
        .filter(|(_, claims)| {
            claims
                .iter()
                .any(|(name, claim)| name == "exact_thread_recovery" && claim.state == VERIFIED)
        })
        .map(|(version, _)| version.clone())
        .collect();
    found.sort();
    found
}
