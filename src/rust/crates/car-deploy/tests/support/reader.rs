use super::*;

#[test]
fn each_version_has_the_schema_its_own_store_reads() {
    for (version, form) in [
        ("0.5.2", 2),
        ("0.5.7", 2),
        ("0.6.0", 3),
        ("0.6.10", 3),
        ("0.6.11-alpha", 3),
        ("0.6.11-alpha.2", 3),
        ("0.6.11-beta", 4),
        ("0.6.14", 4),
        ("0.6.15-beta", 5),
        ("0.6.15", 4),
        ("0.6.16-alpha", 4),
        ("0.6.16-beta", 5),
        ("0.6.16", 5),
        ("0.6.20-beta.3", 5),
        ("0.6.26", 5),
    ] {
        assert!(matches!(schema(version), Ok(f) if f == form), "{version}");
    }
    for version in ["", "0.6", "0.6.10-dev", "v0.6.10"] {
        assert!(schema(version).is_err(), "{version}");
    }
    assert!(!reads_settings("0.6.16") && reads_settings("0.6.17") && reads_settings("0.6.26"));
}

/// Exactly one line that says what was done, in its own words.
#[test]
fn a_conversion_is_believed_by_its_one_line() {
    for (lines, done) in [
        (&["downgrade: converted 007 1 2 3 1"][..], true),
        (&["downgrade: nothing"], true),
        (&["    downgrade: converted 1 0 0 0 0"], true),
        (&["downgrade: watcher-running"], false),
        (&["downgrade: failed"], false),
        (&["downgrade: converted 1 0 0 0 2"], false),
        (&["downgrade: converted 1 0 0 0"], false),
        (&["downgrade: nothing", "downgrade: nothing"], false),
        (&[], false),
        (&["state rewritten as schema 3"], false),
        (&["Downgrade: nothing"], false),
    ] {
        let mut said = Conversion::default();
        for text in lines {
            said.emit(Event::Line(crate::output::Line {
                stream: crate::output::Stream::Out,
                text: (*text).to_owned(),
            }))
            .unwrap();
        }
        assert_eq!(said.success(), done, "{lines:?}");
    }
}
