//! The four admission capabilities (seat S7.2e1b; `engine/admitted.py`): failures the standard edition never recovers
//! alone, taken up at P17 and answered again at P3 known_failure.
//!
//! * `structured_rules`: a failure nothing classified whose code a person's rule names is paced as the temporary kind
//!   the rule says (an AS_ word); `rule_for` and the hit (`taken`).
//! * `unknown_failure_budget`: a failure nothing classified, ADMIT while its task has tries left (the Attempts option);
//!   `taken` keeps a sample of shapes and counts, never a word.
//! * `codex_gave_up`: Codex giving up after its own retries, ADMIT twice a task at most.
//! * `sign_in_retry`: a sign-in failure, ADMIT once a task. Core hands a chain's `categories` as a tuple; car-engine
//!   hands it as an array, which is that tuple here (AUDIT-v0628.md).
//!
//! The one seam: [`Items`], `LocalSource(told home).turn_item_counts(thread, turn)` of the Codex home the watcher told
//! of (`inuse.told(paths)`); a code made from `paths` alone knows none (None, as where nothing was told).

use std::sync::Arc;

use car_config::Paths;
use car_machine::json::{Int, Map, Value};
use car_policy::classify::vocab_gen::failures;
use car_policy::plug::{
    AdmissionDecision, Alternative, Answer, FailureFacts, GateDecision, GateQuestion, paced_as,
};

use super::supervise::field;
use crate::capabilities::{Binding, Code, Raised, Reply, Taken};
use crate::state::scoped::Scoped;
use crate::state::sql::{self, Row};
use crate::vocabulary::OptionKey;

pub const KNOWN_FAILURE: &str = "known_failure";
pub const ATTEMPTS: [i64; 5] = [1, 2, 3, 4, 5];
pub const DEFAULT_ATTEMPTS: i64 = 1;
pub const GAVE_UP: &str = "terminal_failure";
/// How many continuations a task of Codex giving up gets at most.
pub const GAVE_UP_TRIES: i64 = 2;
pub const SIGN_IN: &str = "terminal_auth";

/// `turn_item_counts(thread, turn)` of the told Codex home: counts by kind, or None.
pub type Items = Arc<dyn Fn(&Value, &Value) -> Value + Send + Sync>;

fn is(value: &Value, text: &str) -> bool {
    matches!(value, Value::Str(held) if held.as_str() == Some(text))
}

/// `AS_FOR[kind]`: the word that paces a failure as each temporary kind.
pub fn as_for(kind: &Value) -> Option<Alternative> {
    Alternative::ALL
        .iter()
        .copied()
        .find(|answer| paced_as(*answer).is_some_and(|paced| is(kind, paced)))
}

/// Whether `code` is one the product classifies (`failures.CODES`).
fn classified(code: &str) -> bool {
    match &failures::CODES {
        car_machine::vocab::Node::Map(pairs) => pairs.iter().any(|(name, _)| *name == code),
        _ => false,
    }
}

/// `matching(rules, code, status)`: the lowest-numbered rule that names `code` exactly and, where it has a range, holds
/// `status` - never one whose code the product has come to classify since. Err where a rule cannot be compared.
pub fn matching(rules: &[Row], code: &Value, status: &Value) -> Result<Option<Row>, Raised> {
    let Value::Str(code) = code else {
        return Ok(None);
    };
    if code.as_str().is_some_and(classified) {
        return Ok(None);
    }
    let mut sorted: Vec<&Row> = rules.iter().collect();
    let mut failed = None;
    sorted.sort_by(|a, b| {
        match car_machine::pyval::order(sql::get(a, "rule_id"), sql::get(b, "rule_id")) {
            Ok(Some(order)) => order,
            _ => {
                failed = Some(Raised::new("TypeError"));
                std::cmp::Ordering::Equal
            }
        }
    });
    if let Some(raised) = failed {
        return Err(raised);
    }
    let code = Value::Str(code.clone());
    for rule in sorted {
        if !sql::py_eq(sql::get(rule, "tag"), &code)
            || car_machine::pyval::truthy(sql::get(rule, "known"))
        {
            continue;
        }
        let (low, high) = (sql::get(rule, "status_from"), sql::get(rule, "status_to"));
        if matches!(low, Value::Null) {
            return Ok(Some(rule.clone()));
        }
        if let Value::Int(_) = status {
            let at_least = car_machine::pyval::order(low, status).map_err(Raised::new)?;
            let at_most = car_machine::pyval::order(status, high).map_err(Raised::new)?;
            if matches!(
                at_least,
                Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
            ) && matches!(
                at_most,
                Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
            ) {
                return Ok(Some(rule.clone()));
            }
        }
    }
    Ok(None)
}

