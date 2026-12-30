//! The exact texts of durations, shares and direction marks, and the word of each refusal, written down from the code of
//! v0.6.30: every surface shows them, and a reading Codex sent in an odd shape must be refused where it was.

use car_machine::compat::loads;
use car_machine::json::Value;
use car_machine::lax::FaultKind;
use car_words::words::{countdown, left, share, usage_line};
use car_words::{l10n, words};

fn hold(title: &str, now: &[String], then: &str) {
    let now: Vec<String> = now.iter().map(|line| format!("{line};")).collect();
    let then: Vec<&str> = then.lines().collect();
    assert!(now == then, "{title}:\n{}\n", now.join("\n"));
}

fn said<T: ToString>(answer: Result<T, FaultKind>) -> String {
    answer.map_or_else(|why| why.class().to_owned(), |each| each.to_string())
}

const VALUES: &[&str] = &[
    "null",
    "true",
    "false",
    "0",
    "-1",
    "45",
    "3599",
    "3600",
    "123456789012345678901234567890",
    "-0.0",
    "0.9",
    "99.6",
    "-0.5",
    "1e30",
    "5e-324",
    "NaN",
    "Infinity",
    "-Infinity",
    r#""""#,
    r#"" 1_000 ""#,
    r#""-7""#,
    r#""\u0661\u0662""#,
    r#""7\u001e""#,
    r#""\ud800""#,
    r#""x""#,
    "[]",
    "[1]",
    "{}",
];

#[test]
fn a_duration_and_a_share_read_as_before() {
    let now: Vec<String> = VALUES
        .iter()
        .map(|text| {
            let value = loads(text).unwrap();
            let window = loads(&format!(r#"{{"used_percent":{text}}}"#)).unwrap();
            format!(
                "{text} | {} | {} | {}",
                said(countdown(&value)),
                said(share(&window)),
                said(left(&window))
            )
        })
        .collect();
    hold("durations", &now, DURATIONS);
}

#[test]
fn a_reading_is_said_or_refused_as_before() {
    let say = |key: &str, fields: &[(&str, String)]| {
        let fields: Vec<String> = fields
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect();
        format!("{key}({})", fields.join(","))
    };
    let local = |at: f64| -> words::Tm { (2026, 12, 31, at as i64, 5) };
    let now: Vec<String> = [
        "null", "[]", "{}", r#"{"windows":[],"read_at":1}"#, r#"{"windows":1,"read_at":1}"#,
        r#"{"windows":[1],"read_at":1}"#, r#"{"windows":[{}],"read_at":"x"}"#,
        r#"{"windows":[{}],"read_at":NaN}"#, r#"{"windows":[{}],"read_at":-Infinity}"#,
        r#"{"windows":[{}],"read_at":1}"#,
        r#"{"windows":[{"window_minutes":300,"used_percent":12.5,"reset_at":9},{"window_minutes":10080}],"read_at":7}"#,
        r#"{"windows":[{"window_minutes":10080,"used_percent":"7"}],"read_at":7}"#,
        r#"{"windows":[{"window_minutes":61,"reset_at":"9"}],"read_at":7}"#,
    ]
    .iter()
    .map(|text| {
        let line = usage_line(&loads(text).unwrap(), &say, &Value::from(10), &local, &|time| format!("<{time}>"));
        format!("{text} | {}", line.map_or_else(|why| why.class().to_owned(), |each| each.unwrap_or("-".into())))
    })
    .collect();
    hold("readings", &now, READINGS);
}

#[test]
fn a_run_keeps_its_direction_marks() {
    let now: Vec<String> = [
        "null",
        "true",
        "7",
        "-0.0",
        "1e16",
        r#""""#,
        r#""abc""#,
        r#""\u05d0b""#,
        r#""12 \u0627""#,
        r#""\ud800""#,
        "[1]",
    ]
    .iter()
    .map(|text| {
        let value = loads(text).unwrap();
        format!(
            "{text} | {:?} | {} | {}",
            l10n::first_strong(&value),
            l10n::embedded(&value, "ar").escape_default(),
            l10n::embedded(&value, "en").escape_default()
        )
    })
    .collect();
    hold("runs", &now, RUNS);
}

const DURATIONS: &str = r##"null | TypeError | 0 | 100;
true | 1s | 1 | 99;
false | 0s | 0 | 100;
0 | 0s | 0 | 100;
-1 | 0s | -1 | 100;
45 | 45s | 45 | 55;
3599 | 59:59 | 100 | 0;
3600 | 1:00:00 | 100 | 0;
123456789012345678901234567890 | 34293552503429355250342935:31:30 | 100 | 0;
-0.0 | 0s | 0 | 100;
0.9 | 0s | 0 | 100;
99.6 | 1:39 | 99 | 1;
-0.5 | 0s | -1 | 100;
1e30 | 277777777777777783301284677:24:16 | 100 | 0;
5e-324 | 0s | 0 | 100;
NaN | ValueError | ValueError | ValueError;
Infinity | OverflowError | 100 | 0;
-Infinity | OverflowError | ValueError | ValueError;
"" | ValueError | 0 | 100;
" 1_000 " | 16:40 | TypeError | TypeError;
"-7" | 0s | TypeError | TypeError;
"\u0661\u0662" | 12s | TypeError | TypeError;
"7\u001e" | ValueError | TypeError | TypeError;
"\ud800" | ValueError | TypeError | TypeError;
"x" | ValueError | TypeError | TypeError;
[] | TypeError | 0 | 100;
[1] | TypeError | TypeError | TypeError;
{} | TypeError | 0 | 100;"##;
const READINGS: &str = r##"null | -;
[] | -;
{} | -;
{"windows":[],"read_at":1} | -;
{"windows":1,"read_at":1} | TypeError;
{"windows":[1],"read_at":1} | AttributeError;
{"windows":[{}],"read_at":"x"} | TypeError;
{"windows":[{}],"read_at":NaN} | ValueError;
{"windows":[{}],"read_at":-Infinity} | OverflowError;
{"windows":[{}],"read_at":1} | usage.line(age=time.ago(time=time.seconds(n=9)),windows=usage.window(window=usage.limit(),percent=100));
{"windows":[{"window_minutes":300,"used_percent":12.5,"reset_at":9},{"window_minutes":10080}],"read_at":7} | usage.line(age=time.just_now(),windows=usage.window_resets(window=usage.hours(n=5),percent=88,time=<09:05>) · usage.window(window=usage.weekly(),percent=100));
{"windows":[{"window_minutes":10080,"used_percent":"7"}],"read_at":7} | TypeError;
{"windows":[{"window_minutes":61,"reset_at":"9"}],"read_at":7} | TypeError;"##;
const RUNS: &str = r##"null | Some('L') | \u{202a}None\u{202c} | None;
true | Some('L') | \u{202a}True\u{202c} | True;
7 | None | \u{202a}7\u{202c} | 7;
-0.0 | None | \u{202a}-0.0\u{202c} | -0.0;
1e16 | Some('L') | \u{202a}1e+16\u{202c} | 1e+16;
"" | None |  | ;
"abc" | Some('L') | \u{202a}abc\u{202c} | abc;
"\u05d0b" | Some('R') | \u{202b}\u{5d0}b\u{202c} | \u{5d0}b;
"12 \u0627" | Some('R') | \u{202b}12 \u{627}\u{202c} | 12 \u{627};
"\ud800" | None | \u{202a}\u{fffd}\u{fffd}\u{fffd}\u{202c} | \u{fffd}\u{fffd}\u{fffd};
[1] | None |  | ;"##;
