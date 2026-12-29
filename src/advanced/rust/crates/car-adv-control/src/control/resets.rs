//! `control/resets.py` (seat S7.3a): the Dashboard's reset actions (v0.6.14) - their rules read, one added, one
//! cancelled, one held over a gap let go on, and a reset credit used now - and the helpers every card of `control/`
//! shares with it at the tag (`_refused`, `_stale`, `_on`, `_standing`, `switched_off`).
//!
//! Each is the long-lived bridge's, the Dashboard's alone (`surfaces.rs`), against the generation the page read. A
//! state method a test made raise (`runtime.faults`, the advanced proxy's `patch.object`) raises here too ([`call`]).

use std::cmp::Ordering;
use std::sync::Arc;

use car_machine::json::{Map, NULL, Str, Value};
use car_machine::pyval;

use super::context::Context;
use super::kit::{
    among, get, int, is, is_bool, is_int, length, minus, object, or_zero, shown, small, text,
};
use crate::state::calls::{self, Call};
use crate::state::resets::{CREDIT_RULES_LIMIT, MESSAGES_LIMIT};
use crate::state::schema::BUCKETS;
use crate::state::sql::{Row, get as cell};
use crate::state::{AdvancedState, Error};
use crate::vocabulary::{ArmingState, Measurement, Refusal, RuleState};

/// The capabilities behind the page's rules: a reset credit spent, a message sent, and its longer words.
pub const CREDIT: &str = "reset_credit";
pub const MESSAGE: &str = "reset_message";
pub const LONG: &str = "long_reset_message";
/// A message's words, at most: A27's 2,000 characters, unless Longer reset messages is on.
pub const SHORT_LIMIT: usize = 2000;
/// How long a person's Use now stands.
pub const USE_NOW: f64 = 900.0;
/// A week, in minutes.
pub const WEEK: i64 = 10080;
/// The families offered where nothing has been counted yet.
pub const DEFAULT_FAMILIES: [(&str, i64); 2] = [("codex", 300), ("codex", WEEK)];
/// What the Dashboard is shown of a rule.
pub const SHOWN: &[&str] = &[
    "rule_id",
    "capability",
    "bucket",
    "minutes",
    "ordinal",
    "repeat",
    "ask_first",
    "state",
    "reason",
    "gate",
    "gate_reason",
    "created_at",
    "adopted_at",
    "due_at",
    "sent_at",
    "finished_at",
    "thread_id",
];

pub type Result<T> = std::result::Result<T, Error>;

// ------------------------------------------------------------------ what every card shares

/// `runtime.state.<method>(*args, **kwargs)`, as the reference binds them (car-adv `state::calls`), raising where a
/// test made the method raise.
pub fn call(
    runtime: &dyn Context,
    method: &str,
    args: &[Value],
    kwargs: &[(&str, Value)],
) -> Result<Value> {
    runtime.faulted(method)?;
    let mut map = Map::new();
    for (name, value) in kwargs {
        map.insert(Str::new(name), value.clone());
    }
    calls::call(runtime.state(), method, Call { args, kwargs: &map })
}

/// The state, for a typed read, raising where a test made `method` raise.
pub fn state<'a>(runtime: &'a dyn Context, method: &str) -> Result<&'a AdvancedState> {
    runtime.faulted(method)?;
    Ok(runtime.state())
}

/// `_refused(refusal, runtime=None)`: the refusal, and the generation where the runtime can read it.
pub fn refused(refusal: &str, runtime: Option<&dyn Context>) -> Value {
    let mut map = Map::new();
    map.insert(Str::new("done"), Value::Bool(false));
    map.insert(Str::new("refusal"), text(refusal));
    if let Some(runtime) = runtime
        && let Ok(generation) = generation(runtime)
    {
        map.insert(Str::new("generation"), generation);
    }
    Value::Object(map)
}

/// `{"done": False, "refusal": refusal}`.
pub fn refusal(refusal: Refusal) -> Value {
    refused(refusal.as_str(), None)
}

/// `_refused(refusal, runtime)`.
pub fn refused_here(refusal: Refusal, runtime: &dyn Context) -> Value {
    refused(refusal.as_str(), Some(runtime))
}

