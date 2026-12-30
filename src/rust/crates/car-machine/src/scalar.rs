//! One number or one word outside a JSON document: a time in a file's name or first line, an option, a digest's part, a
//! value inside a sentence. Files of older versions and what a person typed are read by these rules, and what is written
//! here is compared, hashed or shown, so neither the digits nor the accepted forms may move.
//!
//! A refusal is a [`FaultKind`]: no number (`InvalidValue`), a value of a kind that is none (`WrongKind`), or an integer
//! past a float's reach (`NumberOverflow`).

use crate::chars::{decimal_value, is_space};
use crate::json::{Int, Value, push_float};
use crate::lax::FaultKind;

/// The most decimal digits a whole number is read with; underscores are not counted, zeros in front are. Base 16 has no
/// such limit.
const MOST_DECIMAL_DIGITS: usize = 4300;

/// The white space taken off a number's ends: among the ASCII characters only tab to carriage return and the space - so
/// not U+001C to U+001F, which [`is_space`] counts - and [`is_space`] beyond them.
fn is_number_space(c: char) -> bool {
    if c.is_ascii() {
        matches!(c, '\t'..='\r' | ' ')
    } else {
        is_space(c)
    }
}

/// A digit of any script as ASCII's.
fn ascii_digit(c: char) -> Option<char> {
    decimal_value(c).and_then(|value| char::from_digit(value, 10))
}

/// A whole number as it was written: its sign and its magnitude, `None` when that is past 128 bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parsed {
    pub negative: bool,
    pub magnitude: Option<u128>,
}

/// A whole number in base 10 or 16: white space around it, a sign, a `0x` for base 16, and digits of any script with
/// single underscores between them. Anything else, and more than 4,300 decimal digits, is none.
pub fn parse_int(text: &str, base: u32) -> Option<Parsed> {
    let chars: Vec<char> = text
        .chars()
        .map(|c| {
            if is_number_space(c) {
                ' '
            } else {
                ascii_digit(c).unwrap_or(if c.is_ascii() { c } else { '?' })
            }
        })
        .collect();
    let mut at = 0;
    while chars.get(at) == Some(&' ') {
        at += 1;
    }
    let mut negative = false;
    match chars.get(at) {
        Some('-') => {
            negative = true;
            at += 1;
        }
        Some('+') => at += 1,
        _ => {}
    }
    if base == 16 && chars.get(at) == Some(&'0') && matches!(chars.get(at + 1), Some('x' | 'X')) {
        at += 2;
        if chars.get(at) == Some(&'_') {
            at += 1;
        }
    }
    if chars.get(at) == Some(&'_') {
        return None;
    }
    let mut digits = 0;
    let mut previous = ' ';
    let mut magnitude = Some(0u128);
    while let Some(&c) = chars.get(at) {
        if c == '_' {
            if previous == '_' {
                return None;
            }
        } else if let Some(value) = c.to_digit(base) {
            digits += 1;
            magnitude = magnitude
                .and_then(|so_far| so_far.checked_mul(u128::from(base)))
                .and_then(|so_far| so_far.checked_add(u128::from(value)));
        } else {
            break;
        }
        previous = c;
        at += 1;
    }
    if digits == 0 || previous == '_' || (base == 10 && digits > MOST_DECIMAL_DIGITS) {
        return None;
    }
    while chars.get(at) == Some(&' ') {
        at += 1;
    }
    (at == chars.len()).then_some(Parsed {
        negative,
        magnitude,
    })
}

/// A float as text: the shortest digits that read back as it, as the JSON writer writes them, and `inf`, `-inf` or `nan`.
pub fn float_text(x: f64) -> String {
    if x.is_nan() {
        "nan".into()
    } else if x.is_infinite() {
        if x < 0.0 { "-inf" } else { "inf" }.into()
    } else {
        let mut out = String::new();
        push_float(&mut out, x);
        out
    }
}

/// A float's exact bits as text (`0x1.8000000000000p+1`): the form an interruption's id is a digest of.
pub fn float_hex(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x < 0.0 { "-inf" } else { "inf" }.into();
    }
    let bits = x.to_bits();
    let sign = if bits >> 63 == 1 { "-" } else { "" };
    let exponent = ((bits >> 52) & 0x7ff) as i64;
    let fraction = bits & ((1u64 << 52) - 1);
    if exponent == 0 && fraction == 0 {
        return format!("{sign}0x0.0p+0");
    }
    let (lead, unbiased) = if exponent == 0 {
        (0, -1022)
    } else {
        (1, exponent - 1023)
    };
    let direction = if unbiased < 0 { '-' } else { '+' };
    format!(
        "{sign}0x{lead}.{fraction:013x}p{direction}{}",
        unbiased.abs()
    )
}

/// The number a stored or received value stands for: a number itself, a switch as 0 or 1, a text as
/// [`number_from_text`] reads it.
pub fn number_of(value: &Value) -> Result<f64, FaultKind> {
    match value {
        Value::Bool(on) => Ok(f64::from(u8::from(*on))),
        Value::Float(x) => Ok(*x),
        Value::Int(int) => whole_as_float(int),
        Value::Str(text) => number_from_text(text.as_str().ok_or(FaultKind::InvalidValue)?),
        _ => Err(FaultKind::WrongKind),
    }
}

