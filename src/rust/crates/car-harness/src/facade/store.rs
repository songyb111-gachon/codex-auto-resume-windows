use car_machine::domain::newtypes::{HomeKey, InterruptionId};
use car_machine::domain::states::RecordState;
use car_machine::json::{Map, Str, Value};
use car_machine::lax::FaultKind;
use car_policy::classify::gates::{Limits, Vector};
use car_store::claims::Claim;
use car_store::{Error, Row};

use super::Args;

fn type_error(message: &str) -> Error {
    Error::typed(FaultKind::WrongKind, message)
}

/// One call's arguments: positional, then by keyword (the core proxy's claims read it too: coreproxy_store.rs).
pub(crate) struct Call<'a> {
    args: Args<'a>,
    kwargs: Option<&'a Map>,
}

impl<'a> Call<'a> {
    pub(crate) fn of(operation: &'a Map) -> Call<'a> {
        let args = match operation.get("args") {
            Some(Value::Array(args)) => args.as_slice(),
            _ => &[],
        };
        let kwargs = match operation.get("kwargs") {
            Some(Value::Object(kwargs)) => Some(kwargs),
            _ => None,
        };
        Call {
            args: Args(args),
            kwargs,
        }
    }

    pub(crate) fn get(&self, index: usize, name: &str) -> Option<&'a Value> {
        self.args
            .optional(index)
            .or_else(|| self.kwargs.and_then(|kwargs| kwargs.get(name)))
    }

    pub(crate) fn keywords(&self) -> impl Iterator<Item = (&'a Str, &'a Value)> {
        self.kwargs.into_iter().flatten()
    }

    pub(crate) fn value(&self, index: usize, name: &str) -> Value {
        self.get(index, name).cloned().unwrap_or(Value::Null)
    }

    pub(crate) fn id(&self) -> Result<InterruptionId, Error> {
        self.text(0, "interruption_id")
            .map(|id| InterruptionId::new(id.into()))
    }

    pub(crate) fn selection(&self) -> Result<(Vec<RecordState>, Option<HomeKey>), Error> {
        let states = match self.get(0, "states") {
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(car_store::value::text)
                .filter_map(RecordState::parse)
                .collect(),
            _ => Vec::new(),
        };
        let home = self
            .optional_text(1, "home_key")?
            .map(|key| HomeKey::new(key.into()));
        Ok((states, home))
    }

    // A guard reports even an omitted argument as a wrong kind.
    pub(crate) fn guard_number(&self, index: usize, name: &str) -> Result<f64, Error> {
        self.get(index, name)
            .and_then(car_store::value::number)
            .ok_or_else(|| type_error(&format!("{name} must be a number")))
    }

    pub(crate) fn number(&self, index: usize, name: &str) -> Result<f64, Error> {
        self.optional_number(index, name)?
            .ok_or_else(|| type_error(&format!("{name} is required")))
    }

    pub(crate) fn optional_number(&self, index: usize, name: &str) -> Result<Option<f64>, Error> {
        match self.get(index, name) {
            None | Some(Value::Null) => Ok(None),
            Some(value @ (Value::Int(_) | Value::Float(_))) => Ok(car_store::value::number(value)),
            Some(_) => Err(type_error(&format!("{name} must be a number"))),
        }
    }

    pub(crate) fn text(&self, index: usize, name: &str) -> Result<String, Error> {
        self.optional_text(index, name)?
            .ok_or_else(|| type_error(&format!("{name} is required")))
    }

    pub(crate) fn text_or(&self, index: usize, name: &str, default: &str) -> Result<String, Error> {
        Ok(self
            .optional_text(index, name)?
            .unwrap_or_else(|| default.to_string()))
    }

