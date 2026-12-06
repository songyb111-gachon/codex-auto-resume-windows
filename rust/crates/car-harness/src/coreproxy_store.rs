//! The core proxy's store (seat coreproxy-store, TESTS-RUST-DESIGN 8 row 3a): the Python `Store` a test builds under
//! CODEX_AR_CORE=rust is a session of car-store's own `Store`, held here across requests, every forwarded method
//! answered by car-store (tests/rustdiff/coreproxy/store.py is the Python side).
//!
//! * `coreproxy.store.open` {session, home, migrate, check, clock}: `Store(home, migrate=..., check=..., clock=...)`.
//!   `clock` true: the store's clock is the test's own, asked back at each read as `{"ask": "coreproxy.clock", "args":
//!   [session]}`; false: the wall clock (the reference's default `time.time`). The reply is `{"migrated_from": n}` or
//!   `{"raised": class, "message": text}`.
//! * `coreproxy.store.call` {session, method, args, kwargs}: one method, named as the Python's, answered as
//!   `store::call` answers it (the value, or `{"raised", "message"}`).
//! * `coreproxy.store.close` {session}: `close()`; the session stays, closed, so a later call meets "Store is closed".
//! * `coreproxy.store.drop` {sessions}: the Python objects let go.
//!
//! The mutation switch (TESTS-RUST-DESIGN 6, "a forward no test kills is not counted"): `CAR_COREPROXY_FAULT` names a
//! forwarded method (or `open`); that method's answer is changed (`fault`) before it is written, and a method the
//! reference answers None for (WRITES_ONLY) is not run at all. Read here only: this
//! crate is the dev-only harness, never shipped.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;

use car_machine::json::{Map, Str, Value};
use car_policy::plug::Point;
use car_store::{Options, Store};

use crate::store::raised;

/// The mutation switch's variable.
pub const FAULT: &str = "CAR_COREPROXY_FAULT";

thread_local! {
    static SESSIONS: RefCell<HashMap<i64, Store>> = RefCell::new(HashMap::new());
}

fn session_of(request: &Map) -> i64 {
    match request.get("session") {
        Some(Value::Int(found)) => found.as_i64().unwrap_or(0),
        _ => 0,
    }
}

fn flag(request: &Map, name: &str, default: bool) -> bool {
    match request.get(name) {
        Some(Value::Bool(on)) => *on,
        _ => default,
    }
}

/// The test's clock, asked back; what cannot be read is NaN, which the store's own check refuses as Python's would.
fn asked_clock(session: i64) -> f64 {
    match crate::engine::ask("coreproxy.clock", vec![Value::from(session)]) {
        Ok(Value::Float(found)) => found,
        Ok(Value::Int(found)) => found.as_i64().map_or(f64::NAN, |whole| whole as f64),
        _ => f64::NAN,
    }
}

fn open(request: &Map) -> Value {
    let session = session_of(request);
    let Some(home) = request.get("home").and_then(car_store::value::text) else {
        return raised(&car_store::Error::Python(
            "TypeError",
            "home is required".into(),
        ));
    };
    let options = Options {
        migrate: flag(request, "migrate", false),
        check: flag(request, "check", true),
        clock: if flag(request, "clock", false) {
            Box::new(move || asked_clock(session))
        } else {
            Box::new(car_store::session::wall_clock)
        },
        links: crate::links::for_store(),
    };
    match Store::open_with(Path::new(home), options) {
        Ok(store) => {
            let mut map = Map::new();
            map.insert(
                Str::new("migrated_from"),
                store.migrated_from.map_or(Value::Null, Value::from),
            );
            SESSIONS.with(|sessions| sessions.borrow_mut().insert(session, store));
            Value::Object(map)
        }
        Err(error) => raised(&error),
    }
}

/// `reserve` and `reserve_detailed` with what `store::call` leaves at its default: `plugged` (`not guard(ledger).null`)
/// and `carried` (the points the send carries), sent beside the arguments. car-store asks no ledger (claims.rs: a
/// plugged claim's ledger defers); store.py forwards only a plug whose `claim_ledger` is the base hook's DEFER.
fn claim(store: &Store, method: &str, request: &Map) -> Value {
    let call = crate::store::Call::of(request);
    let found = (|| -> Result<Value, car_store::Error> {
        let key = call.text(0, "interruption_id")?;
        let now = call.number(1, "now")?;
        let mut options = call.claim()?;
        options.plugged = flag(request, "plugged", false);
        if let Some(Value::Array(points)) = request.get("carried") {
            options.carried = points
                .iter()
                .filter_map(|point| car_store::value::text(point).and_then(Point::parse))
                .collect();
        }
        Ok(if method == "reserve" {
            Value::Bool(store.reserve(&key, now, &options)?)
        } else {
            crate::store::claimed(store.reserve_detailed(&key, now, &options)?)
        })
    })();
    found.unwrap_or_else(|error| raised(&error))
}

