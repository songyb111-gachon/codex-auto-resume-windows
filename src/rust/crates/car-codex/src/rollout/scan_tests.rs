//! Byte boundaries shared by the conversation readers.
use super::*;
use crate::errors::Error;
use std::fs;
use std::io::Write;
use std::os::windows::fs::OpenOptionsExt;

const SNAP: &str = r#"{"type":"event_msg","payload":{"type":"token_count","rate_limits":{"limit_id":"codex","primary":{"used_percent":100,"resets_at":1800000000}}}}"#;
const END: &str = r#"{"type":"event_msg","payload":{"type":"task_complete","turn_id":"t","error":{"codex_error_info":"usage_limit_exceeded"}}}"#;
const START: &str = r#"{"type":"event_msg","payload":{"type":"task_started","turn_id":"0a1b2c3d-0001-7000-8000-00000000000a","turn_attribution":{"turn_trigger":"composer"}}}"#;
const USER: &str = r#"{"type":"event_msg","payload":{"type":"user_message"}}"#;
const TURN: &str = "0a1b2c3d-0001-7000-8000-00000000000a";

struct Scratch(String);
impl Scratch {
    fn new(bytes: impl AsRef<[u8]>) -> Self {
        let path = std::env::temp_dir().join(format!(
            "car-scan-{}",
            car_platform::random::token_hex(8).unwrap()
        ));
        fs::File::create_new(&path)
            .unwrap()
            .write_all(bytes.as_ref())
            .unwrap();
        Self(path.to_str().unwrap().to_owned())
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_file(&self.0) {
            assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
        }
    }
}

fn hints(path: &str, end: usize, known: bool) {
    let expected = if known {
        car_machine::json::from_str(
            r#"{"reset_at":1800000000,"limit_type":"codex:primary","uncertain":false}"#,
        )
        .unwrap()
        .into_object()
        .unwrap()
    } else {
        crate::payload::unknown_reset()
    };
    let at = Value::from(end as i64);
    for read in [reset_scan, failure_scan] {
        assert_eq!(
            &read(path, &at, "t", &Value::from(1700000000)).unwrap(),
            &expected
        );
    }
}

#[test]
fn ordinary_turn_and_unfinished_tail() {
    let text = format!("{START}\r\n{SNAP}\r\n{END}");
    let Scratch(ref p) = Scratch::new(&text);
    hints(p, text.len(), true);
    hints(p, text.len() - 1, false);
    assert_eq!(turn_end(p, "t"), Some(text.len() as u64));
    assert_eq!(
        turn_trigger(p, Some(TURN)).unwrap().as_deref(),
        Some("composer")
    );
    assert_eq!(superseded_in(p, "t", None), NOTHING_LATER);
    for (tail, answer) in [
        ("", LATER_MESSAGE),
        (" \r\n", LATER_MESSAGE),
        ("{", ROLLED_BACK),
        (r#"{"type":"thread_rolled_back"}"#, ROLLED_BACK),
    ] {
        fs::write(p, format!("{text}\r\n{USER}\n{tail}")).unwrap();
        hints(p, text.len(), true);
        assert_eq!(turn_end(p, "t"), Some(text.len() as u64 + 2));
        assert_eq!(superseded_in(p, "t", None), answer);
    }
}

#[test]
fn only_reset_splits_on_lone_cr() {
    let text = format!("{SNAP}\r{END}\r{USER}\r{START}\r");
    let Scratch(ref p) = Scratch::new(&text);
    hints(p, text.len(), true);
    assert_eq!(turn_end(p, "t"), None);
    assert_eq!(turn_trigger(p, None), Ok(None));
    assert_eq!(superseded_in(p, "t", None), NO_ANCHOR);
    let data = b"\r\r\na\n\r\nb\rc\n";
    assert!(split_lines(data).eq([b"".as_slice(), b"", b"a", b"", b"b", b"c"]));
    assert_eq!(split_lines(b"").count(), 0);
}

#[test]
fn short_reads_keep_the_cut_and_leave_the_next_byte() {
    struct Short<'a>(&'a [u8], usize);
    impl Read for Short<'_> {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            let n = self.1.min(out.len());
            self.0.read(&mut out[..n])
        }
    }

    let bytes = b"ab\r\ncd\r\0\xffz\nlast";
    for n in 1..=bytes.len() {
        let mut input = BufReader::with_capacity(n, bytes.as_slice());
        let mut short = BufReader::new(Short(bytes, n));
        for expected in [b"ab\r\n".as_slice(), b"cd\r\0\xff", b"z\n", b"last", b""] {
            assert_eq!(readline(&mut input, 5).unwrap(), expected);
            assert_eq!(readline(&mut short, 5).unwrap(), expected);
        }
    }
}

#[test]
fn broken_bytes_before_and_after_the_anchor() {
    for byte in [0, 0xff] {
        let mut text = format!("{SNAP}\r\n{{\"x\":\"!\"}}\n{END}\n{USER}\n").into_bytes();
        let at = text.iter().position(|b| *b == b'!').unwrap();
        text[at] = byte;
        let Scratch(ref p) = Scratch::new(&text);
        hints(p, text.len(), true);
        assert_eq!(superseded_in(p, "t", None), LATER_MESSAGE);
        text.extend_from_slice(&[b'{', byte, b'}', b'\n']);
        fs::write(p, &text).unwrap();
        assert_eq!(superseded_in(p, "t", None), ROLLED_BACK);
    }
}