/// An integer as the nearest float, refused past a float's reach.
pub fn whole_as_float(int: &Int) -> Result<f64, FaultKind> {
    match int.to_string().parse::<f64>() {
        Ok(x) if x.is_finite() => Ok(x),
        _ => Err(FaultKind::NumberOverflow),
    }
}

/// A number written as text: digits of any script, a point, an exponent, single underscores between digits, `inf`,
/// `infinity` or `nan` in any case, a sign, and white space around it.
pub fn number_from_text(text: &str) -> Result<f64, FaultKind> {
    let ascii: String = text
        .trim_matches(is_number_space)
        .chars()
        .map(|c| ascii_digit(c).unwrap_or(c))
        .collect();
    let (negative, body) = match ascii.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, ascii.strip_prefix('+').unwrap_or(&ascii)),
    };
    let signed = |x: f64| if negative { -x } else { x };
    match body.to_ascii_lowercase().as_str() {
        "inf" | "infinity" => return Ok(signed(f64::INFINITY)),
        "nan" => return Ok(signed(f64::NAN)),
        _ => {}
    }
    unsigned_from_ascii(body)
        .map(signed)
        .ok_or(FaultKind::InvalidValue)
}

/// Digits with at most one point and an optional exponent. Rust's own reader takes more (a second sign, a bare `inf`), so
/// the form is checked first.
fn unsigned_from_ascii(body: &str) -> Option<f64> {
    let bytes = body.as_bytes();
    let digit = |at: Option<usize>| {
        at.and_then(|at| bytes.get(at))
            .is_some_and(u8::is_ascii_digit)
    };
    let mut clean = String::with_capacity(body.len());
    for (at, &byte) in bytes.iter().enumerate() {
        if byte != b'_' {
            clean.push(byte.is_ascii().then_some(char::from(byte))?);
        } else if !(digit(at.checked_sub(1)) && digit(Some(at + 1))) {
            return None;
        }
    }
    let (mantissa, exponent) = match clean.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, Some(exponent)),
        None => (clean.as_str(), None),
    };
    let digits = |text: &str| text.bytes().all(|b| b.is_ascii_digit());
    let (whole, part) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if (whole.is_empty() && part.is_empty()) || !digits(whole) || !digits(part) {
        return None;
    }
    if let Some(exponent) = exponent {
        let bare = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
        if bare.is_empty() || !digits(bare) {
            return None;
        }
    }
    clean.parse().ok()
}

/// A single value as a sentence or a line of the log shows it: `None`, `True` and `False` for null and the switches, a
/// number's digits, a text as it is (half a pair as U+FFFD). A list or an object shows nothing.
pub fn scalar_text(value: &Value) -> String {
    match value {
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Int(int) => int.to_string(),
        Value::Float(x) => float_text(*x),
        Value::Str(text) => String::from_utf8_lossy(text.as_bytes()).into_owned(),
        Value::Array(_) | Value::Object(_) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(text: &str) -> Option<(bool, Option<u128>)> {
        parse_int(text, 16).map(|p| (p.negative, p.magnitude))
    }

    #[test]
    fn a_whole_number_in_base_sixteen() {
        assert_eq!(parsed("ff"), Some((false, Some(255))));
        assert_eq!(parsed(" 0xFF "), Some((false, Some(255))));
        assert_eq!(parsed("0x_f_f"), Some((false, Some(255))));
        assert_eq!(parsed("-0"), Some((true, Some(0))));
        assert_eq!(parsed("f__f"), None);
        assert_eq!(parsed("_ff"), None);
        assert_eq!(parsed("ff_"), None);
        assert_eq!(parsed("0x"), None);
        assert_eq!(parsed(""), None);
        assert_eq!(parsed("\u{660}\u{661}"), Some((false, Some(1))));
    }

    #[test]
    fn a_floats_two_forms() {
        assert_eq!(float_hex(1.0), "0x1.0000000000000p+0");
        assert_eq!(float_hex(0.0), "0x0.0p+0");
        assert_eq!(float_hex(-0.0), "-0x0.0p+0");
        assert_eq!(float_hex(5e-324), "0x0.0000000000001p-1022");
        assert_eq!(float_hex(1710.5), "0x1.aba0000000000p+10");
        assert_eq!(float_text(1e16), "1e+16");
    }

    #[test]
    fn a_number_from_text() {
        assert_eq!(number_from_text("1_700_000_148.5"), Ok(1_700_000_148.5));
        assert_eq!(number_from_text(" 12\n"), Ok(12.0));
        for text in [
            "1__0", "_1", "1_", "1_.5", "", ".", "e5", "1e", "1e+", "1e5e5", "1.2.3", "--1", "+-1",
            "1\u{e9}", "in", "0x1",
        ] {
            assert_eq!(
                number_from_text(text),
                Err(FaultKind::InvalidValue),
                "{text}"
            );
        }
        assert_eq!(number_from_text("\u{0661}.\u{0662}"), Ok(1.2));
        assert_eq!(
            number_from_text("-0").unwrap().to_bits(),
            (-0.0f64).to_bits()
        );
        assert!(number_from_text("-Infinity").unwrap().is_infinite());
        assert!(number_from_text("NaN").unwrap().is_nan());
    }
}
