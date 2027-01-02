//! What the readers answer when Codex's rows, files and replies are odd: one field at a time missing, null or of
//! another kind. The expected lines were written by the readers as v0.6.30 shipped them, before their answers had types
//! of their own, so "missing", "null", "malformed" and "refused" stay the four answers they were. A difference writes
//! the new lines beside the system's temporary files and names the first one that moved.
//! Scratch homes of this process alone. Nothing else of the machine is read.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use car_codex::chains::ChainMemory;
use car_codex::source::LocalSource;
use car_codex::{payload, sql, values};
use car_machine::json::{Map, Options, Str, Value, from_str, to_string};

#[path = "odd_answers/compat.rs"]
mod compat;
#[path = "odd_answers/home.rs"]
mod home;
#[path = "odd_answers/layout.rs"]
mod layout;
#[path = "odd_answers/replies.rs"]
mod replies;

const A: &str = "0a1b2c3d-0001-7000-8000-00000000000a";
const B: &str = "0a1b2c3d-0001-7000-8000-00000000000b";
const T: &str = "0a1b2c3d-0001-7000-8000-0000000000c1";
const U: &str = "0a1b2c3d-0001-7000-8000-0000000000c2";
const Q: &str = "0a1b2c3d-0001-7000-8000-0000000000d1";
const CLIENT: &str = "0a1b2c3d-0001-7000-8000-0000000000e1";
const MARKER: &str = "[codex-auto-resume:0123456789abcdef]";

fn json(text: &str) -> Value {
    // As the readers read it, lone surrogates and all.
    car_machine::compat::loads(text).expect(text)
}

fn object(text: &str) -> Map {
    json(text).into_object().expect("an object")
}

fn show(value: &Value) -> String {
    to_string(value, &Options::new()).unwrap_or_else(|_| "(unwritable)".to_owned())
}

fn set(words: &[&str]) -> BTreeSet<String> {
    words.iter().map(|each| (*each).to_owned()).collect()
}

/// What stands in the place of one field, named as the expected lines name it. `None` leaves the field out.
fn odd() -> Vec<(&'static str, Option<Value>)> {
    let mut found = vec![("missing", None)];
    for text in [
        "null",
        "true",
        "0",
        "-1",
        "5",
        "5.5",
        "1790000000",
        "1790000000.5",
        "4102444801",
        "99999999999999999999",
        "\"\"",
        "\"failed\"",
        "\"inProgress\"",
        "\"paused\"",
        "\"usage_limit\"",
        "\"\\ud800\"",
        "\"0a1b2c3d-0001-7000-8000-0000000000c9\"",
        "[]",
        "{}",
        "[1]",
        "{\"type\":\"text\"}",
    ] {
        found.push((text, Some(json(text))));
    }
    let huge: &'static str = Box::leak(format!("1{}", "0".repeat(400)).into_boxed_str());
    found.push(("10**400", Some(json(huge))));
    found.push(("blob", Some(car_machine::pybytes::blob(b"failed"))));
    found
}

/// `base` with `key` as `value` stands, in its place where it is there.
fn with(base: &Map, key: &str, value: &Option<Value>) -> Map {
    let mut row = base.clone();
    match value {
        Some(value) => {
            row.insert(Str::from(key), value.clone());
        }
        None => {
            row.shift_remove(key);
        }
    }
    row
}

fn maybe(found: Result<Option<Map>, &'static str>) -> String {
    match found {
        Ok(Some(map)) => show(&Value::Object(map)),
        Ok(None) => "none".to_owned(),
        Err(class) => format!("!{class}"),
    }
}

fn plain(found: Result<Map, &'static str>) -> String {
    maybe(found.map(Some))
}

/// The lines of one part held to the file of its name.
fn held(name: &str, lines: &[String]) {
    let kept = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/odd_answers")
        .join(format!("{name}.txt"));
    let expected = std::fs::read_to_string(&kept).unwrap_or_default();
    let expected: Vec<&str> = expected.lines().collect();
    if expected == lines.iter().map(String::as_str).collect::<Vec<_>>() {
        return;
    }
    let made = std::env::temp_dir().join(format!("car-odd-answers-{name}.txt"));
    std::fs::write(&made, lines.join("\n") + "\n").expect("the lines made now");
    let at = (0..lines.len().max(expected.len()))
        .find(|at| expected.get(*at).copied() != lines.get(*at).map(String::as_str))
        .unwrap_or(0);
    panic!(
        "{name}: line {} differs\nexpected {:?}\nfound    {:?}\nall of them are in {}",
        at + 1,
        expected.get(at),
        lines.get(at),
        made.display()
    );
}

