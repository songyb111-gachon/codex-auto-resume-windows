//! The check's result in words. What it holds is read once, cell by cell, into what each line needs; a cell of a kind
//! nobody writes says what it always said.

use super::{HOURS, NEWEST, ago, get, number, percent_g, reason, t, text, within};
use car_machine::json::Value;
use car_machine::pytext::py_str;
use car_machine::pyval::truthy;

/// A cell that says something, in its own words.
fn told(value: &Value) -> Option<String> {
    truthy(value).then(|| py_str(value))
}

/// A word that is there and not empty.
fn word(value: &Value) -> Option<String> {
    text(value).filter(|found| !found.is_empty())
}

/// A time that was written; a zero is none.
fn time(value: &Value) -> Option<f64> {
    number(value).filter(|at| *at != 0.0)
}

/// Yes, no, or null where this PC cannot say.
fn answer(value: &Value) -> Option<bool> {
    (!matches!(value, Value::Null)).then(|| truthy(value))
}

fn items(value: &Value) -> &[Value] {
    match value {
        Value::Array(items) => items,
        _ => &[],
    }
}

fn percent(value: &Value) -> String {
    match value {
        Value::Bool(flag) => percent_g(f64::from(u8::from(*flag))),
        other => number(other).map_or_else(|| "?".to_owned(), percent_g),
    }
}

struct Conversation {
    thread: String,
    status: Option<String>,
    category: Option<String>,
    completed_at: Option<f64>,
    brought: bool,
    /// Why it is not taken up: the code, and the kind's word where the reason has one.
    refused: (String, Option<String>),
    /// The states of the records that hold it, where any does.
    records: Option<Vec<String>>,
    remaining: Vec<String>,
}

impl Conversation {
    fn read(row: &Value) -> Self {
        let status = text(get(row, "status"));
        let why = get(row, "reason");
        // A turn that did not fail and has no reason of its own is refused for that alone, whatever its kind.
        let plain = status.as_deref() != Some("failed") && matches!(why, Value::Null);
        let shown = |key: &str| items(get(row, key)).iter().map(py_str).collect();
        Self {
            thread: py_str(get(row, "thread")),
            category: word(get(row, "category")),
            completed_at: time(get(row, "completed_at")),
            brought: truthy(get(row, "brought")),
            refused: (
                word(why).unwrap_or_else(|| "not_failed".into()),
                text(get(row, "kind")).filter(|_| !plain),
            ),
            records: truthy(get(row, "records")).then(|| shown("records")),
            remaining: shown("remaining"),
            status: status.filter(|found| !found.is_empty()),
        }
    }

    fn line(&self, now: f64, locale: &str) -> String {
        let verdict = if self.brought {
            t("check.yes", locale, &[])
        } else {
            let (code, kind) = &self.refused;
            t(
                "check.no",
                locale,
                &[("reason", reason(code, kind.as_deref(), locale))],
            )
        };
        t(
            "check.row",
            locale,
            &[
                ("when", ago(self.completed_at.map(|at| now - at), locale)),
                ("thread", self.thread.clone()),
                ("status", self.status.clone().unwrap_or_else(|| "?".into())),
                (
                    "category",
                    self.category
                        .as_ref()
                        .map_or_else(String::new, |found| format!(" ({found})")),
                ),
                ("verdict", verdict),
            ],
        )
    }

    /// What still holds one that is brought.
    fn held(&self, running: bool, locale: &str) -> Vec<String> {
        let thread = || ("thread", self.thread.clone());
        if let Some(states) = &self.records {
            return vec![t(
                "check.recorded",
                locale,
                &[thread(), ("state", states.join(", "))],
            )];
        }
        let held: Vec<&str> = self
            .remaining
            .iter()
            .map(String::as_str)
            .chain((!running).then_some("watcher_stopped"))
            .collect();
        if held.is_empty() {
            return vec![t("check.held_none", locale, &[thread()])];
        }
        held.into_iter()
            .map(|code| {
                t(
                    "check.held",
                    locale,
                    &[thread(), ("reason", reason(code, None, locale))],
                )
            })
            .collect()
    }
}

fn home_line(home: &Value, now: f64, locale: &str) -> String {
    let name = match get(home, "home") {
        Value::Null => t("check.home_default", locale, &[]),
        other => t("check.home_other", locale, &[("n", py_str(other))]),
    };
    if !truthy(get(home, "readable")) {
        return t("check.home_unreadable", locale, &[("home", name)]);
    }
    let written = |key: &str| ago(number(get(home, key)).map(|at| now - at), locale);
    let current = if truthy(get(home, "current")) {
        t("check.home_current", locale, &[])
    } else {
        String::new()
    };
    t(
        "check.home_row",
        locale,
        &[
            ("home", name),
            ("state", written("state_written")),
            ("history", written("history_written")),
            ("current", current),
        ],
    )
}

