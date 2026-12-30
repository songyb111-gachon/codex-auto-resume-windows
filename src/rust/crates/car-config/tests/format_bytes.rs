//! The exact lines of the log, written down from the code of v0.6.30: Diagnostics and the report read them back.

use car_config::logbook::{Clock, Logbook, format_local, render, skipped, tail};
use car_machine::compat::loads;
use car_machine::lax::FaultKind;

struct Tokyo;
impl Clock for Tokyo {
    fn now(&self) -> f64 {
        1_700_000_000.5
    }
    fn utc_offset(&self, _: i64) -> Option<i32> {
        Some(9 * 3600)
    }
}

fn hold(title: &str, now: &[String], then: &str) {
    let now: Vec<String> = now.iter().map(|line| format!("{line};")).collect();
    let then: Vec<&str> = then.lines().collect();
    assert!(now == then, "{title}:\n{}\n", now.join("\n"));
}

const THREAD: &str = r#""01890000-0000-7000-8000-000000000001""#;

const VALUES: &[&str] = &[
    "null",
    "true",
    "0",
    "-1",
    "1700000000",
    "123456789012345678901234567890",
    "-0.0",
    "1.9999999",
    "1e30",
    "5e-324",
    "NaN",
    "Infinity",
    r#""""#,
    r#""1700000000""#,
    r#""abc123""#,
    r#""usage_limit""#,
    r#""waiting_for_reset""#,
    r#""a\r\nb""#,
    r#""\u00e9""#,
    r#""\ud800""#,
    "[]",
    "{}",
];

