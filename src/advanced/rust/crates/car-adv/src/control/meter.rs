//! The usage windows as the meter's code and the cards read them (`engine/usage.py`).

use car_machine::json::Value;

pub const FIVE_HOUR: i64 = 300;
pub const WEEKLY: i64 = 10080;
pub const WINDOWS: [i64; 2] = [FIVE_HOUR, WEEKLY];

/// `value` as a float for a number (`int` or `float`, never a bool); None otherwise.
pub fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(number) => number.as_i64().map(|n| n as f64),
        Value::Float(number) => Some(*number),
        _ => None,
    }
}
