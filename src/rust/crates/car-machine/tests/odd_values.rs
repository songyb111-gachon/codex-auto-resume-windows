//! record_view covers broad row round trips, lax_types covers standalone decoding, and
//! typed_reads and diffs_store_values.py cover SQLite reads and actual BLOB storage.
//! json_edges and diffs_leaves_{machine,floats}.py cover standalone encodings.

use car_machine::domain::record::Record;
use car_machine::json::{self, Error, Int, Options, Str, Value};
use car_machine::lax::{Lax, Number};
use car_machine::{compat, pybytes, pyval};

#[test]
fn optional_column_and_mapping_lookup_distinguish_presence_from_kind() {
    for (case, input, present, expected) in [
        ("absent", "{}", false, Lax::Typed(None)),
        ("null", r#"{"note":null}"#, true, Lax::Typed(None)),
        (
            "false",
            r#"{"note":false}"#,
            true,
            Lax::Odd(Value::Bool(false)),
        ),
        ("zero", r#"{"note":0}"#, true, Lax::Odd(Value::from(0))),
        (
            "empty text",
            r#"{"note":""}"#,
            true,
            Lax::Typed(Some(Str::lit(""))),
        ),
        (
            "empty list",
            r#"{"note":[]}"#,
            true,
            Lax::Odd(Value::Array(vec![])),
        ),
        (
            "lone surrogate",
            r#"{"note":"\udfff"}"#,
            true,
            Lax::Typed(Some(Str::from_code_points([0xdfff]).unwrap())),
        ),
    ] {
        let raw = compat::loads(input).unwrap();
        let row = Record::from_row(raw.clone().into_object().unwrap());
        assert_eq!(row.to_row().contains_key("note"), present, "{case}");
        assert_eq!(row.text("note"), expected, "{case}");
        assert_eq!(pyval::get(&raw, "note"), Ok(&expected.to_value()), "{case}");
    }
    assert_eq!(pyval::get(&Value::Null, "note"), Err("AttributeError"));
    assert_eq!(
        pyval::get(&Value::Array(vec![]), "note"),
        Err("AttributeError")
    );
}

#[test]
fn record_numbers_retain_kind_bits_and_column_order() {
    let raw = json::from_str(
        r#"{"z":0,"a":-0.0,"wide":18446744073709551616,"tiny":5e-324,"attempt_count":18446744073709551616}"#,
    )
    .unwrap();
    let row = Record::from_row(raw.into_object().unwrap());
    assert_eq!(row.number("z"), Lax::Typed(Number::Int(Int::from(0))));
    for (column, bits) in [("a", 0x8000_0000_0000_0000), ("tiny", 1)] {
        let Lax::Typed(Number::Float(number)) = row.number(column) else {
            panic!("{column} did not decode as a float");
        };
        assert_eq!(number.to_bits(), bits, "{column}");
    }
    let big = Int::parse("18446744073709551616").unwrap();
    assert_eq!(row.number("wide"), Lax::Typed(Number::Int(big.clone())));
    assert_eq!(row.attempts(), Lax::Odd(Value::Int(big)));
    assert_eq!(
        json::to_string(&Value::Object(row.into_row()), &Options::wire()).unwrap(),
        r#"{"z": 0, "a": -0.0, "wide": 18446744073709551616, "tiny": 5e-324, "attempt_count": 18446744073709551616}"#,
    );
}

#[test]
fn blob_cells_keep_their_marker_and_do_not_decode_as_text() {
    for (case, input, bytes, wire) in [
        (
            "empty blob",
            r#"{"\u0000bytes":""}"#,
            Some(vec![]),
            r#"{"\u0000bytes": ""}"#,
        ),
        (
            "mixed hex",
            r#"{"\u0000bytes":"00fF"}"#,
            Some(vec![0, 255]),
            r#"{"\u0000bytes": "00fF"}"#,
        ),
        (
            "odd length",
            r#"{"\u0000bytes":"f"}"#,
            None,
            r#"{"\u0000bytes": "f"}"#,
        ),
        (
            "wrong kind",
            r#"{"\u0000bytes":0}"#,
            None,
            r#"{"\u0000bytes": 0}"#,
        ),
        (
            "extra key",
            r#"{"\u0000bytes":"00","x":null}"#,
            None,
            r#"{"\u0000bytes": "00", "x": null}"#,
        ),
    ] {
        let cell = json::from_str(input).unwrap();
        let row = Record::from_row([(Str::lit("note"), cell)].into_iter().collect());
        assert!(row.text("note").is_odd(), "{case}");
        assert_eq!(pybytes::blob_bytes(row.field("note")), bytes, "{case}");
        assert_eq!(
            json::to_string(row.field("note"), &Options::wire()).unwrap(),
            wire,
            "{case}"
        );
    }
}

#[test]
fn record_encoding_reports_the_first_json_error_before_utf8() {
    let huge = Value::Int(Int::parse(&"9".repeat(4301)).unwrap());
    let surrogate = compat::loads(r#""\ud800""#).unwrap();
    let raw = Record::from_row(
        [
            (Str::lit("surrogate"), surrogate),
            (Str::lit("z"), Value::Float(f64::NEG_INFINITY)),
            (Str::lit("a"), huge),
        ]
        .into_iter()
        .collect(),
    );
    let Lax::Typed(Number::Float(number)) = raw.number("z") else {
        panic!("the record refused its infinity before encoding");
    };
    assert_eq!(number.to_bits(), 0xfff0_0000_0000_0000);
    assert_eq!(
        json::to_string(raw.field("surrogate"), &Options::wire()),
        Err(Error::Surrogate),
    );
    let row = Value::Object(raw.into_row());
    assert_eq!(
        json::to_string(&row, &Options::wire()),
        Err(Error::NotFinite)
    );
    assert_eq!(
        json::to_string(&row, &Options::wire().sort_keys(true)),
        Err(Error::IntTooLong { digits: 4301 }),
    );
}