fn usage_line(reading: &Value, now: f64, locale: &str) -> String {
    if !truthy(get(reading, "read")) {
        return t("check.usage_none", locale, &[]);
    }
    let unknown = || "?".to_owned();
    let read_at = get(reading, "read_at");
    let when = if truthy(read_at) {
        ago(number(read_at).map(|at| now - at), locale)
    } else {
        unknown()
    };
    t(
        "check.usage",
        locale,
        &[
            ("when", when),
            ("five", percent(get(reading, "five_hour"))),
            ("weekly", percent(get(reading, "weekly"))),
            (
                "reset",
                time(get(reading, "reset_at")).map_or_else(unknown, |at| within(at - now, locale)),
            ),
        ],
    )
}

fn notices_line(notices: &Value, locale: &str) -> String {
    let unknown = || t("check.unknown", locale, &[]);
    let either = |key: &str, yes: &str, no: &str| {
        answer(get(notices, key))
            .map_or_else(unknown, |is| t(if is { yes } else { no }, locale, &[]))
    };
    let route = word(get(notices, "route")).map_or_else(unknown, |route| {
        t(&format!("check.route.{route}"), locale, &[])
    });
    t(
        "check.notices",
        locale,
        &[
            ("route", route),
            ("dnd", either("do_not_disturb", "check.on", "check.off")),
            (
                "allowed",
                either("app_allowed", "check.allowed", "check.blocked"),
            ),
        ],
    )
}

fn codex_line(codex: &Value, locale: &str) -> String {
    let known =
        |key: &str| told(get(codex, key)).unwrap_or_else(|| t("check.unknown", locale, &[]));
    let found = if truthy(get(codex, "engine_found")) {
        "check.found"
    } else {
        "check.not_found"
    };
    t(
        "check.codex",
        locale,
        &[
            ("version", known("version")),
            ("tier", known("tier")),
            ("found", t(found, locale, &[])),
        ],
    )
}

fn under(line: String) -> String {
    format!("  {line}")
}

/// `lines(result, now, locale)`: the result in words, a line each, the summary first.
pub fn lines(result: &Value, now: f64, locale: &str) -> Vec<String> {
    let hours = || ("hours", HOURS.to_string());
    let summary = text(get(result, "summary")).unwrap_or_default();
    let mut said = vec![
        match summary.as_str() {
            "nothing" | "cloud" | "ready" | "taken" => {
                t(&format!("check.summary.{summary}"), locale, &[hours()])
            }
            code => t(
                "check.summary",
                locale,
                &[("reason", reason(code, None, locale))],
            ),
        },
        String::new(),
        t("check.part1", locale, &[hours()]),
    ];
    let conversations: Vec<Conversation> = items(get(result, "conversations"))
        .iter()
        .map(Conversation::read)
        .collect();
    if conversations.is_empty() {
        said.push(under(t("check.none_recent", locale, &[hours()])));
    }
    let left = get(result, "left_out");
    if let Some(n) = told(get(left, "conversations")) {
        said.push(under(t(
            "check.left_out",
            locale,
            &[("n", n), ("newest", NEWEST.to_string())],
        )));
    }
    if let Some(n) = told(get(left, "unchecked")) {
        said.push(under(t("check.unchecked", locale, &[("n", n)])));
    }
    said.extend(conversations.iter().map(|row| under(row.line(now, locale))));
    said.push(String::new());
    said.push(t("check.part2", locale, &[]));
    if !conversations.iter().any(|row| row.brought) {
        said.push(under(t("check.part2_none", locale, &[])));
    }
    let running = truthy(get(result, "watcher_running"));
    for row in conversations.iter().filter(|row| row.brought) {
        said.extend(row.held(running, locale).into_iter().map(under));
    }
    said.push(String::new());
    said.push(t("check.split_title", locale, &[]));
    let split = items(get(result, "split"));
    if split.is_empty() {
        said.push(under(t("check.split_none", locale, &[])));
    }
    for pair in split {
        said.push(under(t(
            "check.split_row",
            locale,
            &[
                ("thread", py_str(get(pair, "thread"))),
                ("other", py_str(get(pair, "turns_under"))),
            ],
        )));
    }
    said.push(String::new());
    said.push(t("check.homes_title", locale, &[]));
    for home in items(get(result, "homes")) {
        said.push(under(home_line(home, now, locale)));
    }
    said.push(String::new());
    said.push(match told(get(result, "cloud_tasks")) {
        Some(count) => t("check.cloud", locale, &[("count", count)]),
        None => t("check.cloud_none", locale, &[]),
    });
    said.push(usage_line(get(result, "usage"), now, locale));
    said.push(notices_line(get(result, "notices"), locale));
    said.push(codex_line(get(result, "codex"), locale));
    said.push(String::new());
    said.push(t("check.skips_title", locale, &[]));
    let skips = items(get(result, "skips"));
    if skips.is_empty() {
        said.push(under(t("check.skips_none", locale, &[])));
    }
    said.extend(skips.iter().map(|line| under(py_str(line))));
    said
}
