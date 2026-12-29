use car_machine::domain::usage::{self, UsageAnswer, UsageDecision, UsageError, UsageReading};
use car_machine::json::{Options, Value, from_str, to_string};
use car_machine::lax::{Fault, FaultKind};

fn compact(value: &Value) -> String {
    to_string(value, &Options::wire().separators(",", ":")).unwrap()
}

const UNAVAILABLE: &str = r#"{"available":null,"reset_at":null,"limit_type":"unknown","reason":"usage_probe_unavailable"}"#;
const UNKNOWN: &str = r#"{"available":null,"reset_at":null,"limit_type":"unknown","reason":"usage_snapshot_unknown"}"#;
const ROW: &str =
    r#"{"bucket":"codex","window":"primary","used_percent":20,"window_minutes":300,"reset_at":1}"#;
const OPEN: &str = r#"{"available":true,"reset_at":null,"limit_type":"exposed_windows","reason":"exposed_windows_available_specific_model_bucket_not_guaranteed","windows":[ROW]}"#;

#[test]
fn both_conversions_keep_the_first_fault_or_the_original_bad_input() {
    let huge = ROW.replace(":20,", &format!(":{},", "9".repeat(400)));
    for (rows, overflow) in [
        (huge.clone(), true),
        (huge.replace("300", "false"), true),
        (format!("{ROW},{huge}"), true),
        (format!("null,{huge}"), false),
        (huge.replace("codex", "bad"), false),
        (huge.replace("reset_at", "other"), false),
    ] {
        let answer = from_str(&OPEN.replace("ROW", &rows)).unwrap();
        let reading = from_str(&format!(r#"{{"read_at":1.5,"windows":[{rows}]}}"#)).unwrap();
        let expected = if overflow {
            Err("OverflowError")
        } else {
            Ok(None)
        };
        assert_eq!(usage::windows_of(&answer), expected);
        assert_eq!(usage::windows_of(&reading), expected);
        for (source, error) in [
            (&answer, UsageAnswer::try_from(&answer).unwrap_err()),
            (&reading, UsageReading::try_from(&reading).unwrap_err()),
        ] {
            if overflow {
                assert_eq!(
                    error,
                    UsageError::Fault(Fault::new(FaultKind::NumberOverflow, ""))
                );
            } else {
                assert_eq!(error, UsageError::Malformed(source));
            }
        }
    }
}

#[test]
fn unavailable_is_distinct_from_an_unknown_snapshot() {
    for input in [UNKNOWN, UNAVAILABLE] {
        let source = from_str(input).unwrap();
        let answer = UsageAnswer::try_from(&source).unwrap();
        assert_eq!(compact(answer.as_value()), input);
        assert!(answer.windows().is_none());
        assert_eq!(
            matches!(answer.decision(), UsageDecision::Unknown),
            input == UNKNOWN
        );
        assert_eq!(
            matches!(answer.decision(), UsageDecision::ProbeUnavailable),
            input == UNAVAILABLE
        );
    }
    for invalid in [
        UNAVAILABLE.replace('}', r#","windows":[]}"#),
        UNAVAILABLE.replace("unknown", "unattributed"),
        UNAVAILABLE.replace("null", "false"),
    ] {
        let source = from_str(&invalid).unwrap();
        assert!(UsageAnswer::try_from(&source).is_err());
    }
}

#[test]
fn meter_and_file_keep_the_original_number_but_apply_different_time_rules() {
    use car_machine::domain::record::NumberRef;
    for (time, heartbeat, status) in [
        ("201", false, true),
        ("201.5", true, true),
        ("0", false, true),
        ("-0.0", true, true),
        ("-1.0", true, false),
        ("-1", false, false),
        ("253402300799", false, true),
        ("253402300799.5", true, false),
        ("18446744073709551616", false, false),
    ] {
        let input = format!(r#"{{"read_at":{time},"windows":[{ROW}]}}"#);
        let source = from_str(&input).unwrap();
        let added = from_str(&format!(r#"{{"meter":{input}}}"#)).unwrap();
        let selected = usage::newest_made(&Value::Null, &added).unwrap().unwrap();
        assert_eq!(compact(&selected), input);
        let meter = UsageReading::meter(&selected).unwrap();
        assert_eq!(compact(meter.as_value()), input);
        match (meter.read_at(), from_str(time).unwrap()) {
            (NumberRef::Int(n), Value::Int(ref expected)) => assert_eq!(n, expected),
            (NumberRef::Float(x), Value::Float(expected)) => {
                assert_eq!(x.to_bits(), expected.to_bits())
            }
            pair => panic!("{pair:?}"),
        }
        let beat = UsageReading::try_from(&source);
        assert_eq!(beat.is_ok(), heartbeat, "{time}");
        if let Ok(read) = beat {
            assert_eq!(compact(read.as_value()), input);
        }
        let file = UsageReading::status(&source);
        assert_eq!(file.is_ok(), status, "{time}");
        if let Ok(read) = file {
            assert_eq!(compact(read.as_value()), input);
        }
    }
    let reversed = format!(r#"{{"windows":[{ROW}],"read_at":1.0}}"#);
    let source = from_str(&reversed).unwrap();
    assert_eq!(
        compact(UsageReading::try_from(&source).unwrap().as_value()),
        reversed
    );
    assert_eq!(
        compact(UsageReading::meter(&source).unwrap().as_value()),
        reversed
    );
    assert_eq!(
        UsageReading::status(&source).unwrap_err(),
        UsageError::Malformed(&source)
    );
}

#[test]
fn time_checks_precede_windows_in_the_finished_readings() {
    let huge = "9".repeat(400);
    let row = ROW.replace(":20,", &format!(":{huge},"));
    let source = from_str(&format!(r#"{{"read_at":false,"windows":[{row}]}}"#)).unwrap();
    for error in [
        UsageReading::try_from(&source).unwrap_err(),
        UsageReading::meter(&source).unwrap_err(),
        UsageReading::status(&source).unwrap_err(),
    ] {
        assert_eq!(error, UsageError::Malformed(&source));
    }
    let source = from_str(&format!(r#"{{"read_at":{huge},"windows":[{ROW}]}}"#)).unwrap();
    assert_eq!(
        UsageReading::status(&source).unwrap_err(),
        UsageError::Fault(Fault::new(FaultKind::NumberOverflow, ""))
    );
    assert!(UsageReading::meter(&source).is_ok());
    let infinite = from_str(&format!(r#"{{"read_at":1e999,"windows":[{ROW}]}}"#)).unwrap();
    assert!(UsageReading::meter(&infinite).is_ok());
    assert!(UsageReading::status(&infinite).is_err());
    assert!(UsageReading::try_from(&infinite).is_err());
}

#[test]
fn owned_replies_lend_the_original_until_each_consumer_decides() {
    use usage::{LastUsage, UsageReply, UsageRequests};
    let open = OPEN.replace("ROW", ROW);
    let odd = format!(r#"{{"windows":[{ROW}],"unexpected":false,"available":null}}"#);
    for input in [&open[..], UNKNOWN, UNAVAILABLE, &odd, "null", "[]"] {
        let reply = UsageReply(from_str(input).unwrap());
        let expected = usage::windows_of(&reply.0)
            .unwrap()
            .map(|windows| LastUsage { at: -1.5, windows });
        assert_eq!(reply.last_usage(-1.5).unwrap(), expected);
        if matches!(input, UNKNOWN | UNAVAILABLE) || input == open {
            let answer = reply.answer().unwrap();
            assert!(std::ptr::eq(answer.as_value(), &reply.0));
            assert_eq!(compact(answer.as_value()), input);
        } else {
            let UsageError::Malformed(source) = reply.answer().unwrap_err() else {
                panic!("wrong failure")
            };
            assert!(std::ptr::eq(source, &reply.0));
            assert_eq!(compact(source), input);
        }
        assert_eq!(compact(&reply.0), input);
    }
    let requests = r#"{"z":null,"first":false,"a":{"when":-0.0}}"#;
    let owned = UsageRequests(from_str(requests).unwrap().into_object().unwrap());
    assert_eq!(compact(&Value::Object(owned.0)), requests);
    assert!(UsageRequests::default().0.is_empty());
}

#[test]
fn the_cached_windows_can_outlive_the_reply() {
    let raw = OPEN.replace("ROW", ROW);
    let last = usage::UsageReply(from_str(&raw).unwrap())
        .last_usage(1.25)
        .unwrap()
        .unwrap();
    assert_eq!(last.at, 1.25);
    assert_eq!(compact(&Value::Array(last.windows)), format!("[{ROW}]"));
    let huge = raw.replace(":20,", &format!(":{},", "9".repeat(400)));
    let reply = usage::UsageReply(from_str(&huge).unwrap());
    let fault = Fault::new(FaultKind::NumberOverflow, "");
    assert_eq!(reply.last_usage(1.25), Err(fault.clone()));
    assert_eq!(reply.answer().unwrap_err(), UsageError::Fault(fault));
    assert_eq!(compact(&reply.0), huge);
}