#[test]
fn a_line_is_rendered_as_before() {
    let thread = loads(THREAD).unwrap();
    let null = loads("null").unwrap();
    let mut now = Vec::new();
    for text in VALUES {
        let value = loads(text).unwrap();
        let shown = |answer: Result<String, FaultKind>| {
            answer.map_or_else(
                |why| why.class().to_owned(),
                |line| line.escape_default().to_string(),
            )
        };
        now.push(format!("{text} time | {}", format_local(&value, &Tokyo)));
        now.push(format!(
            "{text} code | {}",
            shown(render(&thread, &value, &null, &null, &Tokyo))
        ));
        let submitted = loads(r#""submitted""#).unwrap();
        now.push(format!(
            "{text} why | {}",
            shown(render(&value, &submitted, &value, &value, &Tokyo))
        ));
        now.push(format!(
            "{text} skip | {}",
            shown(skipped(&value, &thread, &value, &value))
        ));
    }
    hold("lines", &now, LINES);
}

#[test]
fn the_file_holds_the_bytes_it_held_and_is_read_back() {
    let folder = std::env::temp_dir().join(format!("car-config-bytes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("auto-resume.log");
    let mut log = Logbook::open(&path.to_string_lossy(), "", &[]);
    let thread = loads(THREAD).unwrap();
    for (code, detail) in [
        (
            r#""skipped""#,
            format!(r#"[{THREAD},"subagent","sub agent"]"#),
        ),
        (
            r#""skipped""#,
            format!(r#"[{THREAD},"subagent","sub agent"]"#),
        ),
        (r#""\uac00""#, "7".to_owned()),
        ("false", "NaN".to_owned()),
    ] {
        log.log(
            &thread,
            &loads(code).unwrap(),
            &loads(&detail).unwrap(),
            &Tokyo,
        )
        .unwrap();
    }
    assert_eq!(
        log.log(
            &thread,
            &loads("[]").unwrap(),
            &loads("null").unwrap(),
            &Tokyo
        ),
        Err(FaultKind::WrongKind)
    );
    drop(log);
    hold(
        "file",
        &[String::from_utf8(std::fs::read(&path).unwrap())
            .unwrap()
            .escape_default()
            .to_string()],
        FILE,
    );
    for (bytes, lines) in [
        (&b""[..], vec![]),
        (b"\xEF\xBB\xBFa\r\nb\rc\n", vec!["\u{feff}a", "b", "c"]),
        (b"\xff\n\n", vec!["\u{fffd}", ""]),
    ] {
        std::fs::write(&path, bytes).unwrap();
        assert_eq!(tail(&path, 9), lines);
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

const LINES: &str = r##"null time | unknown-time;
null code | thread 01890000-0000-7000-8000-000000000001: None;
null why | submitted;
null skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (unknown_conversation): Codex knows no conversation by its id;
true time | 1970-01-01 09:00:01 +09:00;
true code | thread 01890000-0000-7000-8000-000000000001: True;
true why | submitted (unspecified);
true skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (other): unspecified;
0 time | 1970-01-01 09:00:00 +09:00;
0 code | thread 01890000-0000-7000-8000-000000000001: 0;
0 why | submitted;
0 skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (other): unspecified;
-1 time | unknown-time;
-1 code | thread 01890000-0000-7000-8000-000000000001: -1;
-1 why | submitted (unspecified);
-1 skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (other): unspecified;
1700000000 time | 2023-11-15 07:13:20 +09:00;
1700000000 code | thread 01890000-0000-7000-8000-000000000001: 1700000000;
1700000000 why | submitted (unspecified);
1700000000 skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (other): unspecified;
123456789012345678901234567890 time | unknown-time;
123456789012345678901234567890 code | thread 01890000-0000-7000-8000-000000000001: 123456789012345678901234567890;
123456789012345678901234567890 why | submitted (unspecified);
123456789012345678901234567890 skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (other): unspecified;
-0.0 time | 1970-01-01 09:00:00 +09:00;
-0.0 code | thread 01890000-0000-7000-8000-000000000001: -0.0;
-0.0 why | submitted;
-0.0 skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (other): unspecified;
1.9999999 time | 1970-01-01 09:00:02 +09:00;
1.9999999 code | thread 01890000-0000-7000-8000-000000000001: 1.9999999;
1.9999999 why | submitted (unspecified);
1.9999999 skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (other): unspecified;
1e30 time | unknown-time;
1e30 code | thread 01890000-0000-7000-8000-000000000001: 1e+30;
1e30 why | submitted (unspecified);
1e30 skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (other): unspecified;
5e-324 time | 1970-01-01 09:00:00 +09:00;
5e-324 code | thread 01890000-0000-7000-8000-000000000001: 5e-324;
5e-324 why | submitted (unspecified);
5e-324 skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (other): unspecified;
NaN time | unknown-time;
NaN code | thread 01890000-0000-7000-8000-000000000001: nan;
NaN why | submitted (unspecified);
NaN skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (other): unspecified;
Infinity time | unknown-time;
Infinity code | thread 01890000-0000-7000-8000-000000000001: inf;
Infinity why | submitted (unspecified);
Infinity skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (other): unspecified;
"" time | unknown-time;
"" code | thread 01890000-0000-7000-8000-000000000001: ;
"" why | submitted;
"" skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (other): unspecified;
"1700000000" time | 2023-11-15 07:13:20 +09:00;
"1700000000" code | thread 01890000-0000-7000-8000-000000000001: 1700000000;
"1700000000" why | submitted (1700000000);
"1700000000" skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (other: 1700000000): unspecified;
"abc123" time | unknown-time;
"abc123" code | thread 01890000-0000-7000-8000-000000000001: abc123;
"abc123" why | submitted (abc123);
"abc123" skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (other: abc123): unspecified;
"usage_limit" time | unknown-time;
"usage_limit" code | thread 01890000-0000-7000-8000-000000000001: usage_limit;
"usage_limit" why | submitted (usage_limit);
"usage_limit" skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (other: usage_limit): unspecified;
"waiting_for_reset" time | unknown-time;
"waiting_for_reset" code | thread 01890000-0000-7000-8000-000000000001: waiting_for_reset;
"waiting_for_reset" why | submitted (waiting_for_reset);
"waiting_for_reset" skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (other: waiting_for_reset): unspecified;
"a\r\nb" time | unknown-time;
"a\r\nb" code | thread 01890000-0000-7000-8000-000000000001: a\r\nthread 01890000-0000-7000-8000-000000000001: b;
"a\r\nb" why | submitted (unspecified);
"a\r\nb" skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (other): unspecified;
"\u00e9" time | unknown-time;
"\u00e9" code | thread 01890000-0000-7000-8000-000000000001: \u{e9};
"\u00e9" why | submitted (unspecified);
"\u00e9" skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (other): unspecified;
"\ud800" time | unknown-time;
"\ud800" code | thread 01890000-0000-7000-8000-000000000001: \u{fffd}\u{fffd}\u{fffd};
"\ud800" why | submitted (unspecified);
"\ud800" skip | failed turn 01890000-0000-7000-8000-000000000001 not taken up (other): unspecified;
[] time | unknown-time;
[] code | TypeError;
[] why | TypeError;
[] skip | TypeError;
{} time | unknown-time;
{} code | TypeError;
{} why | TypeError;
{} skip | TypeError;"##;
const FILE: &str = r##"[2023-11-15 07:13:20] thread 01890000-0000-7000-8000-000000000001: skipped\r\n[2023-11-15 07:13:20] thread 01890000-0000-7000-8000-000000000001: skipped\r\n[2023-11-15 07:13:20] thread 01890000-0000-7000-8000-000000000001: \u{ac00}\r\n[2023-11-15 07:13:20] thread 01890000-0000-7000-8000-000000000001: False\r\n;"##;

#[test]
fn an_id_that_is_none_is_not_written_into_the_line() {
    let null = loads("null").unwrap();
    for text in VALUES {
        let id = loads(text).unwrap();
        assert_eq!(
            skipped(&id, &id, &null, &null).as_deref(),
            Ok(
                "failed turn ? not taken up (unknown_conversation): Codex knows no conversation by its id"
            ),
            "{text}"
        );
    }
}