/// What the four share: their view of the state, given by `bind`.
struct Taking {
    binding: Option<Binding>,
}

impl Taking {
    fn with<R>(&self, f: impl FnOnce(&Scoped<'_>) -> R) -> Option<R> {
        self.binding.as_ref().and_then(|binding| binding.with(f))
    }
}

// ------------------------------------------------------------------ structured_rules

/// `StructuredRules(paths)`.
pub struct StructuredRules {
    pub paths: Paths,
    taking: Taking,
}

impl StructuredRules {
    /// `_rules()`: the rules as they stand; none where the state cannot be read.
    fn rules(&self) -> Vec<Row> {
        self.taking
            .with(|scoped| scoped.rules().unwrap_or_default())
            .unwrap_or_default()
    }
}

impl Code for StructuredRules {
    fn bind(&mut self, binding: Binding) -> Option<Result<(), Raised>> {
        self.taking.binding = Some(binding);
        Some(Ok(()))
    }

    /// P17: the word of the rule this failure matches - only for one nothing classified - or DEFER.
    fn admission(&mut self, q: FailureFacts<'_>) -> Reply<AdmissionDecision> {
        let failure = q.record.as_value();
        if !is(field(failure, "category"), failures::UNKNOWN) {
            return Ok(Answer::Defer);
        }
        let rule = matching(
            &self.rules(),
            field(failure, "code"),
            field(failure, "status"),
        )?;
        Ok(rule
            .and_then(|rule| as_for(sql::get(&rule, "category")))
            .map_or(Answer::Defer, Answer::Is)
            .decision())
    }

    fn rule_for(
        &mut self,
        q: FailureFacts<'_>,
        said: AdmissionDecision,
    ) -> Option<Result<Option<Int>, Raised>> {
        let facts = q.record.as_value();
        let rule = match matching(&self.rules(), field(facts, "code"), field(facts, "status")) {
            Ok(Some(rule)) => rule,
            Ok(None) => return Some(Ok(None)),
            Err(raised) => return Some(Err(raised)),
        };
        let id = match sql::get(&rule, "rule_id") {
            Value::Int(id) if as_for(sql::get(&rule, "category")) == Some(said.into()) => {
                Some(id.clone())
            }
            _ => None,
        };
        Some(Ok(id))
    }

    /// P3 known_failure: the word of the rule that took the record up, while it is there and still applies; HOLD
    /// where the state cannot be read.
    fn gate(&mut self, q: GateQuestion<'_>) -> Reply<GateDecision> {
        let record = q.record.as_value();
        if q.name != KNOWN_FAILURE || !is(field(record, "category"), failures::UNKNOWN) {
            return Ok(Answer::Defer);
        }
        let key = field(record, "interruption_id").clone();
        let Some(found) = self
            .taking
            .with(|scoped| -> Result<Answer<GateDecision>, ()> {
                let row = scoped.admission(&key).map_err(|_| ())?;
                let rules = scoped.rules().map_err(|_| ())?;
                let Some(row) = row else {
                    return Ok(Answer::Defer);
                };
                let rule = rules.into_iter().find(|found| {
                    sql::py_eq(sql::get(found, "rule_id"), sql::get(&row, "rule_id"))
                });
                Ok(match rule {
                    Some(rule) if !car_machine::pyval::truthy(sql::get(&rule, "known")) => {
                        as_for(sql::get(&rule, "category"))
                            .map_or(Answer::Defer, Answer::Is)
                            .decision()
                    }
                    _ => Answer::Defer,
                })
            })
        else {
            return Ok(Answer::Defer);
        };
        Ok(found.unwrap_or(Answer::Is(GateDecision::Hold)))
    }