    pub(crate) fn optional_text(&self, index: usize, name: &str) -> Result<Option<String>, Error> {
        match self.get(index, name) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Str(found)) => Ok(Some(found.as_str().unwrap_or_default().to_string())),
            Some(_) => Err(type_error(&format!("{name} must be a str"))),
        }
    }

    /// A bool argument; anything else is the store's own refusal of it.
    pub(crate) fn flag(&self, index: usize, name: &str, refusal: &str) -> Result<bool, Error> {
        match self.get(index, name) {
            Some(Value::Bool(on)) => Ok(*on),
            _ => Err(Error::store(refusal)),
        }
    }

    pub(crate) fn truthy(&self, index: usize, name: &str) -> bool {
        self.get(index, name).is_some_and(car_store::value::truthy)
    }

    pub(crate) fn int_or(&self, index: usize, name: &str, default: i64) -> i64 {
        match self.get(index, name) {
            Some(Value::Int(found)) => found.as_i64().unwrap_or(default),
            Some(Value::Bool(on)) => i64::from(*on),
            _ => default,
        }
    }

    pub(crate) fn row(&self, index: usize, name: &str) -> Result<Row, Error> {
        match self.get(index, name) {
            Some(Value::Object(found)) => Ok(found.clone()),
            _ => Err(type_error(&format!("{name} must be a dict"))),
        }
    }

    pub(crate) fn strings(&self, index: usize, name: &str) -> Vec<String> {
        match self.get(index, name) {
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(|item| car_store::value::text(item).map(str::to_string))
                .collect(),
            _ => Vec::new(),
        }
    }

    pub(crate) fn values(&self, index: usize, name: &str) -> Vec<Value> {
        match self.get(index, name) {
            Some(Value::Array(items)) => items.clone(),
            _ => Vec::new(),
        }
    }

    fn pair(&self, index: usize, name: &str) -> Result<Option<(f64, f64)>, Error> {
        match self.get(index, name) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Array(pair)) if pair.len() == 2 => {
                match (
                    car_store::value::number(&pair[0]),
                    car_store::value::number(&pair[1]),
                ) {
                    (Some(a), Some(b)) => Ok(Some((a, b))),
                    _ => Err(type_error(&format!("{name} must be two numbers"))),
                }
            }
            Some(_) => Err(type_error(&format!("{name} must be two numbers"))),
        }
    }

    pub(crate) fn limits(&self, index: usize, name: &str) -> Result<Option<Limits>, Error> {
        let Some(found) = self.get(index, name) else {
            return Ok(None);
        };
        let Value::Object(found) = found else {
            return Ok(None);
        };
        let need = |key: &str| {
            found
                .get(key)
                .and_then(car_store::value::number)
                .ok_or_else(|| Error::typed(FaultKind::MissingField, format!("'{key}'")))
        };
        let maybe = |key: &str| found.get(key).and_then(car_store::value::number);
        Ok(Some(Limits {
            max_no_progress: need("max_no_progress")?,
            max_chain_continuations: need("max_chain_continuations")?,
            max_recovery_attempts: need("max_recovery_attempts")?,
            max_chain_seconds: maybe("max_chain_seconds"),
            managed_max_recovery_attempts: maybe("managed_max_recovery_attempts"),
        }))
    }

    pub(crate) fn gates(&self, index: usize, name: &str) -> Option<Vector> {
        let Some(Value::Object(found)) = self.get(index, name) else {
            return None;
        };
        let mut vector = Vector::default();
        for (gate, answer) in found {
            if let Value::Array(pair) = answer
                && let (Some(result), Some(reason)) = (
                    pair.first().and_then(car_store::value::text),
                    pair.get(1).and_then(car_store::value::text),
                )
            {
                vector.set(
                    gate.as_str().unwrap_or_default(),
                    (result.to_string(), reason.to_string()),
                );
            }
        }
        Some(vector)
    }

    pub(crate) fn claim(&self) -> Result<Claim, Error> {
        Ok(Claim {
            limits: self.limits(usize::MAX, "limits")?,
            gates: self.gates(usize::MAX, "gates"),
            quiet_until: self.optional_number(usize::MAX, "quiet_until")?,
            relaxed: self.optional_text(usize::MAX, "relaxed")?,
            resend: self.pair(usize::MAX, "resend")?,
            forced: self.truthy(usize::MAX, "forced"),
            caps: self.pair(usize::MAX, "caps")?,
            ..Claim::default()
        })
    }
}
