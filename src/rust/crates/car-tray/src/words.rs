//! TrayWords and TipCard's order of precedence. The DLL supplies the
//! catalog and edition, including for the very first frame.
use crate::wire::{get, number, text};
use car_machine::{
    json::{Str, Value},
    pytext::py_str,
    pyval::truthy,
};
use car_words::words::{LOW_LEFT, countdown, left, window_name};
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Parts {
    pub title: String,
    pub edition: String,
    pub line: Vec<(String, bool)>,
    pub meter: Vec<Row>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub label: String,
    pub percent: String,
    pub text: String,
    pub fraction: f64,
    pub low: bool,
}
pub fn say(catalog: &Value, key: &str, fallback: &str) -> String {
    if matches!(get(catalog, key), Value::Str(_)) {
        text(catalog, key).to_owned()
    } else {
        fallback.to_owned()
    }
}
pub fn flag(v: &Value, k: &str) -> bool {
    truthy(get(v, k))
}
pub fn paused(v: &Value) -> bool {
    matches!(v,Value::Object(m) if m.contains_key(&Str::new("enabled"))) && !flag(v, "enabled")
}
pub fn light(snapshot: &Value, now: f64, attention: bool) -> &'static str {
    let has = |k| flag(snapshot, k);
    if has("failed") {
        "failed"
    } else if attention || has("held") || has("unconfirmed") {
        "attention"
    } else if paused(snapshot) {
        "paused"
    } else if has("unmatched") || has("blocked") {
        "attention"
    } else if has("running") {
        "recovering"
    } else if has("waiting") {
        if number(get(snapshot, "next_at")).is_some_and(|at| at <= now) {
            "checking"
        } else {
            "waiting"
        }
    } else {
        "monitoring"
    }
}
fn count(v: &Value) -> String {
    match v {
        Value::Float(n) if n.fract() == 0.0 => format!("{n:.0}"),
        _ => py_str(v),
    }
}
pub fn parts(snapshot: &Value, catalog: &Value, now: f64, edition: &str) -> Parts {
    let word = |k, f| say(catalog, k, f);
    let mut p = Parts {
        title: word("tray.title", "Codex Auto Resume"),
        ..Default::default()
    };
    if !edition.is_empty() && edition != "standard" {
        p.edition = say(catalog, &format!("edition.{edition}"), edition);
    }
    if !truthy(snapshot) {
        return p;
    }
    let has = |k| flag(snapshot, k);
    let attention = || word("activity.attention", "Needs your attention");
    if has("failed") {
        p.line
            .push((word("tray.failed", "A recovery failed"), false))
    } else if has("unconfirmed") {
        p.line.push((attention(), false))
    } else if paused(snapshot) {
        p.line.push((word("tray.paused", "Paused"), false))
    } else {
        if has("held") {
            p.line.push((attention(), false))
        }
        for (key, label, fallback) in [
            ("running", "tray.running", "{n} running in Codex"),
            ("waiting", "tray.waiting", "{n} waiting"),
        ] {
            if has(key) {
                p.line.push((
                    word(label, fallback).replace("{n}", &count(get(snapshot, key))),
                    false,
                ))
            }
        }
        if has("waiting")
            && has("next_at")
            && let Some(due) = number(get(snapshot, "next_at"))
            && let Ok(time) = countdown(&(due - now).into())
        {
            p.line.push((
                word("tray.next", "next check in {time}").replace("{time}", &time),
                true,
            ))
        }
        if p.line.is_empty() {
            p.line.push((word("tray.idle", "Nothing waiting"), false))
        }
    }
    if let Value::Array(windows) = get(get(get(snapshot, "advanced"), "meter"), "windows") {
        p.meter = windows.iter().filter_map(|v| row(v, catalog)).collect()
    }
    p
}
fn row(window: &Value, catalog: &Value) -> Option<Row> {
    let used = number(get(window, "used_percent"))?;
    let say = |key: &str, fields: &[(&str, String)]| {
        let mut word = text(catalog, key).to_owned();
        if word.is_empty() {
            word = car_words::l10n::text(key, "en", &[]).unwrap_or_else(|| key.to_owned())
        }
        for (k, v) in fields {
            word = word.replace(&format!("{{{k}}}"), v)
        }
        word
    };
    let minutes = number(get(window, "window_minutes"))
        .filter(|n| n.fract() == 0.)
        .unwrap_or_default() as i64;
    let label = window_name(&minutes.into(), &say);
    let percent = left(window).ok()?;
    let phrase = |name: &str| {
        say(
            "usage.window",
            &[
                ("window", name.to_owned()),
                ("percent", percent.to_string()),
            ],
        )
    };
    Some(Row {
        percent: phrase("\0")
            .replace('\0', "")
            .trim_matches([' ', ':', '\u{a0}', '\u{202f}'])
            .to_owned(),
        text: phrase(&label),
        label,
        fraction: (1. - used / 100.).clamp(0., 1.),
        low: percent <= LOW_LEFT,
    })
}
impl Parts {
    pub fn joined(&self) -> String {
        let mut title = self.title.clone();
        if !self.edition.is_empty() {
            title += " · ";
            title += &self.edition
        }
        if !self.line.is_empty() {
            title += "\n";
            title += &self
                .line
                .iter()
                .map(|(s, _)| s.as_str())
                .collect::<Vec<_>>()
                .join(" · ");
            let rows = self
                .meter
                .iter()
                .map(|r| r.text.as_str())
                .collect::<Vec<_>>()
                .join(" · ");
            if !rows.is_empty() {
                title += "\n";
                title += &rows
            }
        }
        title
    }
    pub fn tooltip(mut self) -> String {
        loop {
            let label = self.joined();
            if self.line.is_empty() || label.chars().count() < 128 {
                return label;
            }
            if self.meter.pop().is_none() {
                if self.line.len() == 1 {
                    return label.chars().take(127).collect();
                }
                self.line.pop();
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::decode;
    #[test]
    fn title_state_countdown_and_usage_follow_the_catalog() {
        let snapshot = decode(
            r#"{"held":true,"running":2.0,"waiting":1,"next_at":3610,"advanced":{"meter":{"windows":[{"window_minutes":300.0,"used_percent":99.6}]}}}"#,
        );
        let p = parts(
            &snapshot,
            &decode(r#"{"edition.other":"다른","tray.title":"시험","tray.running":"{n}개"}"#),
            5.,
            "other",
        );
        assert_eq!(
            p.joined(),
            "시험 · 다른\nNeeds your attention · 2개 · 1 waiting · next check in 1:00:05\n5-hour 1% left"
        );
        assert!(p.meter[0].low && p.line[3].1);
        assert_eq!(p.meter[0].percent, "1% left");
        let mut long = p;
        long.title = "🪐".repeat(100);
        assert_eq!(
            long.tooltip(),
            format!("{} · 다른\nNeeds your attention", "🪐".repeat(100))
        );
    }
    #[test]
    fn precedence_and_the_two_uses_of_an_overdue_wait() {
        for (s, state) in [
            (r#"{"failed":true,"held":true}"#, "failed"),
            (r#"{"enabled":false,"held":true}"#, "attention"),
            (r#"{"enabled":false,"running":2}"#, "paused"),
            (r#"{"waiting":1,"next_at":42}"#, "checking"),
        ] {
            assert_eq!(light(&decode(s), 42., false), state)
        }
    }
}
