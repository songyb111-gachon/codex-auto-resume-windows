//! Former names, for the crates that still call them; a new caller names [`crate::chars`] or [`crate::scalar`] itself.

pub use crate::chars::{decimal_value, is_alpha, is_digit, is_space, strip};
pub use crate::scalar::{parse_int, scalar_text as py_str};

/// [`crate::scalar::number_of`], refused with the class word.
pub fn to_float(value: &crate::json::Value) -> Result<f64, &'static str> {
    crate::scalar::number_of(value).map_err(crate::lax::FaultKind::class)
}
