//! C# constants and their numeric formatting.

use crate::{
    data::{D, Num},
    error::{BrandError, Checked},
    number,
};

/// One constant's value as `_literal` reads it.
#[derive(Clone, Copy, Debug)]
pub(super) enum Lit {
    Bool(bool),
    N(Num),
}

pub(super) fn literal(kind: &str, value: Lit) -> Checked<String> {
    let number = match value {
        Lit::Bool(flag) => {
            if kind == "bool" {
                return Ok(if flag { "true" } else { "false" }.to_owned());
            }
            Num::I(i64::from(flag))
        }
        Lit::N(number) => {
            if kind == "bool" {
                return Err(BrandError::InvalidValue);
            }
            number
        }
    };
    if kind == "int" {
        return match number {
            Num::I(int) => Ok(int.to_string()),
            Num::F(x) if x.fract() == 0.0 => Ok(number::truncated_decimal(x)),
            Num::F(_) => Err(BrandError::InvalidValue),
        };
    }
    Ok(real_literal(number.f(), kind == "float"))
}

fn real_literal(x: f64, single: bool) -> String {
    let text = if x.fract() == 0.0 && x.is_finite() {
        number::truncated_decimal(x)
    } else {
        number::shortest_decimal(number::round_to(x, 6))
    };
    if single { text + "f" } else { text }
}

pub(super) fn int(value: i64) -> Lit {
    Lit::N(Num::I(value))
}

pub(super) fn double(value: f64) -> Lit {
    Lit::N(Num::F(value))
}

pub(super) fn num(value: &D) -> Lit {
    Lit::N(value.n())
}