/// `runtime.state.meta()["generation"]`.
pub fn generation(runtime: &dyn Context) -> Result<Value> {
    let meta = state(runtime, "meta")?.meta()?;
    Ok(get(&meta, "generation"))
}

/// `_stale(runtime, generation)`.
pub fn stale(runtime: &dyn Context, asked: &Value) -> bool {
    if !is_int(asked) {
        return true;
    }
    match generation(runtime) {
        Ok(held) => !pyval::eq(&held, asked),
        Err(_) => true,
    }
}

/// `_on(runtime, capability)`.
pub fn on(runtime: &dyn Context, capability: &str) -> bool {
    runtime.states(true, &[]).state_of(capability) == ArmingState::Armed
}

/// `_standing(runtime, capability)`: on or watched.
pub fn standing(runtime: &dyn Context, capability: &str) -> bool {
    matches!(
        runtime.states(true, &[]).state_of(capability),
        ArmingState::Armed | ArmingState::Shadow
    )
}

/// Core's state, opened for one read (`Store(runtime.paths.state_dir)`).
pub fn core(runtime: &dyn Context) -> Result<car_store::Store> {
    car_store::Store::open(
        std::path::Path::new(&runtime.paths().state_dir),
        Arc::new(car_control::host::Probe),
    )
    .map_err(|_| Error::python("StoreError", "cannot open core's state"))
}

/// `switched_off(runtime, thread)`: whether core holds conversation `thread` switched off now; unreadable is not.
pub fn switched_off(runtime: &dyn Context, thread: &Value) -> bool {
    let Some(thread) = (match thread {
        Value::Str(text) => text.as_str(),
        _ => None,
    }) else {
        return false;
    };
    match core(runtime) {
        Ok(store) => matches!(store.thread_enabled(thread), Ok(false)),
        Err(_) => false,
    }
}

/// `try: sendnow.wake(paths) except Exception: pass` - whether a watcher holds the event.
pub fn wake(runtime: &dyn Context) -> bool {
    super::sendnow::wake(runtime.paths()).unwrap_or(false)
}

/// `arming.verdict(measurement)`, None where it cannot be read.
pub fn verdict(runtime: &dyn Context, measurement: Measurement) -> Option<&'static str> {
    runtime
        .arming()
        .verdict(measurement.as_str())
        .ok()
        .flatten()
}

/// `_failed(runtime, measurement)`: the verdict is a fail; False where it cannot be read.
pub fn failed(runtime: &dyn Context, measurement: Measurement) -> bool {
    verdict(runtime, measurement) == Some("fail")
}

/// What a state error refuses as: a `Refused` its own word, a `StateError` STATE_UNAVAILABLE; anything else escapes
/// (the reference's `except Refused` and `except StateError`).
pub fn state_refusal(runtime: &dyn Context, error: Error) -> Result<Value> {
    if error.class() == "Refused" {
        return Ok(refused(error.word().unwrap_or_default(), Some(runtime)));
    }
    if error.is_state() {
        return Ok(refused_here(Refusal::StateUnavailable, runtime));
    }
    Err(error)
}

/// `argument.get(name)`.
pub fn arg(argument: &Map, name: &str) -> Value {
    argument.get(name).cloned().unwrap_or(Value::Null)
}

// ------------------------------------------------------------------ the reset actions

/// `KINDS.get(kind)`.
fn kind(word: &Value) -> Option<&'static str> {
    if is(word, "credit") {
        Some(CREDIT)
    } else if is(word, "message") {
        Some(MESSAGE)
    } else {
        None
    }
}

/// `words_limit(runtime)`: A27's 2,000, or what one continuation carries while Longer reset messages stands on.
pub fn words_limit(runtime: &dyn Context) -> usize {
    if on(runtime, LONG) {
        car_policy::classify::continuation::prompt_limit()
    } else {
        SHORT_LIMIT
    }
}

/// `occasion_problem(bucket, minutes, ordinal)`.
pub fn occasion_problem(bucket: &Value, minutes: &Value, ordinal: &Value) -> bool {
    if !among(bucket, BUCKETS) {
        return true;
    }
    let Some(minutes) = small(minutes) else {
        return true;
    };
    if !(0 < minutes && minutes <= 10 * WEEK) {
        return true;
    }
    match small(ordinal) {
        Some(ordinal) if (1..10).contains(&ordinal) => minutes >= WEEK && ordinal != 1,
        _ => true,
    }
}

