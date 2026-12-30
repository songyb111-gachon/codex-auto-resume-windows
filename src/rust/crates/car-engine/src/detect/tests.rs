use super::{UNKNOWN, wanted_kinds};

#[test]
fn a_source_that_cannot_corroborate_is_asked_v0_6_26s_kinds() {
    // At the defaults no needs-you kind is on: the read is `latest_failures(since)`, as v0.6.26's.
    assert!(wanted_kinds(&[], false).is_empty());
    assert_eq!(
        wanted_kinds(&["terminal_auth", "terminal_failure"], false),
        ["terminal_auth", "terminal_failure"]
    );
}

#[test]
fn the_products_reader_is_asked_for_unknown_failures_once() {
    assert_eq!(wanted_kinds(&[], true), [UNKNOWN]);
    assert_eq!(
        wanted_kinds(&["terminal_auth"], true),
        ["terminal_auth", UNKNOWN]
    );
    assert_eq!(wanted_kinds(&[UNKNOWN], true), [UNKNOWN]);
}
