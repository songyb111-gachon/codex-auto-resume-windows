//! Decode only the fields the selected event consumes. Stored cells keep their original kinds.
use super::*;
use car_machine::json::NULL;
use car_machine::lax::FaultKind;

pub(super) enum Outcome {
    Started,
    Uncertain,
    Failed,
}

pub(super) enum Event<'a> {
    Scheduled {
        reset: &'a Value,
        hold: &'a Value,
    },
    Objection(&'a Value),
    Starting(bool),
    Result(Outcome),
    NeedsYou(&'a Value),
    AfterSleep(&'a Value, &'a Value),
    Memory(&'a Value, &'a Value),
    Limit {
        kind: &'a Value,
        minutes: &'a Value,
        percent: &'a Value,
        reset: &'a Value,
    },
    Update(&'a Value, bool),
    Restart,
    Account(&'a Value, &'a Value),
    UnknownLabel,
    AllWait,
    Stored(&'a Map),
    Power,
    Stopped {
        reason: &'a Value,
        state: Option<&'a str>,
    },
    Silent,
}

pub(super) fn decode<'a>(event: &str, detail: &'a Value) -> Result<Event<'a>, FaultKind> {
    let fields = match detail {
        Value::Object(m) => Some(m),
        _ => None,
    };
    let get = |key: &str| fields.and_then(|m| m.get(key)).unwrap_or(&NULL);
    let state = || pyval::text(get("state"));
    Ok(match event {
        "interruption" => Event::Scheduled {
            reset: get("reset_at"),
            hold: get("hold"),
        },
        "objection" => Event::Objection(get("until")),
        "starting" => Event::Starting(matches!(get("task_changed"), Value::Bool(true))),
        "result" => Event::Result(match state() {
            Some("turn_started" | "resumed") => Outcome::Started,
            Some("submission_unknown") => Outcome::Uncertain,
            _ => Outcome::Failed,
        }),
        "needs_you" => Event::NeedsYou(get("minutes")),
        "after_sleep" => Event::AfterSleep(get("slept"), get("count")),
        "memory_warning" | "memory_stopped" => Event::Memory(get("used"), get("limit")),
        "near_limit" => Event::Limit {
            kind: get("kind"),
            minutes: get("minutes"),
            percent: get("percent"),
            reset: get("reset_at"),
        },
        "update_offered" => Event::Update(
            get("version"),
            matches!(get("prerelease"), Value::Bool(true)),
        ),
        "restart_gave_up" => Event::Restart,
        "account_changed" | "accounts_exhausted" => Event::Account(get("count"), get("why")),
        "unknown_label" => Event::UnknownLabel,
        "all_wait" => Event::AllWait,
        "python_returned" => match fields.and_then(|m| m.get("content")) {
            Some(Value::Object(content)) => Event::Stored(content),
            Some(_) => return Err(FaultKind::MissingAttribute),
            None => return Err(FaultKind::MissingField),
        },
        "stopped" => Event::Stopped {
            reason: get("reason"),
            state: state(),
        },
        _ if POWER_STATUS.iter().any(|(kind, _)| *kind == event) => Event::Power,
        _ => Event::Silent,
    })
}

pub(crate) struct LimitWords {
    pub name: &'static str,
    pub title: &'static str,
    pub body: &'static str,
}
impl LimitWords {
    pub fn read(kind: &Value) -> Option<Self> {
        let (name, title, body) = match pyval::text(kind)? {
            "not_stopped" => (
                "near_limit_not_stopped",
                "toast_near_limit_not_stopped",
                "near_limit_not_stopped_body",
            ),
            "press_resume" => (
                "near_limit_press_resume",
                "toast_near_limit_press_resume",
                "near_limit_press_resume_body",
            ),
            "not_continued" => (
                "near_limit_not_continued",
                "toast_near_limit_not_continued",
                "near_limit_not_continued_body",
            ),
            _ => return None,
        };
        Some(Self { name, title, body })
    }
}
pub(crate) struct PowerWords {
    pub grace: &'static str,
    pub stop: &'static str,
    pub now: &'static str,
}
impl PowerWords {
    pub fn read(action: &Value) -> Self {
        let (grace, stop, now) = match pyval::text(action) {
            Some("hibernate") => (
                "toast_power_grace.hibernate",
                "toast_power_stop.hibernate",
                "toast_power_now.hibernate",
            ),
            Some("shut_down") => (
                "toast_power_grace.shut_down",
                "toast_power_stop.shut_down",
                "toast_power_now.shut_down",
            ),
            _ => (
                "toast_power_grace.sleep",
                "toast_power_stop.sleep",
                "toast_power_now.sleep",
            ),
        };
        Self { grace, stop, now }
    }
}

/// Lists already in memory need no copy. Older iterable forms still expand as before.
pub(crate) fn sequence(value: &Value) -> Result<std::borrow::Cow<'_, [Value]>, &'static str> {
    match value {
        Value::Array(items) => Ok(std::borrow::Cow::Borrowed(items)),
        other => py::items(other).map(std::borrow::Cow::Owned),
    }
}
pub(crate) struct Button<'a> {
    pub label: &'a Value,
    pub target: &'a Value,
    pub primary: &'a Value,
}
impl<'a> Button<'a> {
    pub fn read(value: &'a Value) -> Result<Self, &'static str> {
        let Value::Object(m) = value else {
            return Err(FaultKind::MissingAttribute.class());
        };
        Ok(Self {
            label: field(m, "label"),
            target: field(m, "target"),
            primary: field(m, "primary"),
        })
    }
}