/// `count_unproven(runtime)`.
pub fn count_unproven(runtime: &dyn Context) -> bool {
    verdict(runtime, Measurement::Mu) != Some("pass")
}

/// `windows.get((bucket, minutes))`.
fn window<'a>(
    windows: &'a [((Value, Value), Row)],
    bucket: &Value,
    minutes: &Value,
) -> Option<&'a Row> {
    windows
        .iter()
        .find(|((b, m), _)| pyval::eq(b, bucket) && pyval::eq(m, minutes))
        .map(|(_, row)| row)
}

/// `view(runtime)`: advanced-resets.
pub fn view(runtime: &dyn Context) -> Value {
    let read = || -> Result<_> {
        let rules = state(runtime, "reset_rules")?.reset_rules(&NULL, &NULL)?;
        let windows = state(runtime, "windows")?.windows()?;
        let reading = state(runtime, "reading")?.reading()?;
        let spends = state(runtime, "credit_spends")?.credit_spends(&NULL)?;
        let generation = generation(runtime)?;
        Ok((rules, windows, reading, spends, generation))
    };
    let Ok((rules, windows, reading, spends, generation)) = read() else {
        return refusal(Refusal::StateUnavailable);
    };
    let now = runtime.now();
    let mut shown_rules = Vec::new();
    for rule in &rules {
        let pending = among(
            &get(rule, "state"),
            &[
                RuleState::Counting.as_str(),
                RuleState::Ready.as_str(),
                RuleState::Held.as_str(),
            ],
        );
        if !pending
            && or_zero(&get(rule, "finished_at")).is_some_and(|at| at < now - 30.0 * 86400.0)
        {
            continue;
        }
        let mut item = shown(rule, SHOWN);
        let row = window(&windows, &get(rule, "bucket"), &get(rule, "minutes"));
        let base = get(rule, "base");
        let counted = match (&base, row) {
            (Value::Null, _) | (_, None) => Value::Null,
            (_, Some(row)) => {
                let held = if is(&get(rule, "capability"), CREDIT) {
                    get(row, "hits")
                } else {
                    get(row, "resets")
                };
                minus(&held, &base).unwrap_or(Value::Null)
            }
        };
        item.insert(Str::new("counted"), counted);
        item.insert(
            Str::new("next_reset"),
            row.map_or(Value::Null, |row| get(row, "open_reset_at")),
        );
        item.insert(Str::new("words"), get(rule, "words"));
        item.insert(
            Str::new("being_sent"),
            Value::Bool(
                !matches!(get(rule, "launching_at"), Value::Null)
                    || is(&get(rule, "record_state"), "in_flight"),
            ),
        );
        shown_rules.push(Value::Object(item));
    }
    let mut families: Vec<(Value, Value)> = DEFAULT_FAMILIES
        .iter()
        .map(|(bucket, minutes)| (text(bucket), int(*minutes)))
        .collect();
    for ((bucket, minutes), _) in &windows {
        if !families
            .iter()
            .any(|(b, m)| pyval::eq(b, bucket) && pyval::eq(m, minutes))
        {
            families.push((bucket.clone(), minutes.clone()));
        }
    }
    families.sort_by(|(b1, m1), (b2, m2)| {
        pyval::order(m1, m2)
            .ok()
            .flatten()
            .unwrap_or(Ordering::Equal)
            .then_with(|| {
                pyval::order(b1, b2)
                    .ok()
                    .flatten()
                    .unwrap_or(Ordering::Equal)
            })
    });
    let families = families
        .iter()
        .map(|(bucket, minutes)| {
            let row = window(&windows, bucket, minutes);
            object(vec![
                ("bucket", bucket.clone()),
                ("minutes", minutes.clone()),
                (
                    "open_reset_at",
                    row.map_or(Value::Null, |row| get(row, "open_reset_at")),
                ),
                (
                    "open_full",
                    Value::Bool(row.is_some_and(|row| pyval::truthy(&get(row, "open_full")))),
                ),
            ])
        })
        .collect();
    let credit_on = on(runtime, CREDIT);
    let last = spends
        .iter()
        .find(|spend| !matches!(get(spend, "outcome"), Value::Null));
    let when_on = |name: &str| {
        if credit_on {
            get(&reading, name)
        } else {
            Value::Null
        }
    };
    object(vec![
        ("done", Value::Bool(true)),
        ("refusal", Value::Null),
        ("generation", generation),
        ("rules", Value::Array(shown_rules)),
        ("families", Value::Array(families)),
        (
            "reading",
            object(vec![
                ("read_at", get(&reading, "read_at")),
                ("credits", when_on("credits")),
                ("nearest_expiry", when_on("nearest_expiry")),
                (
                    "expiry_known",
                    if credit_on {
                        Value::Bool(pyval::truthy(&get(&reading, "expiry_known")))
                    } else {
                        Value::Null
                    },
                ),
            ]),
        ),
        (
            "last_spend",
            last.map_or(Value::Null, |last| {
                object(vec![
                    ("outcome", get(last, "outcome")),
                    ("at", get(last, "finished_at")),
                ])
            }),
        ),
        ("count_unproven", Value::Bool(count_unproven(runtime))),
        (
            "count_failed",
            Value::Bool(failed(runtime, Measurement::Mu)),
        ),
        (
            "credit_failed",
            Value::Bool(failed(runtime, Measurement::Mr)),
        ),
        (
            "limits",
            object(vec![
                ("messages", int(MESSAGES_LIMIT)),
                ("credit_rules", int(CREDIT_RULES_LIMIT)),
                ("words", int(words_limit(runtime) as i64)),
                ("ordinals", int(9)),
                ("use_now_minutes", int(USE_NOW as i64 / 60)),
            ]),
        ),
    ])
}