fn turn() -> Map {
    object(&format!(
        r#"{{"thread_id":"{A}","turn_id":"{T}","status":"failed","started_at":1790000000,"completed_at":1790000100,
        "rollout_ordinal":7,"error_json":"{{\"codexErrorInfo\":\"serverOverloaded\",\"message\":\"m\"}}"}}"#
    ))
}

#[test]
fn a_turns_row_is_read_as_it_was() {
    let mut lines = Vec::new();
    let mut say = |name: &str, row: &Map| {
        let value = Value::Object(row.clone());
        let needs = set(&["usage_limit", "auth"]);
        lines.push(format!(
            "{name} normalize {}",
            maybe(values::normalize(&value))
        ));
        if let Ok(Some(once)) = values::normalize(&value) {
            let again = values::normalize(&Value::Object(once.clone()));
            assert_eq!(again, Ok(Some(once)), "{name}");
        }
        for (word, found) in [
            ("detect", payload::detect(&value)),
            (
                "needing",
                payload::needing(&value, &["unknown", "usage_limit"]),
            ),
            ("admissible", payload::admissible(&value)),
            ("judge", payload::judge(row, &needs, true, true)),
        ] {
            let found = match found {
                Ok(Some(map)) => {
                    // Beside the turn itself only what each adds.
                    let more: Vec<String> = map
                        .iter()
                        .skip(6)
                        .map(|(key, value)| format!("{}={}", key.as_str().unwrap(), show(value)))
                        .collect();
                    more.join(" ")
                }
                other => maybe(other),
            };
            lines.push(format!("{name} {word} {found}"));
        }
        lines.push(format!("{name} shape {}", show(&values::error_shape(row))));
    };
    say("whole", &turn());
    for key in [
        "thread_id",
        "turn_id",
        "status",
        "started_at",
        "completed_at",
        "rollout_ordinal",
        "ordinal",
        "error_json",
        "category",
    ] {
        for (name, value) in odd() {
            say(&format!("{key}={name}"), &with(&turn(), key, &value));
        }
    }
    let mut loose = turn();
    loose.shift_remove("error_json");
    for key in ["error_info", "codexErrorInfo", "message"] {
        for (name, value) in odd() {
            say(&format!("loose {key}={name}"), &with(&loose, key, &value));
        }
    }
    for text in [
        r#"{"codexErrorInfo":"usageLimitExceeded"}"#,
        r#"{"codexErrorInfo":{"httpConnectionFailed":{"httpStatusCode":503}}}"#,
        r#"{"codexErrorInfo":{"responseTooManyFailedAttempts":{"httpStatusCode":429,"retryAfter":30}}}"#,
        r#"{"codexErrorInfo":{"newWord":1},"message":"rate limit"}"#,
        r#"{"codexErrorInfo":null,"message":null}"#,
        r#"[1]"#,
        r#"{"codexErrorInfo":"unauthorized"}"#,
        "not json",
    ] {
        say(
            &format!("error {text}"),
            &with(&turn(), "error_json", &Some(Value::from(text))),
        );
    }
    let mut held_row = turn();
    held_row.insert("category".into(), Value::from("server_5xx"));
    for (name, value) in odd() {
        say(
            &format!("held retry_after={name}"),
            &with(&held_row, "retry_after", &value),
        );
    }
    held("turns", &lines);
}