#[test]
fn the_item_limit_counts_lf_only_for_the_line_readers() {
    for len in [MAX_ITEM_BYTES - 1, MAX_ITEM_BYTES, MAX_ITEM_BYTES + 1] {
        let pad = |s: &str| " ".repeat(len - s.len());
        let text = format!("{SNAP}\n{END}{}\n{USER}\n{START}{}\n", pad(END), pad(START));
        let Scratch(ref p) = Scratch::new(&text);
        hints(p, text.len(), len <= MAX_ITEM_BYTES);
        let fits = len < MAX_ITEM_BYTES;
        assert_eq!(
            turn_end(p, "t"),
            fits.then_some((SNAP.len() + len + 2) as u64)
        );
        assert_eq!(
            turn_trigger(p, None).unwrap().as_deref(),
            fits.then_some("composer")
        );
        assert_eq!(
            superseded_in(p, "t", None),
            if fits { LATER_MESSAGE } else { NO_ANCHOR }
        );
    }
}

#[test]
fn skip_all_fragments_of_a_long_line_and_count_their_bytes() {
    let padding = " ".repeat(2 * (MAX_ITEM_BYTES + 1));
    let prefix = format!("{padding}{END}\n{padding}{START}\n");
    let text = format!("{prefix}{END}\n{USER}\n{padding}\n");
    let Scratch(ref p) = Scratch::new(&text);
    assert_eq!(
        turn_end(p, "t"),
        Some((prefix.len() + END.len() + 1) as u64)
    );
    assert_eq!(turn_trigger(p, None), Ok(None));
    assert_eq!(superseded_in(p, "t", None), ROLLED_BACK);
    assert_eq!(
        superseded_in(p, "t", Some(text.len() as u64 - 1)),
        TOO_LARGE
    );
}

#[test]
fn reset_discards_just_one_bounded_fragment_at_a_nonzero_start() {
    for (prefix, known) in [
        (String::new(), false),
        ("\n".to_owned(), true),
        (" ".repeat(MAX_ITEM_BYTES + 1), true),
    ] {
        let text = format!("\n{prefix}{SNAP}\n{END}\n");
        let Scratch(ref p) = Scratch::new(text);
        let size = MAX_SCAN_BYTES + 1;
        fs::OpenOptions::new()
            .write(true)
            .open(p)
            .unwrap()
            .set_len(size as u64)
            .unwrap();
        hints(p, size, known);
        hints(p, size - 1, prefix.len() <= MAX_ITEM_BYTES - SNAP.len());
    }
}

#[test]
fn the_last_32_mib_drop_the_entire_first_fragment() {
    let prefix = format!("x{}{END}\n", " ".repeat(MAX_ITEM_BYTES + 1));
    let Scratch(ref p) = Scratch::new(format!("{prefix}{END}\n{START}\n"));
    fs::OpenOptions::new()
        .write(true)
        .open(p)
        .unwrap()
        .set_len(RESCAN_BYTES + 1)
        .unwrap();
    assert_eq!(
        turn_end(p, "t"),
        Some((prefix.len() + END.len() + 1) as u64)
    );
    assert_eq!(
        turn_trigger(p, Some(TURN)).unwrap().as_deref(),
        Some("composer")
    );
    assert_eq!(superseded_in(p, "t", None), TOO_LARGE);
}

#[test]
fn empty_growth_truncation_and_replacement() {
    let Scratch(ref p) = Scratch::new([]);
    hints(p, 0, false);
    hints(p, 1, false);
    assert_eq!(turn_end(p, "t"), None);
    assert_eq!(turn_trigger(p, None), Ok(None));
    assert_eq!(superseded_in(p, "t", None), NO_ANCHOR);
    let text = format!("{START}\n{SNAP}\n{END}\n");
    fs::write(p, &text).unwrap();
    hints(p, text.len(), true);
    assert_eq!(turn_trigger(p, None).unwrap().as_deref(), Some("composer"));
    assert_eq!(
        turn_trigger(p, Some(TURN)).unwrap().as_deref(),
        Some("composer")
    );
    fs::write(p, format!("{START}\n{SNAP}\n{{")).unwrap();
    hints(p, text.len(), false);
    assert_eq!(turn_end(p, "t"), None);
    assert_eq!(
        trigger_within(p, None, text.len() as u64)
            .unwrap()
            .as_deref(),
        Some("composer")
    );
    let other = Scratch::new(START.replace("composer", "manual"));
    fs::rename(&other.0, p).unwrap();
    assert_eq!(
        turn_trigger(p, Some(TURN)).unwrap().as_deref(),
        Some("manual")
    );
    assert_eq!(turn_trigger(p, None).unwrap().as_deref(), Some("manual"));
}

#[test]
fn exclusive_handle_preserves_each_readers_refusal() {
    let text = format!("{SNAP}\n{END}\n");
    let Scratch(ref p) = Scratch::new(&text);
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(p)
        .unwrap();
    hints(p, text.len(), false);
    assert_eq!(turn_end(p, "t"), None);
    assert_eq!(turn_trigger(p, None), Err(Error::Os));
    assert_eq!(session_meta(p), Err(Error::Os));
    assert_eq!(superseded_in(p, "t", None), UNREADABLE);
    drop(held);
    hints(p, text.len(), true);
}