static OFF: Value = Value::Bool(false);

fn add_credit(
    runtime: &dyn Context,
    bucket: &Value,
    minutes: &Value,
    ordinal: &Value,
    repeat: &Value,
    ask_first: &Value,
) -> Result<i64> {
    state(runtime, "add_reset_rule")?.add_reset_rule(
        &text(CREDIT),
        bucket,
        minutes,
        ordinal,
        repeat,
        ask_first,
        &NULL,
        &NULL,
        &NULL,
        &NULL,
    )
}

/// `add(runtime, argument)`: advanced-reset-add.
pub fn add(runtime: &dyn Context, argument: &Map) -> Result<Value> {
    let Some(capability) = kind(cell(argument, "kind")) else {
        return Ok(refusal(Refusal::InvalidRequest));
    };
    if runtime.registry().get(capability).is_none() {
        return Ok(refusal(Refusal::InvalidRequest));
    }
    if stale(runtime, cell(argument, "generation")) {
        return Ok(refused_here(Refusal::StaleGeneration, runtime));
    }
    if !standing(runtime, capability) {
        return Ok(refused_here(Refusal::NotOn, runtime));
    }
    let (bucket, minutes, ordinal) = (
        cell(argument, "bucket"),
        cell(argument, "minutes"),
        cell(argument, "ordinal"),
    );
    if occasion_problem(bucket, minutes, ordinal) {
        return Ok(refused_here(Refusal::OccasionInvalid, runtime));
    }
    let made = if capability == CREDIT {
        let repeat = argument.get("repeat").unwrap_or(&OFF);
        let ask_first = argument.get("ask_first").unwrap_or(&OFF);
        if !is_bool(repeat)
            || !is_bool(ask_first)
            || argument.contains_key("words")
            || argument.contains_key("thread_id")
        {
            return Ok(refused_here(Refusal::InvalidRequest, runtime));
        }
        add_credit(runtime, bucket, minutes, ordinal, repeat, ask_first)
    } else {
        let (thread, words) = (cell(argument, "thread_id"), cell(argument, "words"));
        if car_machine::domain::ids::uuid_problem(thread, false).is_some()
            || argument.contains_key("repeat")
            || argument.contains_key("ask_first")
        {
            return Ok(refused_here(Refusal::InvalidRequest, runtime));
        }
        if car_policy::classify::continuation::validate_prompt(words).is_err()
            || length(words) > words_limit(runtime)
        {
            return Ok(refused_here(Refusal::MessageRefused, runtime));
        }
        if switched_off(runtime, thread) {
            return Ok(refused_here(Refusal::ConversationOff, runtime));
        }
        let record = text(&runtime.state().tokens.hex(32));
        state(runtime, "add_reset_rule").and_then(|store| {
            store.add_reset_rule(
                &text(MESSAGE),
                bucket,
                minutes,
                ordinal,
                &OFF,
                &OFF,
                thread,
                words,
                &record,
                &NULL,
            )
        })
    };
    let rule = match made {
        Ok(rule) => rule,
        Err(error) => return state_refusal(runtime, error),
    };
    wake(runtime);
    Ok(object(vec![
        ("done", Value::Bool(true)),
        ("refusal", Value::Null),
        ("rule", int(rule)),
        ("generation", generation(runtime)?),
    ]))
}