#[test]
fn later_turns_markers_and_reset_hints_are_read_as_they_were() {
    let mut lines = Vec::new();
    let later = object(&format!(
        r#"{{"turn_id":"{U}","status":"completed","rollout_ordinal":9,"has_first":1,"first_is_ours":0}}"#
    ));
    for key in [
        "turn_id",
        "status",
        "rollout_ordinal",
        "has_first",
        "first_is_ours",
    ] {
        for (name, value) in odd() {
            let row = with(&later, key, &value);
            lines.push(format!(
                "later {key}={name} {}",
                plain(payload::later_turn(&row))
            ));
        }
    }
    for status in ["inProgress", "completed"] {
        let mut row = later.clone();
        row.insert("status".into(), Value::from(status));
        row.insert("has_first".into(), Value::from(0));
        lines.push(format!(
            "later unset {status} {}",
            plain(payload::later_turn(&row))
        ));
    }
    let item = |content: &str, client: &str| {
        Value::from(format!(
            r#"{{"type":"userMessage","content":{content},"clientId":{client}}}"#
        ))
    };
    let text = format!(r#"[{{"type":"text","text":"go on {MARKER}"}}]"#);
    let ours = format!("\"{CLIENT}\"");
    let mut marked = object(&format!(
        r#"{{"turn_id":"{U}","status":"completed","rollout_ordinal":9,"first_unset":0,"starts_turn":1}}"#
    ));
    marked.insert("item_json".into(), item(&text, &ours));
    for key in [
        "turn_id",
        "status",
        "rollout_ordinal",
        "first_unset",
        "starts_turn",
        "item_json",
    ] {
        for (name, value) in odd() {
            let row = with(&marked, key, &value);
            for proof in [MARKER, CLIENT] {
                let short = if proof == MARKER { "words" } else { "client" };
                lines.push(format!(
                    "marker {short} {key}={name} {}",
                    maybe(payload::marker_row(&row, proof))
                ));
            }
        }
    }
    for (content, client) in [
        ("null", "\"a b\""),
        ("[]", "null"),
        (r#"[{"type":"text","text":5},7]"#, "5"),
        (
            &format!(r#"[{{"type":"text","text":"{MARKER}{MARKER}"}}]"#),
            "\"x\"",
        ),
        (
            &format!(r#"[{{"type":"other","text":"{MARKER}"}}]"#),
            "\"x\"",
        ),
    ] {
        marked.insert("item_json".into(), item(content, client));
        for proof in [MARKER, CLIENT, "x"] {
            lines.push(format!(
                "item {content} {client} {proof} {}",
                maybe(payload::marker_row(&marked, proof))
            ));
        }
    }
    let completed = Value::from(1_790_000_100);
    let limits = object(
        r#"{"primary":{"used_percent":100,"resets_at":1790003600},"secondary":{"used_percent":40,"resets_at":1790600000}}"#,
    );
    let of = |limits: Map| Value::Object(Map::from([(Str::from("codex"), Value::Object(limits))]));
    for key in ["used_percent", "resets_at"] {
        for (name, value) in odd() {
            for used in [100, 95] {
                let mut window = object(r#"{"used_percent":0,"resets_at":1790003600}"#);
                window.insert("used_percent".into(), Value::from(used));
                let mut row = limits.clone();
                row.insert("primary".into(), Value::Object(with(&window, key, &value)));
                lines.push(format!(
                    "reset {used} {key}={name} {}",
                    plain(payload::choose_reset(&of(row), &completed))
                ));
            }
        }
    }
    for (name, value) in odd() {
        lines.push(format!(
            "reset primary={name} {}",
            plain(payload::choose_reset(
                &of(with(&limits, "primary", &value)),
                &completed
            ))
        ));
        lines.push(format!(
            "reset completed={name} {}",
            plain(payload::choose_reset(
                &of(limits.clone()),
                &value.clone().unwrap_or(Value::Null)
            ))
        ));
        lines.push(format!(
            "reset bucket={name} {}",
            plain(payload::choose_reset(
                &Value::Object(with(&Map::new(), "codex", &value)),
                &completed
            ))
        ));
        lines.push(format!(
            "reset buckets={name} {}",
            plain(payload::choose_reset(
                &value.unwrap_or(Value::Null),
                &completed
            ))
        ));
    }
    let both = json(
        r#"{"codex":{"primary":{"used_percent":100,"resets_at":1790003600},"secondary":{"used_percent":100.0,"resets_at":1790003600.0}},"premium":{"primary":{"used_percent":100,"resets_at":1790003600}}}"#,
    );
    lines.push(format!(
        "reset ties {}",
        plain(payload::choose_reset(&both, &completed))
    ));
    lines.push(format!(
        "reset none {}",
        plain(Ok(payload::unknown_reset()))
    ));
    held("evidence", &lines);
}
