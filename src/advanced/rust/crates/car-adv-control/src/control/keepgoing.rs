//! `control/keepgoing.py`: the Dashboard's keep going (v0.6.15-beta) - the conversations kept going read,
//! one picked with a count, one stopped. Each the long-lived bridge's, the Dashboard's alone, against the generation
//! the page read; no MCP tool reaches any of them.

use car_machine::domain::ids;
use car_machine::json::{Map, Str, Value};

use super::context::Context;
use super::kit::{int, is, object, shown, small, text, with};
use super::resets::{
    Result, failed, generation, refusal, refused_here, stale, standing, state, switched_off,
    verdict,
};
use crate::state::sql::{Row, get as input};
use crate::vocabulary::{KeepReason, KeepState, Measurement, Refusal};

pub const CAPABILITY: &str = "keep_going";
/// Until MK - a throwaway conversation with a plan, its steps' statuses read - passes for the Codex in force.
pub const UNMEASURED_COUNT: i64 = 3;

/// `allowed(count, measured)`: its count, or no more than UNMEASURED_COUNT until MK passed.
pub fn allowed(count: i64, measured: bool) -> i64 {
    if measured {
        count
    } else {
        count.min(UNMEASURED_COUNT)
    }
}

/// `state.continuations.KEEP_COUNTS`: 1 to 10.
pub const KEEP_COUNTS: std::ops::RangeInclusive<i64> = 1..=10;
pub const SHOWN: &[&str] = &[
    "thread_id",
    "count",
    "used",
    "armed_at",
    "state",
    "reason",
    "finished_at",
];

fn measured(runtime: &dyn Context) -> bool {
    verdict(runtime, Measurement::Mk) == Some("pass")
}

/// `view(runtime)`: advanced-keep-going.
pub fn view(runtime: &dyn Context) -> Result<Value> {
    let read = || -> Result<(Vec<Row>, Value)> {
        let rows = state(runtime, "keep_going")?.kept_threads()?;
        Ok((rows, generation(runtime)?))
    };
    let Ok((rows, generation)) = read() else {
        return Ok(refusal(Refusal::StateUnavailable));
    };
    let measured = measured(runtime);
    let mut shown_rows = Vec::new();
    for row in &rows {
        let mut item: Map = shown(row, SHOWN);
        let count = input(row, "count");
        let Some(count) = small(count) else {
            return Err(crate::state::Error::type_error(
                "unsupported operand type(s) for min",
            ));
        };
        item.insert(Str::new("allowed"), int(allowed(count, measured)));
        if let Ok(home) = super::resets::codex_home(runtime)
            && runtime.state().kept_elsewhere(
                &car_machine::scalar::scalar_text(input(row, "thread_id")),
                &home,
            )?
        {
            item.insert("gate_reason".into(), text("other_home"));
            item.insert("reason_key".into(), text("homes.state.other_home"));
        }
        shown_rows.push(Value::Object(item));
    }
    Ok(object(vec![
        ("done", Value::Bool(true)),
        ("refusal", Value::Null),
        ("generation", generation),
        ("rows", Value::Array(shown_rows)),
        ("count_capped", Value::Bool(!measured)),
        (
            "count_failed",
            Value::Bool(failed(runtime, Measurement::Mk)),
        ),
        (
            "limits",
            object(vec![
                ("count", int(*KEEP_COUNTS.end())),
                ("unmeasured", int(UNMEASURED_COUNT)),
            ]),
        ),
    ]))
}

/// `set_one(runtime, argument)`: advanced-keep-going-set.
pub fn set_one(runtime: &dyn Context, argument: &Map) -> Result<Value> {
    if stale(runtime, input(argument, "generation")) {
        return Ok(refused_here(Refusal::StaleGeneration, runtime));
    }
    let (thread, count) = (input(argument, "thread_id"), input(argument, "count"));
    if !ids::is_uuid(thread) {
        return Ok(refused_here(Refusal::InvalidRequest, runtime));
    }
    if !small(count).is_some_and(|count| KEEP_COUNTS.contains(&count)) {
        return Ok(refused_here(Refusal::KeepCountInvalid, runtime));
    }
    if !standing(runtime, CAPABILITY)? {
        return Ok(refused_here(Refusal::NotOn, runtime));
    }
    if switched_off(runtime, thread) {
        return Ok(refused_here(Refusal::ConversationOff, runtime));
    }
    let at = Value::Float(runtime.now());
    if state(runtime, "set_keep_going")
        .and_then(|s| s.set_keep_going(thread, count, &at))
        .is_err()
    {
        return Ok(refused_here(Refusal::StateUnavailable, runtime));
    }
    Ok(with(view(runtime)?, vec![("done", Value::Bool(true))]))
}

/// `stop(runtime, argument)`: advanced-keep-going-stop (by_person).
pub fn stop(runtime: &dyn Context, argument: &Map) -> Result<Value> {
    if stale(runtime, input(argument, "generation")) {
        return Ok(refused_here(Refusal::StaleGeneration, runtime));
    }
    let thread = input(argument, "thread_id");
    if !ids::is_uuid(thread) {
        return Ok(refused_here(Refusal::InvalidRequest, runtime));
    }
    let stopped = (|| -> Result<bool> {
        let Some(row) = state(runtime, "keep_going")?.kept_thread(thread)? else {
            return Ok(false);
        };
        if !is(input(&row, "state"), KeepState::On.as_str()) {
            return Ok(false);
        }
        let at = Value::Float(runtime.now());
        state(runtime, "stop_keep_going")?.stop_keep_going(
            &text(KeepReason::ByPerson.as_str()),
            thread,
            &at,
        )?;
        Ok(true)
    })();
    match stopped {
        Ok(true) => {}
        Ok(false) => return Ok(refused_here(Refusal::InvalidRequest, runtime)),
        Err(_) => return Ok(refused_here(Refusal::StateUnavailable, runtime)),
    }
    Ok(with(view(runtime)?, vec![("done", Value::Bool(true))]))
}
