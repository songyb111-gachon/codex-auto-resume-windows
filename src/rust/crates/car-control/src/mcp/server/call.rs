//! Validate the advertised schema before reading tool-specific values.
//! Identifiers and setting values remain borrowed until Control validates them.

use super::super::tools::{Tool, definitions};
use super::*;
use car_machine::json::NULL;
use std::borrow::Cow;

pub(super) enum Call<'a> {
    OpenSettings,
    GetStatus,
    ListPending {
        include_finished: bool,
    },
    UpdateSettings {
        changes: &'a Value,
        names: Vec<&'a Str>,
    },
    PreviewRecoveryMessage {
        category: &'a Value,
        changes: &'a Value,
    },
    RestoreDefaultSettings,
    PauseAutoRecovery,
    TurnOffPowerAction,
    ResumeAutoRecovery,
    CancelRecovery(&'a Value),
    ResetRecoveryBudget(&'a Value),
    PostponeRecovery {
        id: &'a Value,
        thread: &'a Value,
        preset: &'a Value,
        minutes: Cow<'a, Value>,
    },
    ReleaseHold {
        id: &'a Value,
        thread: &'a Value,
    },
    DisableConversationRecovery(&'a Value),
    EnableConversationRecovery(&'a Value),
    GetRecoveryStatistics(Option<Value>),
    GetRecoveryTimeline(&'a Value),
    ClearRecoveryHistory,
    StartWatcher,
    RetryNow(&'a Value),
    Extension {
        name: &'a str,
        arguments: &'a Value,
    },
}

impl<'a> Call<'a> {
    pub(super) fn read(server: &Server, params: &'a Map, empty: &'a Value) -> Out<Self> {
        let name = params.get("name").and_then(as_text);
        let raw = params.get("arguments").unwrap_or(empty);
        let Value::Object(arguments) = raw else {
            return refuse("arguments must be an object");
        };
        let Some(tool) = definitions()
            .into_iter()
            .find(|tool| Some(tool.name) == name)
        else {
            let offered = server.plugged()?;
            let Some(tool) = offered
                .iter()
                .find(|tool| field(tool, "name").and_then(as_text) == name)
            else {
                return Err(CallError::UnknownName("unknown tool"));
            };
            validate(
                arguments,
                field(tool, "inputSchema").ok_or(CallError::Other)?,
            )?;
            return Ok(Self::Extension {
                name: name.ok_or(CallError::Other)?,
                arguments: raw,
            });
        };
        let include_finished = validate(arguments, &tool.schema)?;
        let arg = |key: &str| arguments.get(key).unwrap_or(&NULL);
        let id = || arg("interruption_id");
        let thread = || arg("thread_id");
        Ok(match tool.kind {
            Tool::OpenSettings => Self::OpenSettings,
            Tool::GetStatus => Self::GetStatus,
            Tool::ListPending => Self::ListPending { include_finished },
            Tool::UpdateSettings => {
                if arguments.is_empty() {
                    return refuse("name at least one setting to change");
                }
                let mut names: Vec<_> = arguments.keys().collect();
                names.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
                let dashboard: Vec<_> = names
                    .iter()
                    .filter_map(|key| key.as_str())
                    .filter(|key| DASHBOARD_ONLY.contains(key))
                    .collect();
                if !dashboard.is_empty() {
                    return refuse(format!(
                        "not changeable from Codex: {}",
                        dashboard.join(", ")
                    ));
                }
                Self::UpdateSettings {
                    changes: raw,
                    names,
                }
            }
            Tool::PreviewRecoveryMessage => {
                let changes = arg("changes");
                match changes {
                    Value::Null => {}
                    Value::Object(fields) => {
                        let allowed = [
                            "interface_language",
                            "continuation_language",
                            "continuation_style",
                            "custom_message_mode",
                        ];
                        if fields
                            .keys()
                            .any(|key| !key.as_str().is_some_and(|each| allowed.contains(&each)))
                        {
                            return refuse("only language and style can be previewed from Codex");
                        }
                    }
                    _ => return refuse("changes must be an object"),
                }
                Self::PreviewRecoveryMessage {
                    category: arg("category"),
                    changes,
                }
            }
            Tool::RestoreDefaultSettings => Self::RestoreDefaultSettings,
            Tool::PauseAutoRecovery => Self::PauseAutoRecovery,
            Tool::TurnOffPowerAction => Self::TurnOffPowerAction,
            Tool::ResumeAutoRecovery => Self::ResumeAutoRecovery,
            Tool::CancelRecovery => Self::CancelRecovery(id()),
            Tool::ResetRecoveryBudget => Self::ResetRecoveryBudget(id()),
            Tool::PostponeRecovery => Self::PostponeRecovery {
                id: id(),
                thread: thread(),
                preset: arg("preset"),
                minutes: whole(arg("minutes")),
            },
            Tool::ReleaseHold => Self::ReleaseHold {
                id: id(),
                thread: thread(),
            },
            Tool::DisableConversationRecovery => Self::DisableConversationRecovery(thread()),
            Tool::EnableConversationRecovery => Self::EnableConversationRecovery(thread()),
            Tool::GetRecoveryStatistics => Self::GetRecoveryStatistics(statistics_days(arguments)?),
            Tool::GetRecoveryTimeline => Self::GetRecoveryTimeline(id()),
            Tool::ClearRecoveryHistory => Self::ClearRecoveryHistory,
            Tool::StartWatcher => Self::StartWatcher,
            Tool::RetryNow => Self::RetryNow(id()),
        })
    }
}

/// Extra keys win over missing keys, even for a tool supplied by the plug.
fn validate(arguments: &Map, schema: &Value) -> Out<bool> {
    let Some(Value::Object(offered)) = field(schema, "properties") else {
        return Err(CallError::Other);
    };
    if arguments.keys().any(|key| !offered.contains_key(key)) {
        return refuse("unrecognized tool arguments");
    }
    if let Some(required) = field(schema, "required") {
        let Value::Array(required) = required else {
            return Err(CallError::Other);
        };
        for key in required {
            let Value::Str(key) = key else {
                return Err(CallError::Other);
            };
            if !arguments.contains_key(key) {
                return refuse("missing required tool arguments");
            }
        }
    }
    match arguments.get("include_finished") {
        Some(Value::Bool(flag)) => Ok(*flag),
        None => Ok(false),
        _ => refuse("include_finished must be true or false"),
    }
}

/// A whole minute count written as 30.0 also satisfies the integer schema.
fn whole(value: &Value) -> Cow<'_, Value> {
    match value {
        Value::Float(x) if x.fract() == 0.0 && x.abs() < 1e15 => Cow::Owned(Value::from(*x as i64)),
        other => Cow::Borrowed(other),
    }
}
