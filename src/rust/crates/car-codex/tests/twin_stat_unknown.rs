//! Rust twin of tests/test_source.py LocalSourceTests `test_a_deleted_file_is_nothing_to_project_and_one_that_cannot_
//! be_stated_is_unknown` (docs/rust/LEDGER-DIFFS-REVIEW.md D1), which the core proxy cannot carry: it patches `Path.stat` to
//! raise PermissionError for the rollout, and car-codex states the file with std::fs, which no patch reaches. Nor can a
//! file on this PC stand in: std's `metadata` opens with no access asked (an ACL that denies reading the attributes
//! does not stop it) and lists the folder on a sharing violation, and car-codex has no seam before it. Held here on
//! car-codex's own source, as twin_null_never_told.rs holds P14: in `activity` the rollout's metadata that is not
//! there skips the conversation (FileNotFoundError: nothing Codex could still be projecting), and any other failure
//! answers unknown for all three (the reference's `except (OSError, ValueError): return unknown`, codex/history.py
//! 668-675) - never history True, never a skip.

fn source() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/source/turns.rs");
    std::fs::read_to_string(&path).expect("car-codex's source.rs")
}

#[test]
fn a_rollout_that_cannot_be_stated_is_unknown_and_one_not_there_is_skipped() {
    let text = source();
    let activity = &text[text.find("    pub fn activity(").expect("activity")..];
    let activity = &activity[..activity
        .find(
            "
    }
",
        )
        .expect("activity's end")];
    assert_eq!(
        activity.matches("std::fs::metadata(&path)").count(),
        1,
        "activity states the rollout once"
    );
    let at = activity
        .find("let facts = match std::fs::metadata(&path) {")
        .expect("the rollout stated");
    let arms = &activity[at..];
    let arms = &arms[..arms.find("};").expect("the match's end")];
    let gone = arms
        .find("Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,")
        .unwrap_or_else(|| panic!("a rollout not there is skipped: {arms}"));
    let other = arms
        .find("Err(_) => return Ok(unknown()),")
        .unwrap_or_else(|| panic!("any other failure is unknown: {arms}"));
    assert!(gone < other, "NotFound is decided first: {arms}");
    assert_eq!(arms.matches("Err(").count(), 2, "no third answer: {arms}");
    // And `unknown` is None for all three, as the reference's.
    assert!(
        text.contains("let unknown = || result(Value::Null, Value::Null, Value::Null);"),
        "unknown answers None for history, running and queued"
    );
}
