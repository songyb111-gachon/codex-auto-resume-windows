//! What a probe does with a failure is decided by its kind now. Each decision takes the failures it always took.

use super::*;

const NAMES: [&str; 14] = [
    "OSError",
    "FileNotFoundError",
    "PermissionError",
    "TimeoutError",
    "TurnsUnavailable",
    "ValueError",
    "UnicodeDecodeError",
    "UnicodeEncodeError",
    "TypeError",
    "KeyError",
    "OverflowError",
    "RecursionError",
    "NotADirectoryError",
    "Exception",
];

#[test]
fn every_name_is_kept_and_taken_where_it_was() {
    let reads = NAMES[..4].iter();
    let looks = NAMES[..3].iter().chain(&NAMES[4..7]);
    let reads: Vec<&str> = reads.copied().collect();
    let looks: Vec<&str> = looks.copied().collect();
    for name in NAMES {
        let raised = ProbeFault::Other(name.into());
        assert_eq!(raised.class(), name);
        assert_eq!(raised.is_read_failure(), reads.contains(&name), "{name}");
        assert_eq!(raised.is_failed_look(), looks.contains(&name), "{name}");
        assert_eq!(raised.is_unread_history(), name == "TurnsUnavailable");
        let told = match name {
            "OSError" | "TimeoutError" | "ValueError" | "TypeError" => name,
            _ => "Exception",
        };
        assert_eq!(session_error(raised), SessionError::Raised(told));
    }
    for other in [
        ProbeFault::Refused,
        ProbeFault::Unavailable("no session was provided"),
    ] {
        assert!(!other.is_failed_look() && !other.is_unread_history());
        assert_eq!(other.is_read_failure(), other == ProbeFault::Refused);
    }
}

#[test]
fn a_failure_names_the_place_that_met_it_and_what_was_said() {
    use crate::codex::turns::Failure;
    let place = |raised: &ProbeFault| {
        let ProbeFault::Other(fault) = raised else {
            panic!("{raised:?}")
        };
        let at = fault.at.clone().unwrap();
        assert!(at.starts_with("measure_fault_tests.rs:"), "{at}");
        fault.diagnostic.message().to_owned()
    };
    let gone = std::io::Error::from(std::io::ErrorKind::NotFound);
    assert_eq!(place(&ProbeFault::io(&gone)), gone.to_string());
    assert_eq!(place(&ProbeFault::of(FaultKind::WrongKind)), "");
    let unread = ProbeFault::from(Failure::Unavailable("no such table".into()));
    assert_eq!(place(&unread), "no such table");
    assert!(unread.is_unread_history());
    assert_eq!(place(&Failure::Raised("ValueError").into()), "");
}

#[test]
fn a_time_out_of_range_keeps_its_name() {
    for (at, name) in [
        (f64::NAN, "ValueError"),
        (f64::INFINITY, "OverflowError"),
        (f64::NEG_INFINITY, "OverflowError"),
        (1e300, "OSError"),
        (-43_201.0, "OSError"),
    ] {
        assert_eq!(iso(at).unwrap_err().class(), name);
    }
}