/// `cancel(runtime, rule, generation)`: advanced-reset-cancel.
pub fn cancel(runtime: &dyn Context, rule: &Value, asked: &Value) -> Result<Value> {
    if !is_int(rule) {
        return Ok(refusal(Refusal::InvalidRequest));
    }
    if stale(runtime, asked) {
        return Ok(refused_here(Refusal::StaleGeneration, runtime));
    }
    let at = Value::Float(runtime.now());
    let done = match state(runtime, "cancel_reset_rule")
        .and_then(|store| store.cancel_reset_rule(rule, &at))
    {
        Ok(done) => done,
        Err(error) => return state_refusal(runtime, error),
    };
    Ok(object(vec![
        ("done", Value::Bool(true)),
        ("refusal", Value::Null),
        ("rule", rule.clone()),
        ("withdrawing", Value::Bool(done == "withdrawing")),
    ]))
}

/// `go_on(runtime, rule, generation)`: advanced-reset-go-on.
pub fn go_on(runtime: &dyn Context, rule: &Value, asked: &Value) -> Result<Value> {
    if !is_int(rule) {
        return Ok(refusal(Refusal::InvalidRequest));
    }
    if stale(runtime, asked) {
        return Ok(refused_here(Refusal::StaleGeneration, runtime));
    }
    // The audit's F20 (seat fixb): a state that cannot be read refuses as every other card does (state_unavailable);
    // the reference read the rule outside any try, so the bridge's hook raised and core counted a plug that failed.
    let found = match state(runtime, "reset_rule").and_then(|store| store.reset_rule(rule)) {
        Ok(Some(row)) if is(cell(&row, "state"), RuleState::Held.as_str()) => row,
        Ok(_) => return Ok(refused_here(Refusal::UnknownRule, runtime)),
        Err(error) if error.is_state() => {
            return Ok(refused_here(Refusal::StateUnavailable, runtime));
        }
        Err(error) => return Err(error),
    };
    let on_now = match cell(&found, "capability") {
        Value::Str(text) => text.as_str().is_some_and(|text| on(runtime, text)),
        _ => false,
    };
    if !on_now {
        return Ok(refused_here(Refusal::NotOn, runtime));
    }
    let moved = state(runtime, "change_rule").and_then(|store| {
        store.change_rule(
            rule,
            &text(RuleState::Held.as_str()),
            &vec![
                ("state".into(), text(RuleState::Counting.as_str())),
                ("reason".into(), Value::Null),
                ("base".into(), Value::Null),
                ("adopted_at".into(), Value::Null),
            ],
        )
    });
    match moved {
        Ok(true) => {}
        Ok(false) => return Ok(refused_here(Refusal::UnknownRule, runtime)),
        Err(error) if error.is_state() => {
            return Ok(refused_here(Refusal::StateUnavailable, runtime));
        }
        Err(error) => return Err(error),
    }
    wake(runtime);
    Ok(object(vec![
        ("done", Value::Bool(true)),
        ("refusal", Value::Null),
        ("rule", rule.clone()),
    ]))
}