    fn taken(
        &mut self,
        _q: GateQuestion<'_>,
        _said: GateDecision,
    ) -> Option<Result<Taken, Raised>> {
        Some(Ok(Taken {
            code: Some("matched".into()),
            sample: None,
        }))
    }
}

/// `make_structured_rules(paths)`.
pub fn make_structured_rules(paths: &Paths) -> Option<Box<dyn Code>> {
    Some(Box::new(StructuredRules {
        paths: paths.clone(),
        taking: Taking { binding: None },
    }))
}

// ------------------------------------------------------------------ unknown_failure_budget

/// `chain.get("recovery_attempts")` held to `limit`: Ok(true) where the task has tries left (or there is no chain).
fn tries_left(failure: &Value, limit: &Value) -> Result<bool, Raised> {
    let chain = field(failure, "chain");
    if matches!(chain, Value::Null) {
        return Ok(true);
    }
    let attempts = match chain {
        Value::Object(map) => map.get("recovery_attempts").cloned().unwrap_or(Value::Null),
        _ => Value::Null,
    };
    if !matches!(attempts, Value::Int(_)) {
        return Ok(false);
    }
    Ok(matches!(
        car_machine::pyval::order(&attempts, limit).map_err(Raised::new)?,
        Some(std::cmp::Ordering::Less)
    ))
}

fn number(value: &Value) -> bool {
    matches!(value, Value::Int(_) | Value::Float(_))
}

/// `completed - started` of two numbers, as Python subtracts them.
fn minus(completed: &Value, started: &Value) -> Value {
    match (completed, started) {
        (Value::Int(a), Value::Int(b)) => match (a.as_i64(), b.as_i64()) {
            (Some(a), Some(b)) => Value::from(a - b),
            _ => Value::Float(car_machine::pyval::minus(completed, started).unwrap_or(0.0)),
        },
        _ => Value::Float(car_machine::pyval::minus(completed, started).unwrap_or(0.0)),
    }
}

/// `UnknownFailureBudget(paths)`.
pub struct UnknownFailureBudget {
    pub paths: Paths,
    taking: Taking,
    items: Items,
}

impl UnknownFailureBudget {
    /// `_attempts()`: the person's choice, one by default.
    fn attempts(&self) -> Value {
        self.taking
            .with(|scoped| {
                scoped
                    .options()
                    .ok()
                    .map(|options| options.get(OptionKey::Attempts.as_str()).cloned())
            })
            .flatten()
            .flatten()
            .unwrap_or(Value::from(DEFAULT_ATTEMPTS))
    }
}

impl Code for UnknownFailureBudget {
    fn bind(&mut self, binding: Binding) -> Option<Result<(), Raised>> {
        self.taking.binding = Some(binding);
        Some(Ok(()))
    }

    /// P17: ADMIT for a failure nothing classified while its task has tries left.
    fn admission(&mut self, q: FailureFacts<'_>) -> Reply<AdmissionDecision> {
        let failure = q.record.as_value();
        if !is(field(failure, "category"), failures::UNKNOWN) {
            return Ok(Answer::Defer);
        }
        if matches!(field(failure, "chain"), Value::Null) {
            return Ok(Answer::Is(AdmissionDecision::Admit));
        }
        let limit = self.attempts();
        Ok(if tries_left(failure, &limit)? {
            Answer::Is(AdmissionDecision::Admit)
        } else {
            Answer::Defer
        })
    }

    /// P3 known_failure: ADMIT again for what it took up.
    fn gate(&mut self, q: GateQuestion<'_>) -> Reply<GateDecision> {
        let record = q.record.as_value();
        if q.name != KNOWN_FAILURE || !is(field(record, "category"), failures::UNKNOWN) {
            return Ok(Answer::Defer);
        }
        Ok(Answer::Is(GateDecision::Admit(AdmissionDecision::Admit)))
    }

    /// The sample, the first time core goes on: the shape its admission kept, the items the failed turn left, and how
    /// long the turn ran.
    fn taken(&mut self, q: GateQuestion<'_>, _said: GateDecision) -> Option<Result<Taken, Raised>> {
        let record = q.record.to_row();
        let field = |name: &str| record.get(name).cloned().unwrap_or(Value::Null);
        let row = match self
            .taking
            .with(|scoped| scoped.admission(&field("interruption_id")))
        {
            None => None,
            Some(Ok(row)) => row,
            Some(Err(error)) => return Some(Err(Raised::new(error.class()))),
        };
        let code = Some("sampled".into());
        let Some(row) = row else {
            return Some(Ok(Taken { code, sample: None }));
        };
        let (started, completed) = (field("started_at"), field("completed_at"));
        let duration = if number(&started)
            && number(&completed)
            && matches!(
                car_machine::pyval::order(&completed, &started),
                Ok(Some(
                    std::cmp::Ordering::Greater | std::cmp::Ordering::Equal
                ))
            ) {
            minus(&completed, &started)
        } else {
            Value::Null
        };
        let mut sample = Map::new();
        sample.insert("code".into(), sql::get(&row, "tag").clone());
        sample.insert("status".into(), sql::get(&row, "status").clone());
        sample.insert("form".into(), sql::get(&row, "form").clone());
        sample.insert(
            "has_message".into(),
            Value::Bool(car_machine::pyval::eq(
                sql::get(&row, "has_words"),
                &Value::from(1),
            )),
        );
        sample.insert(
            "items".into(),
            (self.items)(&field("thread_id"), &field("turn_id")),
        );
        sample.insert("duration".into(), duration);
        Some(Ok(Taken {
            code,
            sample: Some(sample),
        }))
    }
}

/// `make_unknown_failure_budget(paths)`: no Codex home told here, so no items.
pub fn make_unknown_failure_budget(paths: &Paths) -> Option<Box<dyn Code>> {
    make_unknown_failure_budget_with(paths, Arc::new(|_, _| Value::Null))
}

/// `UnknownFailureBudget(paths)` with an entry point's own reader of the told home's items.
pub fn make_unknown_failure_budget_with(paths: &Paths, items: Items) -> Option<Box<dyn Code>> {
    Some(Box::new(UnknownFailureBudget {
        paths: paths.clone(),
        taking: Taking { binding: None },
        items,
    }))
}

// ------------------------------------------------------------------ codex_gave_up

/// `CodexGaveUp(paths)`.
pub struct CodexGaveUp {
    pub paths: Paths,
    taking: Taking,
}

impl Code for CodexGaveUp {
    fn bind(&mut self, binding: Binding) -> Option<Result<(), Raised>> {
        self.taking.binding = Some(binding);
        Some(Ok(()))
    }

