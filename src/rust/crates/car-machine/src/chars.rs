//! The classes of a character, over one Unicode version: white space, letters and decimal digits of any script.
//!
//! Stored files, settings and what a person typed were always read with these classes, and Rust's own differ: they do not
//! count U+001C to U+001F as white space and they count letter-like numbers as letters. The tables are generated
//! (`tests/rustdiff/gen_tables.py`, `gen_advcodex.py`), so the version does not move with the compiler.

use std::cmp::Ordering;

use crate::alpha_gen::ALPHA;
use crate::pytext_tables::{DECIMAL_ZEROS, SPACE};

fn within(table: &[(u32, u32)], c: char) -> bool {
    let point = u32::from(c);
    table
        .binary_search_by(|&(low, high)| {
            if point < low {
                Ordering::Greater
            } else if point > high {
                Ordering::Less
            } else {
                Ordering::Equal
            }
        })
        .is_ok()
}

/// White space, U+001C to U+001F and U+0085 among it.
pub fn is_space(c: char) -> bool {
    within(SPACE, c)
}

/// Whether a text is letters only (categories Lm, Lt, Lu, Ll and Lo), and at least one.
pub fn is_alpha(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| within(ALPHA, c))
}

/// `text` without the white space at its ends.
pub fn strip(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// The words between white space, in order; none is empty.
pub fn split(text: &str) -> impl Iterator<Item = &str> {
    text.split(is_space).filter(|word| !word.is_empty())
}

/// The value of a decimal digit of any script.
pub fn decimal_value(c: char) -> Option<u32> {
    let point = u32::from(c);
    if point < 0x80 {
        return c.to_digit(10);
    }
    let at = DECIMAL_ZEROS.partition_point(|&zero| zero <= point);
    let zero = *DECIMAL_ZEROS.get(at.checked_sub(1)?)?;
    (point - zero < 10).then(|| point - zero)
}

/// Whether `c` is a decimal digit of any script.
pub fn is_digit(c: char) -> bool {
    decimal_value(c).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_and_digits_of_any_script() {
        assert!(is_space('\u{1c}'));
        assert!(!is_space('a'));
        assert_eq!(strip("\u{a0} a \u{3000}"), "a");
        assert_eq!(
            split("1.5\u{1c}rescan").collect::<Vec<_>>(),
            vec!["1.5", "rescan"]
        );
        assert_eq!(split(" \u{3000}\u{1f}").count(), 0);
        assert_eq!(decimal_value('\u{0660}'), Some(0));
        assert_eq!(decimal_value('\u{0669}'), Some(9));
        assert_eq!(decimal_value('a'), None);
    }
}