fn call(request: &Map) -> Value {
    let session = session_of(request);
    let method = request
        .get("method")
        .and_then(car_store::value::text)
        .unwrap_or_default();
    SESSIONS.with(|sessions| match sessions.borrow().get(&session) {
        Some(store) if matches!(method, "reserve" | "reserve_detailed") => {
            claim(store, method, request)
        }
        Some(store) => crate::store::call(store, request),
        None => raised(&car_store::Error::store("Store is closed")),
    })
}

fn close(request: &Map) -> Value {
    let session = session_of(request);
    SESSIONS.with(|sessions| {
        if let Some(store) = sessions.borrow_mut().get_mut(&session) {
            store.close();
        }
    });
    Value::Null
}

fn drop_sessions(request: &Map) -> Value {
    if let Some(Value::Array(gone)) = request.get("sessions") {
        SESSIONS.with(|sessions| {
            let mut sessions = sessions.borrow_mut();
            for each in gone {
                if let Value::Int(found) = each
                    && let Some(key) = found.as_i64()
                {
                    sessions.remove(&key);
                }
            }
        });
    }
    Value::Null
}

/// Whether an answer is a raise (`{"raised", "message"}`, `store::raised`'s shape).
fn is_raise(value: &Value) -> bool {
    matches!(value, Value::Object(map) if map.len() == 2 && map.contains_key("raised") && map.contains_key("message"))
}

/// The methods the reference's Store answers None (`-> None`): under the mutation switch they are not run at all (their
/// answer is no evidence; what they write is).
const WRITES_ONLY: &[&str] = &[
    "set_enabled",
    "set_thread_enabled",
    "update",
    "record_gates",
    "cancel_thread",
    "usage_not_checked",
    "early_check_taken",
    "heartbeat",
];

/// The answer changed, as the mutation switch asks: a raise becomes no raise, and any value another of its kind (a row
/// or a mapping emptied).
pub fn fault(value: Value) -> Value {
    if is_raise(&value) {
        return Value::Null;
    }
    match value {
        Value::Bool(on) => Value::Bool(!on),
        Value::Int(found) => Value::from(found.as_i64().map_or(1, |whole| whole.wrapping_add(1))),
        Value::Float(found) => Value::Float(found + 1.0),
        Value::Str(found) => {
            Value::from(format!("{}!", found.as_str().unwrap_or_default()).as_str())
        }
        Value::Null => Value::from("fault"),
        Value::Array(mut items) => {
            if items.pop().is_none() {
                items.push(Value::Null);
            }
            Value::Array(items)
        }
        Value::Object(map) if map.is_empty() => {
            let mut map = map;
            map.insert(Str::new("coreproxy_fault"), Value::Bool(true));
            Value::Object(map)
        }
        Value::Object(_) => Value::Object(Map::new()),
    }
}

fn faulted(name: &str) -> bool {
    std::env::var(FAULT).is_ok_and(|named| named == name)
}

/// `coreproxy.store.<op>`.
pub fn answer(op: &str, request: &Map) -> Value {
    match op {
        "open" => {
            let found = open(request);
            if faulted("open") { fault(found) } else { found }
        }
        "call" => {
            let method = request
                .get("method")
                .and_then(car_store::value::text)
                .unwrap_or_default();
            if !faulted(method) {
                return call(request);
            }
            if WRITES_ONLY.contains(&method) {
                return Value::Null;
            }
            fault(call(request))
        }
        "close" => close(request),
        "drop" => drop_sessions(request),
        _ => crate::rejected("this call is not ported", crate::NOT_PORTED),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fault_changes_every_kind_of_answer() {
        assert_eq!(fault(Value::Bool(true)), Value::Bool(false));
        assert_eq!(fault(Value::from(2_i64)), Value::from(3_i64));
        assert_eq!(fault(Value::Null), Value::from("fault"));
        assert_eq!(
            fault(Value::Array(Vec::new())),
            Value::Array(vec![Value::Null])
        );
        let raise = raised(&car_store::Error::store("no"));
        assert_eq!(fault(raise), Value::Null);
    }
}
