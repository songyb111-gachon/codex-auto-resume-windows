//! "Start the 5-hour window early" across a watcher restart in the middle of a weekly wait (the maintainer's PC, 2026-12-19).
//!
//! A reset seen under a full weekly window is held open until a window's length past that weekly reset - in the watcher's
//! memory alone. A watcher started again in those days reads usage anew, and where that first look failed (2026-12-18
//! 14:24:27, a PC just started: `anchor.skip_unreadable`) the span counted from the old reset was over at once: the chain
//! ended and nothing started when the weekly limit reset. The earlier process had stamped its next look; now a failed
//! first look takes the wait up from there.
//!
//! Each case is window_anchor's own path (advtime's `an`, the probe `diffs_advtime_anchor_left` runs against the v0.6.26
//! tag) in a scratch home, its usage reads and its request scripted: no process is started, no real home read.
//!
//! Run: `cargo test --locked -p car-adv --test anchor_left_look` (in advanced/rust).

#[path = "../examples/advtime/anchor_ops.rs"]
#[allow(dead_code)]
mod anchor_ops;
#[path = "../examples/advtime/common.rs"]
#[allow(dead_code)]
mod common;
#[path = "../examples/advportfix/gil.rs"]
#[allow(dead_code)]
mod gil;
#[path = "../examples/advtime/wake_ops.rs"]
#[allow(dead_code)]
mod wake_ops;

use car_machine::json::{Map, Value};

const NOW: i64 = 1_800_000_000;
const DAY: i64 = 86_400;
const BROKEN: &str = r#"{"raise": "RuntimeError"}"#;

fn limits(used: f64, reset: i64, week: f64, week_reset: i64) -> String {
    format!(
        r#"{{"rateLimitsByLimitId": {{"codex": {{"primary": {{"usedPercent": {used:.1}, "windowDurationMins": 300, "resetsAt": {reset}}}, "secondary": {{"usedPercent": {week:.1}, "windowDurationMins": 10080, "resetsAt": {week_reset}}}}}}}}}"#
    )
}

/// The window idle at `at`, read twice, then running: what a start reads.
fn starting(at: i64) -> Vec<String> {
    let week = at + 6 * DAY;
    let running = limits(1.0, at + 18_025, 3.0, week);
    vec![
        limits(0.0, at + 18_000, 3.0, week),
        limits(0.0, at + 18_025, 3.0, week),
        running.clone(),
        running,
    ]
}

/// The steps of a look at `at`, its second read, the request and its check.
fn start_at(at: i64) -> String {
    format!(
        r#"["clock", {at}.0], ["tick"], ["run"], ["clock", {second}.0], ["tick"], ["run"], ["tick"], ["run"],
           ["clock", {last}.0], ["tick"], ["run"], ["tick"], ["run"]"#,
        second = at + 25,
        last = at + 50
    )
}

/// A reset seen four days ago, `left` the next look an earlier watcher stamped, `reads` the usage answers in order.
fn case(home: &std::path::Path, left: Option<i64>, reads: &[String], steps: &str) -> Map {
    let printed = r#"{\"type\": \"thread.started\"}\n{\"type\": \"turn.completed\", \"usage\": {\"input_tokens\": 24000, \"cached_input_tokens\": 12000, \"output_tokens\": 5}}"#;
    let left = left.map_or(String::new(), |look| {
        format!(r#", ["stamp", ["window_anchor", "anchor_next_look", {look}], {{}}]"#)
    });
    let text = format!(
        r#"{{"op": "an", "capability": "window_anchor", "now": {NOW}.0, "home": {home},
            "asked": {{"code": 0, "out": "{printed}", "err": ""}},
            "setup": [["stamp", ["window_anchor", "anchor_seen_reset", {seen}], {{}}]{left}],
            "steps": [{steps}],
            "script": {{"call:account/read": [{{"account": {{"type": "chatgpt"}}}}],
                        "call:account/rateLimits/read": [{reads}]}},
            "python": "", "child": "", "armed": ["window_anchor"]}}"#,
        home = car_machine::json::to_string(
            &Value::Str(home.to_string_lossy().as_ref().into()),
            &car_machine::json::Options::new()
        )
        .expect("the home as JSON"),
        seen = NOW - 4 * DAY,
        reads = reads.join(", "),
    );
    match car_machine::compat::loads(&text).expect("the case") {
        Value::Object(map) => map,
        other => panic!("not an object: {other:?}"),
    }
}

