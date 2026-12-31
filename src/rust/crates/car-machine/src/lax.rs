//! Decode external fields without changing their values or the point at which they can fail.
//!
//! A field that is exactly a `T` becomes [`Lax::Typed`]. Any other value stays in [`Lax::Odd`] until
//! its reader needs it. [`Lax::to_value`] preserves the original for output in either case.
//!
//! For the fields of the same three inputs [`crate::pyval`] names: a stored row or setting, Codex's own output, a
//! request from outside.
//!
//! [`FaultKind`] names shared failures. [`Fault`] and [`FaultContext`] retain diagnostic text and
//! accept unfamiliar class names from existing boundaries.

mod fault;

pub use fault::{DatabaseCause, Fault, FaultContext, FaultKind};

use crate::domain::states::RecordState;
use crate::json::{Int, Str, Value};

/// A kind a value from outside can be exactly: decoded only when writing it back gives the same value, bit for bit
/// and kind for kind (a `bool` is not an `int`, an `int` is not a `float`), so [`Lax::to_value`] never changes it.
pub trait Decode: Sized {
    fn decode(value: &Value) -> Option<Self>;
    fn encode(&self) -> Value;
}

impl Decode for bool {
    fn decode(value: &Value) -> Option<bool> {
        match value {
            Value::Bool(on) => Some(*on),
            _ => None,
        }
    }

    fn encode(&self) -> Value {
        Value::Bool(*self)
    }
}

impl Decode for i64 {
    fn decode(value: &Value) -> Option<i64> {
        match value {
            Value::Int(int) => int.as_i64(),
            _ => None,
        }
    }

    fn encode(&self) -> Value {
        Value::Int(Int::from(*self))
    }
}

impl Decode for f64 {
    fn decode(value: &Value) -> Option<f64> {
        match value {
            Value::Float(x) => Some(*x),
            _ => None,
        }
    }

    fn encode(&self) -> Value {
        Value::Float(*self)
    }
}

/// A Python number that is not a `bool`: an `int` of any size or a `float`, kept as it was.
#[derive(Clone, Debug, PartialEq)]
pub enum Number {
    Int(Int),
    Float(f64),
}

impl Decode for Number {
    fn decode(value: &Value) -> Option<Number> {
        match value {
            Value::Int(int) => Some(Number::Int(int.clone())),
            Value::Float(x) => Some(Number::Float(*x)),
            _ => None,
        }
    }

    fn encode(&self) -> Value {
        match self {
            Number::Int(int) => Value::Int(int.clone()),
            Number::Float(x) => Value::Float(*x),
        }
    }
}

impl Decode for Str {
    fn decode(value: &Value) -> Option<Str> {
        match value {
            Value::Str(text) => Some(text.clone()),
            _ => None,
        }
    }

    fn encode(&self) -> Value {
        Value::Str(self.clone())
    }
}

/// A text without a lone surrogate (one with is `Odd`: no Rust `String` holds it).
impl Decode for String {
    fn decode(value: &Value) -> Option<String> {
        match value {
            Value::Str(text) => text.as_str().map(str::to_owned),
            _ => None,
        }
    }

    fn encode(&self) -> Value {
        Value::Str(Str::new(self))
    }
}

/// One of the 27 state words; any other text, or anything not a text, is `Odd`.
impl Decode for RecordState {
    fn decode(value: &Value) -> Option<RecordState> {
        match value {
            Value::Str(text) => text.as_str().and_then(RecordState::parse),
            _ => None,
        }
    }

    fn encode(&self) -> Value {
        Value::lit(self.as_str())
    }
}

/// A value from outside: exactly a `T`, or the odd value as it came.
#[derive(Clone, Debug, PartialEq)]
pub enum Lax<T> {
    Typed(T),
    Odd(Value),
}

impl<T: Decode> Lax<T> {
    /// `Typed` when the value is exactly a `T` (writing it back gives the same value), else `Odd(value)`.
    pub fn decode(value: Value) -> Lax<T> {
        match T::decode(&value) {
            Some(typed) => Lax::Typed(typed),
            None => Lax::Odd(value),
        }
    }

    /// The value it was read from, unchanged.
    pub fn to_value(&self) -> Value {
        match self {
            Lax::Typed(typed) => typed.encode(),
            Lax::Odd(value) => value.clone(),
        }
    }
}

impl<T> Lax<T> {
    pub fn typed(&self) -> Option<&T> {
        match self {
            Lax::Typed(typed) => Some(typed),
            Lax::Odd(_) => None,
        }
    }

    pub fn is_odd(&self) -> bool {
        matches!(self, Lax::Odd(_))
    }

    /// Only an odd field asks its reader for a fault, at the point of use.
    pub fn require(&self, fault: impl FnOnce(&Value) -> Fault) -> Result<&T, Fault> {
        match self {
            Lax::Typed(typed) => Ok(typed),
            Lax::Odd(value) => Err(fault(value)),
        }
    }
}
