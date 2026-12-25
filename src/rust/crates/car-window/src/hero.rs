//! DashboardActions.ActivityWord, Headline and HeroFacts.
use crate::data::Data;
use car_machine::{
    json::{Str, Value},
    lax::{Lax, Number},
};
use car_surface::wire::{Part, PendingRow, StatusSnapshot};
use car_ui::light::State;
use car_words::l10n;

pub fn word(locale: &str, key: &str) -> String {
    l10n::text(key, locale, &[]).unwrap_or_default()
}

#[derive(Debug, PartialEq, Eq)]
pub struct Hero {
    pub headline: String,
    pub detail: String,
    pub light: State,
    pub version: String,
    pub edition: Option<String>,
}

fn overlay(row: &PendingRow, key: &str) -> bool {
    matches!(row.record().field("overlays"),Value::Array(a) if a.iter().any(|v|matches!(v,Value::Str(s) if s.as_str()==Some(key))))
}
fn cause(status: &StatusSnapshot, rows: &[PendingRow]) -> Option<&'static str> {
    if matches!(status.upgrade_pending(), Lax::Typed(true)) {
        return Some("diag.upgrade_pending");
    }
    if let Some(w) = status.watcher() {
        if matches!(w.ticking(), Lax::Typed(Some(false))) {
            return Some("status.not_responding");
        }
        match w.engine_state().and_then(Str::as_str) {
            Some("incompatible") => return Some("overlay.compatibility_blocked"),
            Some("failed_here") => return Some("overlay.compatibility_failed_here"),
            _ => {}
        }
        if let Some(Value::Object(check)) = w.self_check()
            && let Some(Value::Str(block)) = check.get("blocked")
            && block.as_str().is_some_and(|b| {
                b.starts_with("recovery_blocked:") || b.starts_with("detection_blocked:")
            })
        {
            return Some("overlay.codex_changed");
        }
    }
    for row in rows {
        for key in [
            "overlay.compatibility_blocked",
            "overlay.compatibility_failed_here",
            "overlay.watcher_not_ticking",
            "overlay.app_server_unmatched",
            "overlay.codex_changed",
        ] {
            if overlay(row, &key[8..]) {
                return Some(if key == "overlay.watcher_not_ticking" {
                    "status.not_responding"
                } else {
                    key
                });
            }
        }
    }
    rows.iter()
        .any(|r| overlay(r, "held"))
        .then_some("popup.held")
}

fn moving(key: &str) -> bool {
    matches!(
        key,
        "submission_claimed" | "submitted" | "withdrawing" | "turn_running" | "turn_finishing"
    )
}
fn activity(status: &StatusSnapshot, rows: &[PendingRow], count: i64, now: f64) -> State {
    if status.codes().is_some_and(|codes| {
        codes.iter().any(|(key, v)| {
            key.as_str().is_some_and(moving)
                && match v {
                    Value::Int(n) => n.as_i64().unwrap_or_default() > 0,
                    Value::Float(n) => *n > 0.,
                    _ => false,
                }
        })
    }) || rows
        .iter()
        .any(|r| r.code().and_then(Str::as_str).is_some_and(moving))
    {
        return State::Recovering;
    }
    if rows.iter().any(|r| match r.eligible_at() {
        Lax::Typed(Some(Number::Int(n))) => n.as_i64().is_some_and(|v| v as f64 <= now),
        Lax::Typed(Some(Number::Float(n))) => n <= now,
        _ => false,
    }) {
        State::Checking
    } else if count > 0 || !rows.is_empty() {
        State::Waiting
    } else {
        State::Monitoring
    }
}

pub fn release(version: &str) -> &str {
    version
        .split_once('-')
        .filter(|(s, _)| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || c == '.'))
        .map_or(version, |(s, _)| s)
}

/// DashboardActions.TrayActivity differs from the header. A card read
/// never changes it, and an unseen failure has priority until activation.
pub fn taskbar(data: &Data, now: f64) -> State {
    use crate::data::Counts;
    let (status, pending) = if let Some(dash) = &data.snapshot {
        let Part::Got(s) = &dash.status else {
            return State::Idle;
        };
        (
            s,
            match &dash.pending {
                Part::Got(rows) => Some(rows.as_slice()),
                _ => None,
            },
        )
    } else if let Some(s) = &data.status {
        (s, None)
    } else {
        return State::Idle;
    };
    if !matches!(status.watcher_running(), Lax::Typed(Some(true))) {
        return State::Idle;
    }
    if !data.active && data.unseen.0 {
        return State::Failed;
    }
    let rows = pending.unwrap_or_default();
    if (!data.active && data.unseen.1)
        || cause(status, rows).is_some()
        || rows.iter().any(|r| overlay(r, "engine_unavailable"))
    {
        return State::Attention;
    }
    if matches!(
        status.as_map().get("enabled"),
        Some(Value::Null | Value::Bool(false))
    ) {
        return State::Paused;
    }
    let mut counts = Counts::read(rows);
    if pending.is_none()
        && let Some(codes) = status.codes()
    {
        for (code, n) in codes {
            let positive = match n {
                Value::Int(v) => v.as_i64().is_some_and(|n| n > 0),
                Value::Float(v) => *v > 0.,
                _ => false,
            };
            if positive {
                if !Counts::is_waiting(code.as_str()) {
                    return State::Recovering;
                }
                counts.waiting += 1;
            }
        }
    }
    if counts.running > 0 {
        State::Recovering
    } else if counts.next.is_some_and(|t| t <= now) {
        State::Checking
    } else if counts.waiting > 0 {
        State::Waiting
    } else {
        State::Monitoring
    }
}

