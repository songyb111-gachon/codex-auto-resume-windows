//! Notification counts and durations retain all decimal digits, even beyond machine integers.
use car_machine::chars;
use car_machine::json::{Int, Value};
use car_machine::lax::FaultKind;
use car_machine::scalar;
use std::cmp::Ordering;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Whole {
    pub negative: bool,
    pub digits: String,
}

impl Whole {
    pub fn from_i64(value: i64) -> Whole {
        Whole {
            negative: value < 0,
            digits: value.unsigned_abs().to_string(),
        }
    }

    fn of_text(text: String) -> Whole {
        let (negative, digits) = match text.strip_prefix('-') {
            Some(rest) => (true, rest.to_owned()),
            None => (false, text),
        };
        let digits = digits.trim_start_matches('0');
        if digits.is_empty() {
            Whole {
                negative: false,
                digits: "0".into(),
            }
        } else {
            Whole {
                negative,
                digits: digits.into(),
            }
        }
    }

    pub fn of(value: &Value) -> Result<Whole, &'static str> {
        Self::read(value).map_err(FaultKind::class)
    }

    fn read(value: &Value) -> Result<Self, FaultKind> {
        match value {
            Value::Bool(on) => Ok(Whole::from_i64(i64::from(*on))),
            Value::Int(int) => Ok(Whole::of_text(int.to_string())),
            Value::Float(x) => {
                if x.is_nan() {
                    return Err(FaultKind::InvalidValue);
                }
                if x.is_infinite() {
                    return Err(FaultKind::NumberOverflow);
                }
                let text = format!("{:.0}", x.trunc().abs());
                let mut whole = Whole::of_text(text);
                whole.negative = whole.digits != "0" && *x < 0.0;
                Ok(whole)
            }
            Value::Str(text) => {
                let text = text.as_str().ok_or(FaultKind::InvalidValue)?;
                let parsed = scalar::parse_int(text, 10).ok_or(FaultKind::InvalidValue)?;
                let digits = match parsed.magnitude {
                    Some(n) => n.to_string(),
                    None => text
                        .chars()
                        .filter_map(|c| {
                            chars::decimal_value(c).and_then(|d| char::from_digit(d, 10))
                        })
                        .collect(),
                };
                let mut whole = Whole::of_text(digits);
                whole.negative = !whole.is_zero() && parsed.negative;
                Ok(whole)
            }
            _ => Err(FaultKind::WrongKind),
        }
    }

    pub fn is_zero(&self) -> bool {
        self.digits == "0"
    }

    pub fn is_positive(&self) -> bool {
        !self.negative && !self.is_zero()
    }

    pub fn small(&self) -> Option<i64> {
        let magnitude: i64 = self.digits.parse().ok()?;
        Some(if self.negative { -magnitude } else { magnitude })
    }

    pub fn divmod(&self, by: u64) -> (Whole, u64) {
        let mut quotient = String::with_capacity(self.digits.len());
        let mut rest: u128 = 0;
        for digit in self.digits.bytes() {
            rest = rest * 10 + u128::from(digit - b'0');
            let place = rest / u128::from(by);
            rest %= u128::from(by);
            if !(quotient.is_empty() && place == 0) {
                quotient.push(char::from(b'0' + place as u8));
            }
        }
        if quotient.is_empty() {
            quotient.push('0');
        }
        (
            Whole {
                negative: false,
                digits: quotient,
            },
            rest as u64,
        )
    }

    pub fn cmp_small(&self, other: i64) -> Ordering {
        match self.small() {
            Some(value) => value.cmp(&other),
            None if self.negative => Ordering::Less,
            None => Ordering::Greater,
        }
    }
}

impl std::fmt::Display for Whole {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.negative {
            formatter.write_str("-")?;
        }
        formatter.write_str(&self.digits)
    }
}

pub fn from_integer(int: &Int) -> Whole {
    Whole::of_text(int.to_string())
}
