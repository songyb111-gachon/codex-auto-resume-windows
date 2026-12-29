//! Colour arithmetic on #RRGGBB, and nothing that decides a colour (brand/colour.py).

use crate::error::{BrandError, Checked, boundary};
use crate::number::{floor_integer, max, min};

/// `int(text, 16)` for one channel's two characters: ASCII hex digits, a sign or a space beside one digit.
///
/// Python's `int()` also takes other scripts' decimal digits and Unicode spaces; no colour the product holds has
/// one, and a colour that did would be a mistake in the table. Here such a colour is refused (ValueError).
fn channel(part: &[char]) -> Checked<i64> {
    let text: String = part.iter().collect();
    let trimmed = text.trim_matches(|c: char| matches!(c, ' ' | '\t'..='\r' | '\x1c'..='\x1f'));
    let (sign, digits) = match trimmed.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, trimmed.strip_prefix('+').unwrap_or(trimmed)),
    };
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(BrandError::InvalidValue);
    }
    i64::from_str_radix(digits, 16)
        .map(|value| sign * value)
        .map_err(|_| BrandError::InvalidValue)
}

/// `#RRGGBB` to a byte triple (`rgb`).
pub(crate) fn rgb_checked(value: &str) -> Checked<[i64; 3]> {
    let text: Vec<char> = value.trim_start_matches('#').chars().collect();
    if text.len() != 6 {
        return Err(BrandError::InvalidValue);
    }
    Ok([
        channel(&text[0..2])?,
        channel(&text[2..4])?,
        channel(&text[4..6])?,
    ])
}

/// `"%02X" % value`.
pub fn hex2(value: i64) -> String {
    if value < 0 {
        format!("-{:X}", value.unsigned_abs())
    } else {
        format!("{value:02X}")
    }
}

/// `"#%02X%02X%02X" % triple`.
pub fn hex(triple: [i64; 3]) -> String {
    format!("#{}{}{}", hex2(triple[0]), hex2(triple[1]), hex2(triple[2]))
}

/// `one` moved `amount` of the way toward `other`, per channel, rounded half up (`mix`).
pub(crate) fn mix_checked(one: &str, other: &str, amount: f64) -> Checked<String> {
    let (a, b) = (rgb_checked(one)?, rgb_checked(other)?);
    let mut out = [0i64; 3];
    for index in 0..3 {
        out[index] = floor_integer(a[index] as f64 + (b[index] - a[index]) as f64 * amount + 0.5)?;
    }
    Ok(hex(out))
}

/// Every channel times `factor`, rounded half up and held at 255: CSS `brightness()` (`brighten`).
pub(crate) fn brighten_checked(value: &str, factor: f64) -> Checked<String> {
    let channels = rgb_checked(value)?;
    let mut out = [0i64; 3];
    for index in 0..3 {
        out[index] = floor_integer(channels[index] as f64 * factor + 0.5)?.min(255);
    }
    Ok(hex(out))
}

fn linear(byte: i64) -> f64 {
    let part = byte as f64 / 255.0;
    if part <= 0.04045 {
        part / 12.92
    } else {
        ((part + 0.055) / 1.055).powf(2.4)
    }
}

/// The relative luminance WCAG measures (`luminance`).
pub(crate) fn luminance_checked(value: &str) -> Checked<f64> {
    Ok(luminance_rgb(rgb_checked(value)?))
}

fn luminance_rgb([red, green, blue]: [i64; 3]) -> f64 {
    0.2126 * linear(red) + 0.7152 * linear(green) + 0.0722 * linear(blue)
}

/// WCAG contrast ratio (`contrast`).
pub(crate) fn contrast_checked(one: &str, other: &str) -> Checked<f64> {
    Ok(contrast_luminance(
        luminance_checked(one)?,
        luminance_checked(other)?,
    ))
}

fn contrast_luminance(first: f64, second: f64) -> f64 {
    let lighter = max(first, second);
    let darker = min(first, second);
    (lighter + 0.05) / (darker + 0.05)
}

boundary!(rgb(value: &str) -> [i64; 3] = rgb_checked);
boundary!(mix(one: &str, other: &str, amount: f64) -> String = mix_checked);
boundary!(brighten(value: &str, factor: f64) -> String = brighten_checked);
boundary!(luminance(value: &str) -> f64 = luminance_checked);
boundary!(contrast(one: &str, other: &str) -> f64 = contrast_checked);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checked_colour_refusals_keep_their_order() {
        assert_eq!(
            [
                brighten_checked("invalid", f64::INFINITY),
                brighten_checked("#000101", f64::INFINITY),
                brighten_checked("#010001", f64::INFINITY),
                mix_checked("#010305", "#010305", f64::NAN),
            ],
            [
                Err(crate::BrandError::InvalidValue),
                Err(crate::BrandError::NotANumber),
                Err(crate::BrandError::InfiniteInteger),
                Err(crate::BrandError::NotANumber),
            ]
        );
    }
}
