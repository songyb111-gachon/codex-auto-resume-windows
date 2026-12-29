use super::*;

#[test]
fn previous_notes_and_rollback() {
    let prefix = NOTE.strip_suffix("})").unwrap();
    for (case, write) in [
        (Legacy, NOTE.to_owned()),
        (
            Recent,
            format!(
                r#"{prefix},"all_wait":{{"told":["0123456789abcdef0123456789abcdef"],"success":123.0}}}})"#
            ),
        ),
        (
            Future,
            format!(r#"{prefix},"warning_receipts":["0123456789abcdef"]}})"#),
        ),
    ] {
        assert_eq!(
            observe(case, &[100000., 99999.]),
            format!(
                "{START} {FIRST} previous waits {write} {WAIT} {NEXT} facts failures(13599.0) labels(13599.0) layout waits {WAIT} {STOP} {END}"
            )
        );
    }
}

#[test]
fn three_refusals_then_retry_and_silence() {
    let attempt = format!("{NOTE} {FAILED} {WAIT} {NEXT}");
    assert_eq!(
        observe(Triple, &[100000., 100060., 100120., 100180., 100240.]),
        format!(
            "{START} {FIRST} previous waits {attempt} {MINUTE} {attempt} {LATER} {attempt} facts failures(13780.0) labels(13780.0) layout waits {NOTE} {WAIT} {NEXT} facts failures(13840.0) labels(13840.0) layout waits {WAIT} {STOP} {END}"
        )
    );
}

#[test]
fn both_homes_offer_but_only_the_latest_is_saved() {
    let second = LABEL.replace("sunrise", "sunset");
    let saved = ACCEPTED
        .replace("sunrise", "sunset")
        .replace("5be85a88fc409070", "5be85a88fc409070\",\"b6f3cd08cd1fef77");
    assert_eq!(
        observe(Both, &[100000.]),
        format!(
            "{START} retiring=false other.tick usage detection facts failures(13600.0) labels(13600.0) other.labels(13600.0) layout previous {LABEL} {second} waits other.waits {saved} baseline surface(null) watch? other.watch? wait(true,60.0) {STOP} {END}"
        )
    );
}

#[test]
fn blocking_word_is_logged_once_after_the_write() {
    let blocked = NOTE.replace(
        r#""blocked":null"#,
        r#""blocked":"detection_blocked:history_unreadable""#,
    );
    assert_eq!(
        observe(Blocked, &[100000., 100060., 100120., 100121.]),
        format!(
            "{START} {FIRST} previous waits {NOTE} {WAIT} {NEXT} {MINUTE} {WAIT} {NEXT} {LATER} {blocked} log(self-check: detection_blocked:history_unreadable) {WAIT} {NEXT} layout waits {WAIT} {STOP} {END}"
        )
    );
}

#[test]
fn unreadable_wait_check_carries_the_original_cell() {
    let prefix = NOTE.strip_suffix("})").unwrap();
    let write = format!(r#"{prefix},"all_wait":[false,{{"z":null,"a":-0.0}}]}})"#);
    assert_eq!(
        observe(OddWait, &[100000.]),
        format!(
            "{START} {FIRST} previous waits error(checking due recoveries, Exception: wait unavailable) {write} {WAIT} {STOP} {END}"
        )
    );
}