impl Hero {
    pub fn read(locale: &str, data: &Data, now: f64) -> Self {
        let text = |key: &str| word(locale, key);
        let Some(status) = data
            .status
            .as_ref()
            .filter(|_| data.settings_error.is_none())
        else {
            let (head, detail) = if let Some(reason) = &data.settings_error {
                ("settings.load_failed", reason.clone())
            } else if data.snapshot_wait && !data.separate_status {
                ("status.loading", String::new())
            } else {
                ("status.unavailable", text("status.unavailable_detail"))
            };
            return Self {
                headline: text(head),
                detail,
                light: State::Idle,
                version: String::new(),
                edition: None,
            };
        };
        let rows = match data.snapshot.as_ref().map(|d| &d.pending) {
            Some(Part::Got(rows)) if !data.separate_status => rows.as_slice(),
            _ => &[],
        };
        let running = status.watcher_running();
        let known = matches!(running, Lax::Typed(Some(true)))
            && !rows.iter().any(|r| overlay(r, "engine_unavailable"));
        let enabled = matches!(status.enabled(), Lax::Typed(true));
        let count = match status.pending() {
            Lax::Typed(n) => n,
            _ => 0,
        };
        let head = if matches!(running, Lax::Typed(None)) {
            "status.unknown"
        } else if !known {
            "status.not_running"
        } else if enabled {
            "status.watching"
        } else {
            "status.paused"
        };
        let (light, recovery) = if !known {
            (State::Idle, "status.recovery_idle")
        } else if let Some(key) = cause(status, rows) {
            (State::Attention, key)
        } else if !enabled {
            (State::Paused, "status.recovery_paused")
        } else {
            (activity(status, rows, count, now), "status.recovery_on")
        };
        let light = if (data.busy.waiting() || data.busy.reading_card())
            && !matches!(light, State::Idle | State::Attention)
        {
            State::Checking
        } else {
            light
        };
        let pending = match count {
            0 => text("status.pending_none"),
            1 => text("status.pending_one"),
            n => {
                text("status.pending_many").replace("{n}", &l10n::embedded(&Value::from(n), locale))
            }
        };
        let edition = status
            .edition()
            .and_then(Str::as_str)
            .filter(|s| !s.is_empty() && *s != "standard")
            .map(|s| text(&format!("edition.{s}")));
        Self {
            headline: text(head),
            detail: format!("{}   ·   {pending}", text(recovery)),
            light,
            version: release(status.version().and_then(Str::as_str).unwrap_or("")).into(),
            edition,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Read;
    use car_machine::json;
    use car_surface::wire::Reply;
    fn show(status: &str, pending: &str, busy: bool) -> Hero {
        let mut d = Data::new();
        let text = format!(
            r#"{{"ok":true,"status":{status},"pending":{pending},"history":[],"week":{{}}}}"#
        );
        d.complete(
            Read::Dashboard,
            Ok(Reply::read(json::from_str(&text).unwrap()).unwrap()),
            0,
        );
        d.busy.change(true, busy);
        Hero::read("en", &d, 100.)
    }
    #[test]
    fn taskbar_uses_the_unseen_flags_and_never_the_busy_override() {
        let mut data = Data::new();
        let text = r#"{"ok":true,"status":{"watcher_running":true,"enabled":true,"failure_unseen":true,"codes":{"scheduled":2}}}"#;
        data.complete(
            Read::Status,
            Ok(Reply::read(json::from_str(text).unwrap()).unwrap()),
            0,
        );
        data.busy.change(true, true);
        assert_eq!(taskbar(&data, 1.), State::Failed);
        data.unseen = (false, true);
        assert_eq!(taskbar(&data, 1.), State::Attention);
        data.active = true;
        assert_eq!(taskbar(&data, 1.), State::Waiting);
        let text = r#"{"ok":true,"status":{"watcher_running":true},"pending":[{"code":"scheduled","eligible_at":11}],"history":[],"week":{}}"#;
        data.complete(
            Read::Dashboard,
            Ok(Reply::read(json::from_str(text).unwrap()).unwrap()),
            0,
        );
        assert_eq!(taskbar(&data, 10.), State::Waiting);
        assert_eq!(taskbar(&data, 11.), State::Checking);
    }

    #[test]
    fn light_and_words_follow_the_same_answer() {
        let on = r#"{"watcher_running":true,"enabled":true,"pending":2,"version":"0.6.29-beta.1","edition":"standard"}"#;
        let waiting = show(on, r#"[{"code":"scheduled","eligible_at":110}]"#, false);
        assert_eq!(waiting.version, "0.6.29");
        assert_eq!(waiting.edition, None);
        assert_eq!(waiting.light, State::Waiting);
        assert!(waiting.detail.contains('2'));
        assert_eq!(show(on, "[]", true).light, State::Checking);
        assert_eq!(
            show(on, r#"[{"code":"turn_running"}]"#, false).light,
            State::Recovering
        );
        assert_eq!(
            show(on, r#"[{"overlays":["held"]}]"#, true).light,
            State::Attention
        );
        assert_eq!(
            show(on, r#"[{"overlays":["engine_unavailable"]}]"#, true).light,
            State::Idle
        );
        assert_eq!(
            show(r#"{"watcher_running":true,"enabled":false}"#, "[]", false).light,
            State::Paused
        );
        assert_eq!(
            show(r#"{"watcher_running":true,"enabled":true}"#, "[]", false).light,
            State::Monitoring
        );
        assert_eq!(
            show("{}", "[]", true).headline,
            word("en", "status.unknown")
        );
    }
}