    /// P17: ADMIT while the task it continues has had fewer than two continuations.
    fn admission(&mut self, q: FailureFacts<'_>) -> Reply<AdmissionDecision> {
        let failure = q.record.as_value();
        if !is(field(failure, "category"), GAVE_UP) {
            return Ok(Answer::Defer);
        }
        Ok(if tries_left(failure, &Value::from(GAVE_UP_TRIES))? {
            Answer::Is(AdmissionDecision::Admit)
        } else {
            Answer::Defer
        })
    }

    /// P3 known_failure: ADMIT again for what it took up.
    fn gate(&mut self, q: GateQuestion<'_>) -> Reply<GateDecision> {
        let record = q.record.as_value();
        if q.name != KNOWN_FAILURE || !is(field(record, "category"), GAVE_UP) {
            return Ok(Answer::Defer);
        }
        Ok(Answer::Is(GateDecision::Admit(AdmissionDecision::Admit)))
    }
}

/// `make_codex_gave_up(paths)`.
pub fn make_codex_gave_up(paths: &Paths) -> Option<Box<dyn Code>> {
    Some(Box::new(CodexGaveUp {
        paths: paths.clone(),
        taking: Taking { binding: None },
    }))
}

// ------------------------------------------------------------------ sign_in_retry

/// `SignInRetry(paths)`.
pub struct SignInRetry {
    pub paths: Paths,
    taking: Taking,
}

impl Code for SignInRetry {
    fn bind(&mut self, binding: Binding) -> Option<Result<(), Raised>> {
        self.taking.binding = Some(binding);
        Some(Ok(()))
    }

    /// P17: ADMIT once a task - never for a task that had a sign-in failure already, nor where that cannot be read.
    fn admission(&mut self, q: FailureFacts<'_>) -> Reply<AdmissionDecision> {
        let failure = q.record.as_value();
        if !is(field(failure, "category"), SIGN_IN) {
            return Ok(Answer::Defer);
        }
        let chain = field(failure, "chain");
        if matches!(chain, Value::Null) {
            return Ok(Answer::Is(AdmissionDecision::Admit));
        }
        let Value::Object(map) = chain else {
            return Ok(Answer::Defer);
        };
        if map
            .get("category")
            .is_some_and(|category| is(category, SIGN_IN))
        {
            return Ok(Answer::Defer);
        }
        Ok(match map.get("categories") {
            Some(Value::Array(kinds)) if !kinds.iter().any(|kind| is(kind, SIGN_IN)) => {
                Answer::Is(AdmissionDecision::Admit)
            }
            _ => Answer::Defer,
        })
    }

    /// P3 known_failure: ADMIT again for what it took up.
    fn gate(&mut self, q: GateQuestion<'_>) -> Reply<GateDecision> {
        let record = q.record.as_value();
        if q.name != KNOWN_FAILURE || !is(field(record, "category"), SIGN_IN) {
            return Ok(Answer::Defer);
        }
        Ok(Answer::Is(GateDecision::Admit(AdmissionDecision::Admit)))
    }
}

/// `make_sign_in_retry(paths)`.
pub fn make_sign_in_retry(paths: &Paths) -> Option<Box<dyn Code>> {
    Some(Box::new(SignInRetry {
        paths: paths.clone(),
        taking: Taking { binding: None },
    }))
}
