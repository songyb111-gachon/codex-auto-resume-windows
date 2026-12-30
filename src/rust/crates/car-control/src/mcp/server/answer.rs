//! Read the control layer's answers once, keeping the original data for the client.
use super::*;

pub(super) struct Status {
    enabled: bool,
    running: Option<bool>,
    pending: String,
}

impl Status {
    fn read(status: &Value) -> Out<Self> {
        Ok(Self {
            enabled: flag(status, "enabled"),
            running: running(field(status, "watcher_running")),
            pending: count(field(status, "pending"))?,
        })
    }

    pub(super) fn panel(data: &Value) -> Out<String> {
        let status = Self::read(field(data, "status").ok_or(CallError::Other)?)?;
        Ok(format!(
            "Auto recovery is {}; the watcher is {}; {} pending.",
            if status.enabled { "on" } else { "paused" },
            status.watcher("in an unknown state"),
            status.pending
        ))
    }

    pub(super) fn summary(data: &Value) -> Out<String> {
        let status = Self::read(data)?;
        let version = field(data, "version").ok_or(CallError::Other)?;
        Ok(format!(
            "Auto recovery {}, watcher {}, {} pending, version {}.",
            if status.enabled { "enabled" } else { "paused" },
            status.watcher("unknown"),
            status.pending,
            scalar::scalar_text(version)
        ))
    }

    fn watcher(&self, unknown: &'static str) -> &'static str {
        match self.running {
            Some(true) => "running",
            Some(false) => "not running",
            None => unknown,
        }
    }
}

fn flag(data: &Value, key: &str) -> bool {
    field(data, key).is_some_and(car_machine::pyval::truthy)
}

pub(super) struct Start {
    pub wording: &'static str,
    pub started: bool,
    pub exited: bool,
}

impl Start {
    pub(super) fn read(done: &Value) -> Self {
        let state = field(done, "state").and_then(as_text);
        Self {
            wording: start_wording(state),
            started: flag(done, "started"),
            exited: state == Some("exited"),
        }
    }
}

pub(super) fn changed(done: &Value) -> bool {
    flag(done, "changed")
}

pub(super) fn message(done: &Value) -> Out<String> {
    text(field(done, "message"))
}

pub(super) fn note(done: &Value) -> Out<String> {
    text(field(done, "note"))
}

pub(super) fn optional_note(done: &Value) -> Out<Option<String>> {
    field(done, "note")
        .filter(|value| car_machine::pyval::truthy(value))
        .map(|value| text(Some(value)))
        .transpose()
}

pub(super) fn events(done: &Value) -> Out<usize> {
    match field(done, "events") {
        Some(Value::Array(events)) => Ok(events.len()),
        _ => Err(CallError::Other),
    }
}

pub(super) fn preview_text(preview: &Value) -> Out<Str> {
    match field(preview, "text") {
        Some(Value::Str(text)) => Ok(text.clone()),
        _ => Err(CallError::Other),
    }
}

pub(super) fn statistics(done: &Value) -> Out<String> {
    let rate = field(done, "success_rate");
    let rate = match rate {
        None | Some(Value::Null) => "not enough data yet".to_owned(),
        Some(Value::Float(x)) => {
            let rounded = (x * 100.0).round_ties_even();
            if !rounded.is_finite() {
                return Err(CallError::Other);
            }
            format!("{}%", rounded as i128)
        }
        Some(Value::Int(int)) => match int.as_i64() {
            Some(each) => format!("{}%", i128::from(each) * 100),
            None => return Err(CallError::Other),
        },
        Some(_) => return Err(CallError::Other),
    };
    Ok(format!(
        "{} interruptions, {} continuations sent, {} recovered; success rate {}.",
        count(field(done, "interruptions_detected"))?,
        count(field(done, "continuations_submitted"))?,
        count(field(done, "outcomes").and_then(|each| field(each, "recovered")))?,
        rate
    ))
}

pub(super) fn history(done: &Value) -> Out<String> {
    Ok(format!(
        "{} finished recoveries hidden; {} kept visible because they may still change. Nothing was deleted.",
        count(field(done, "hidden"))?,
        count(field(done, "kept"))?
    ))
}