/// `credit_now(runtime, argument)`: advanced-credit-now.
pub fn credit_now(runtime: &dyn Context, argument: &Map) -> Result<Value> {
    if stale(runtime, cell(argument, "generation")) {
        return Ok(refused_here(Refusal::StaleGeneration, runtime));
    }
    if !on(runtime, CREDIT) {
        return Ok(refused_here(Refusal::NotOn, runtime));
    }
    let (found, windows);
    let family;
    if argument.contains_key("rule") {
        let rule = cell(argument, "rule");
        if !is_int(rule) {
            return Ok(refused_here(Refusal::UnknownRule, runtime));
        }
        found = state(runtime, "reset_rule")?.reset_rule(rule)?;
        let Some(row) = found.as_ref().filter(|row| {
            is(cell(row, "capability"), CREDIT) && is(cell(row, "state"), RuleState::Ready.as_str())
        }) else {
            return Ok(refused_here(Refusal::UnknownRule, runtime));
        };
        family = (cell(row, "bucket"), cell(row, "minutes"));
    } else if argument.contains_key("bucket") || argument.contains_key("minutes") {
        family = (cell(argument, "bucket"), cell(argument, "minutes"));
        if occasion_problem(family.0, family.1, &int(1)) {
            return Ok(refused_here(Refusal::OccasionInvalid, runtime));
        }
    } else {
        windows = state(runtime, "windows")?.windows()?;
        let mut full = windows
            .iter()
            .filter(|(_, row)| {
                pyval::truthy(cell(row, "open_reset_at")) && pyval::truthy(cell(row, "open_full"))
            })
            .map(|(key, _)| key);
        let (Some(key), None) = (full.next(), full.next()) else {
            return Ok(refused_here(Refusal::OccasionInvalid, runtime));
        };
        family = (&key.0, &key.1);
    }
    let made = add_credit(runtime, family.0, family.1, &int(0), &OFF, &OFF).and_then(|id| {
        let rule = int(id);
        let now = runtime.now();
        // A concurrent cancellation leaves the row closed and keeps the original reply.
        state(runtime, "change_rule")?.change_rule(
            &rule,
            &NULL,
            &vec![
                ("state".into(), text(RuleState::Ready.as_str())),
                ("due_at".into(), Value::Float(now)),
                ("reason".into(), Value::Null),
            ],
        )?;
        Ok((rule, now))
    });
    let (rule, now) = match made {
        Ok(made) => made,
        Err(error) => return state_refusal(runtime, error),
    };
    wake(runtime);
    Ok(object(vec![
        ("done", Value::Bool(true)),
        ("refusal", Value::Null),
        ("rule", rule),
        ("expires_at", Value::Float(now + USE_NOW)),
    ]))
}

/// `counts(runtime)`: what P10's status shows of the reset actions - counts only; empty where none waits.
pub fn counts(runtime: &dyn Context) -> Map {
    let Ok(rules) = state(runtime, "reset_rules")
        .and_then(|store| store.reset_rules(&NULL, &Value::Bool(true)))
    else {
        return Map::new();
    };
    if rules.is_empty() {
        return Map::new();
    }
    let count =
        |test: &dyn Fn(&Row) -> bool| int(rules.iter().filter(|rule| test(rule)).count() as i64);
    let mut map = Map::new();
    map.insert(
        Str::new("messages"),
        count(&|rule| is(&get(rule, "capability"), MESSAGE)),
    );
    map.insert(
        Str::new("credit_rules"),
        count(&|rule| is(&get(rule, "capability"), CREDIT)),
    );
    map.insert(
        Str::new("ready"),
        count(&|rule| is(&get(rule, "state"), RuleState::Ready.as_str())),
    );
    map
}

/// A raise's class as the static name the state's errors carry.
pub fn class_of(class: &str) -> &'static str {
    match class {
        "OSError" => "OSError",
        "TypeError" => "TypeError",
        "ValueError" => "ValueError",
        "KeyError" => "KeyError",
        "AttributeError" => "AttributeError",
        "AdapterError" => "AdapterError",
        "TurnsUnavailable" => "TurnsUnavailable",
        _ => "ConfigError",
    }
}

/// `inuse.home(runtime.paths)`: the Codex home the watcher told, else CODEX_HOME's; the reference's raise where none.
pub fn codex_home(runtime: &dyn Context) -> Result<String> {
    crate::codex::home::codex_home(runtime.paths())
        .map_err(|raised| Error::python(class_of(&raised.class), "no Codex home"))
}
