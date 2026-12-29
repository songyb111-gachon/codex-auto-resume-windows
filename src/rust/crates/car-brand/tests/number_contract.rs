use car_brand::{BrandError, brighten, number, pyfmt};
use number::NonzeroDivisor;

fn answer(
    value: f64,
    shortest: fn(f64) -> String,
    general: fn(f64) -> String,
    decimal: fn(f64) -> String,
) -> String {
    format!(
        r#"{{"shortest":{:?},"significant":{:?},"integer":{:?}}}"#,
        shortest(value),
        general(value),
        decimal(value)
    )
}

#[test]
fn ordered_number_answers_keep_their_bytes() {
    for (value, expected) in [
        (
            12.5,
            r#"{"shortest":"12.5","significant":"12.5","integer":"12"}"#,
        ),
        (0.0, r#"{"shortest":"0.0","significant":"0","integer":"0"}"#),
        (
            -0.0,
            r#"{"shortest":"-0.0","significant":"-0","integer":"0"}"#,
        ),
        (
            999_999.5,
            r#"{"shortest":"999999.5","significant":"1e+06","integer":"999999"}"#,
        ),
        (
            12_345.25,
            r#"{"shortest":"12345.25","significant":"12345.2","integer":"12345"}"#,
        ),
        (
            5.960464477539063e-08,
            r#"{"shortest":"5.960464477539063e-08","significant":"5.96046e-08","integer":"0"}"#,
        ),
        (
            f64::from_bits(1),
            r#"{"shortest":"5e-324","significant":"4.94066e-324","integer":"0"}"#,
        ),
        (
            f64::from_bits(0xfff8_0000_0000_0001),
            r#"{"shortest":"nan","significant":"nan","integer":"NaN"}"#,
        ),
        (
            f64::INFINITY,
            r#"{"shortest":"inf","significant":"inf","integer":"inf"}"#,
        ),
        (
            f64::NEG_INFINITY,
            r#"{"shortest":"-inf","significant":"-inf","integer":"-inf"}"#,
        ),
    ] {
        let old = answer(value, pyfmt::repr, pyfmt::g, pyfmt::d);
        let typed = answer(
            value,
            number::shortest_decimal,
            number::six_significant_digits,
            number::truncated_decimal,
        );
        assert_eq!(old.as_bytes(), expected.as_bytes(), "{value:?}");
        assert_eq!(typed.as_bytes(), old.as_bytes(), "{value:?}");
    }
}

#[test]
fn integer_conversion_preserves_finite_results_and_distinguishes_nonfinite_inputs() {
    for (value, truncated, floored) in [
        (12.5, 12, 12),
        (-12.5, -12, -13),
        (-0.0, 0, 0),
        (f64::from_bits(1), 0, 0),
        (f64::MAX, i64::MAX, i64::MAX),
        (f64::MIN, i64::MIN, i64::MIN),
    ] {
        assert_eq!(number::truncate_integer(value), Ok(truncated));
        assert_eq!(number::floor_integer(value), Ok(floored));
        assert_eq!(number::floor_integer(value), Ok(pyfmt::floor(value)));
    }
    for (value, expected, class) in [
        (f64::NAN, BrandError::NotANumber, "ValueError"),
        (f64::INFINITY, BrandError::InfiniteInteger, "OverflowError"),
        (
            f64::NEG_INFINITY,
            BrandError::InfiniteInteger,
            "OverflowError",
        ),
    ] {
        assert_eq!(number::truncate_integer(value), Err(expected));
        assert_eq!(number::floor_integer(value), Err(expected));
        assert_eq!(brighten("#010101", value), Err(class));
    }
    assert_eq!(brighten("#010305", 0.5).as_deref(), Ok("#010203"));
    assert_eq!(brighten("invalid", f64::INFINITY), Err("ValueError"));
}

#[test]
fn a_divisor_refuses_both_zeros_and_preserves_its_original_bits() {
    for zero in [0.0, -0.0] {
        assert_eq!(NonzeroDivisor::new(zero), Err(BrandError::ZeroDivisor));
        assert!(pyfmt::rem(1.0, zero).is_nan());
        assert!(pyfmt::floordiv(1.0, zero).is_nan());
    }
    for (divisor, remainder, quotient) in [
        (3.0, 2.0_f64, -1.0_f64),
        (-3.0, -1.0, 0.0),
        (-1.0, -0.0, 1.0),
    ] {
        let typed = NonzeroDivisor::new(divisor).unwrap();
        assert_eq!(typed.remainder_of(-1.0).to_bits(), remainder.to_bits());
        assert_eq!(typed.floor_quotient_of(-1.0).to_bits(), quotient.to_bits());
        assert_eq!(
            typed.remainder_of(-1.0).to_bits(),
            pyfmt::rem(-1.0, divisor).to_bits()
        );
        assert_eq!(
            typed.floor_quotient_of(-1.0).to_bits(),
            pyfmt::floordiv(-1.0, divisor).to_bits()
        );
    }
    for unusual in [
        f64::from_bits(1),
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::from_bits(0xfff8_0000_0000_0001),
    ] {
        assert_eq!(
            NonzeroDivisor::new(unusual).unwrap().get().to_bits(),
            unusual.to_bits()
        );
    }
}