/// (how many requests began, the log's lines) of one case.
fn run(name: &str, left: Option<i64>, reads: &[String], steps: &str) -> (usize, Vec<String>) {
    let home = std::env::temp_dir().join(format!("car-v0627-left-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).expect("a scratch home");
    let found = anchor_ops::answer("an", &case(&home, left, reads, steps))
        .expect("an is an op")
        .expect("the case ran");
    let _ = std::fs::remove_dir_all(&home);
    let Value::Object(map) = &found else {
        panic!("not an object: {found:?}")
    };
    let Some(Value::Array(log)) = map.get("log") else {
        panic!("no log: {found:?}")
    };
    let mut began = 0;
    let mut lines = Vec::new();
    for each in log {
        let Value::Array(words) = each else { continue };
        let word = |at: usize| match words.get(at) {
            Some(Value::Str(text)) => text.as_str().unwrap_or(""),
            _ => "",
        };
        match word(0) {
            "begin" => began += 1,
            "log" => lines.push(word(1).to_owned()),
            _ => {}
        }
    }
    (began, lines)
}

const FIRST: &str = r#"["tick"], ["run"]"#;

#[test]
fn a_failed_first_look_takes_up_the_weekly_wait_and_the_window_starts_at_its_reset() {
    let week_reset = NOW + DAY;
    let look = week_reset + 300;
    let mut reads = vec![
        BROKEN.to_owned(),
        limits(0.0, NOW + 18_000, 100.0, week_reset),
    ];
    reads.extend(starting(look));
    let steps = format!(
        r#"{FIRST}, ["clock", {retry}.0], ["tick"], ["run"], {start}"#,
        retry = NOW + 301,
        start = start_at(look)
    );
    let (began, lines) = run("waiting", Some(look), &reads, &steps);
    assert_eq!(
        began, 1,
        "the window starts once the weekly limit has reset: {lines:?}"
    );
    assert!(
        lines[0]
            .contains("could not start the window now (unreadable); trying again every 5 minutes"),
        "{lines:?}"
    );
    assert!(
        lines[1].contains("the weekly limit is reached; looking again"),
        "{lines:?}"
    );
}

#[test]
fn a_watcher_started_after_the_weekly_reset_tries_again_too() {
    let look = NOW - 3_600;
    let mut reads = vec![BROKEN.to_owned()];
    reads.extend(starting(NOW + 301));
    let steps = format!("{FIRST}, {}", start_at(NOW + 301));
    let (began, lines) = run("off", Some(look), &reads, &steps);
    assert_eq!(
        began, 1,
        "the PC was off through the weekly reset: {lines:?}"
    );
}

#[test]
fn a_wait_whose_span_is_over_ends_at_once() {
    let mut reads = vec![BROKEN.to_owned()];
    reads.extend(starting(NOW + 301));
    let steps = format!("{FIRST}, {}", start_at(NOW + 301));
    // Five hours past the weekly reset: `past_weekly`'s own end.
    let (began, lines) = run("over", Some(NOW - 18_000 + 300), &reads, &steps);
    assert_eq!((began, lines.len()), (0, 0), "{lines:?}");
}

#[test]
fn a_reset_seen_long_ago_with_no_wait_left_ends_at_once() {
    let mut reads = vec![BROKEN.to_owned()];
    reads.extend(starting(NOW + 301));
    let steps = format!("{FIRST}, {}", start_at(NOW + 301));
    let (began, lines) = run("none", None, &reads, &steps);
    assert_eq!(
        (began, lines.len()),
        (0, 0),
        "as v0.6.26's own test has it: {lines:?}"
    );
}
