//! Read each part only when its line is due. A bad engine or registry
//! entry must leave earlier output intact.
use super::*;

pub(super) enum Import<'a> {
    Accepted {
        sequence: &'a Value,
        cache: &'a Value,
    },
    Refused(&'a Value),
}

impl<'a> Import<'a> {
    pub(super) fn read(raw: &'a Value) -> Self {
        if pyval::truthy(view_field(raw, "imported")) {
            Self::Accepted {
                sequence: view_field(raw, "sequence"),
                cache: view_field(raw, "cache"),
            }
        } else {
            Self::Refused(view_field(raw, "reason"))
        }
    }
}

pub(super) struct Report<'a> {
    raw: &'a Value,
    overall: &'a Value,
}

impl<'a> Report<'a> {
    pub(super) fn read(raw: &'a Value) -> Result<Self, CliError> {
        Ok(Self {
            raw,
            overall: index(raw, "overall")?,
        })
    }

    pub(super) fn overall(&self) -> String {
        text_of(Some(self.overall))
    }
    pub(super) fn live(&self) -> bool {
        pyval::truthy(view_field(self.raw, "live"))
    }

    pub(super) fn version(&self) -> Result<String, CliError> {
        let engine = index(self.raw, "engine")?;
        let version = index(engine, "version")?;
        Ok(if pyval::truthy(version) {
            text_of(Some(version))
        } else {
            "not found".to_owned()
        })
    }

    pub(super) fn registry(&self) -> Result<Option<String>, CliError> {
        let data = view_field(self.raw, "data");
        if !pyval::truthy(data) {
            return Ok(None);
        }
        let sequence = view_field(data, "cache_sequence");
        Ok(Some(format!(
            "{} (bundled {} #{}, cache {}{})",
            text_of(Some(index(data, "source")?)),
            text_of(Some(index(data, "bundled")?)),
            text_of(Some(index(data, "bundled_sequence")?)),
            text_of(Some(index(data, "cache")?)),
            if matches!(sequence, Value::Null) {
                String::new()
            } else {
                format!(" #{}", text_of(Some(sequence)))
            }
        )))
    }

    pub(super) fn status(&self, app: &App) -> String {
        let status = view_field(self.raw, "status").as_str_value();
        let text = match status {
            Some("ok") => "report ok",
            Some("absent") => "no report yet - is the watcher running?",
            Some("invalid") => "report unreadable",
            Some("stale") => "report too old - is the watcher ticking?",
            Some("engine_changed") => "the engine changed since the last check",
            _ => "report unreadable",
        };
        let mut text = text.to_owned();
        let checked = view_field(self.raw, "checked_at");
        if status == Some("ok") && pyval::truthy(checked) {
            text.push_str(&format!(", checked {}", app.format_local(checked)));
        }
        let acting = view_field(self.raw, "acting");
        if pyval::truthy(acting) && acting != self.overall {
            text.push_str(&format!(
                "; the watcher is still acting on {} - restart it to re-check",
                text_of(Some(acting))
            ));
        }
        text
    }

    pub(super) fn reported(&self) -> String {
        let Value::Object(reported) = view_field(self.raw, "reported") else {
            return "-".to_owned();
        };
        let qualifier = " (others' reports; changes nothing)";
        match reported.get("state").and_then(StrValue::as_str_value) {
            Some("reported") => {
                let count = |name: &str| match reported.get(name) {
                    Some(value @ Value::Int(_)) => percent_d(value),
                    Some(Value::Bool(on)) => i64::from(*on).to_string(),
                    _ => "0".to_owned(),
                };
                let mut text = format!(
                    "worked {}, failed {}, neither {}",
                    count("worked"),
                    count("failed"),
                    count("neither")
                );
                let both = count("both");
                if both.parse::<i128>().map(|each| each > 0).unwrap_or(true) {
                    text.push_str(&format!(", counted in both {both}"));
                }
                text + qualifier
            }
            Some("none_yet") => format!("none yet{qualifier}"),
            Some("rejected") => format!("could not be read{qualifier}"),
            _ => "-".to_owned(),
        }
    }

    /// `_capability_lines(view, only_problems=...)`.
    pub(super) fn capabilities(&self, only_problems: bool) -> Result<Vec<String>, CliError> {
        let mut lines = Vec::new();
        let Value::Object(view) = self.raw else {
            return Err(CliError("TypeError".to_owned()));
        };
        let Some(Value::Object(capabilities)) = view.get("capabilities") else {
            return Err(CliError("KeyError".to_owned()));
        };
        for (name, entry) in capabilities {
            let Value::Object(fields) = entry else {
                return Err(CliError(
                    "TypeError: an entry is not subscriptable".to_owned(),
                ));
            };
            let reason = text_of(Some(index(entry, "reason")?));
            if reason == "not_implemented" {
                continue;
            }
            let state = text_of(Some(index(entry, "state")?));
            if only_problems && ["COMPATIBLE", "CHECKED", "VERIFIED"].contains(&state.as_str()) {
                continue;
            }
            let detail = match fields.get("registry_reason") {
                Some(value) if pyval::truthy(value) => {
                    format!("{reason} ({})", text_of(Some(value)))
                }
                _ => reason,
            };
            lines.push(format!(
                "  {:<26} {:<12} {detail}",
                String::from_utf8_lossy(name.as_bytes()),
                state
            ));
        }
        Ok(lines)
    }
}

pub(super) fn compat_view(app: &App) -> Value {
    app.host().compat_view(&app.state_dir(), &app.settings)
}

fn index<'a>(view: &'a Value, name: &str) -> Result<&'a Value, CliError> {
    match view {
        Value::Object(map) => map
            .get(name)
            .ok_or_else(|| CliError(format!("KeyError: '{name}'"))),
        _ => Err(CliError(
            "TypeError: the view is not subscriptable".to_owned(),
        )),
    }
}

fn view_field<'a>(view: &'a Value, name: &str) -> &'a Value {
    match view {
        Value::Object(map) => get(map, name),
        _ => &car_machine::json::NULL,
    }
}
