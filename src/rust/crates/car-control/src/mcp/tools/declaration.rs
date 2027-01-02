//! The published schema and the built-in it describes travel together.
use super::{Map, Str, Value, text};

#[derive(Clone, Copy)]
pub(in crate::mcp) enum Tool {
    OpenSettings,
    GetStatus,
    ListPending,
    UpdateSettings,
    RestoreDefaultSettings,
    PauseAutoRecovery,
    TurnOffPowerAction,
    ResumeAutoRecovery,
    CancelRecovery,
    ResetRecoveryBudget,
    StartWatcher,
    RetryNow,
    PostponeRecovery,
    ReleaseHold,
    DisableConversationRecovery,
    EnableConversationRecovery,
    GetRecoveryStatistics,
    GetRecoveryTimeline,
    ClearRecoveryHistory,
    PreviewRecoveryMessage,
}

pub(in crate::mcp) struct Definition {
    pub kind: Tool,
    pub name: &'static str,
    pub schema: Value,
    title: &'static str,
    description: &'static str,
    notes: Value,
    meta: Option<Value>,
}

pub(super) fn tool(
    kind: Tool,
    name: &'static str,
    title: &'static str,
    description: &'static str,
    schema: Value,
    notes: Value,
    meta: Option<Value>,
) -> Definition {
    Definition {
        kind,
        name,
        title,
        description,
        schema,
        notes,
        meta,
    }
}

impl Definition {
    pub(super) fn publish(self) -> Value {
        let Self {
            name,
            title,
            description,
            schema,
            notes,
            meta,
            ..
        } = self;
        let mut map = Map::new();
        map.insert(Str::from("name"), text(name));
        map.insert(Str::from("title"), text(title));
        map.insert(Str::from("description"), text(description));
        map.insert(Str::from("inputSchema"), schema);
        map.insert(Str::from("annotations"), notes);
        if let Some(meta) = meta {
            map.insert(Str::from("_meta"), meta);
        }
        Value::Object(map)
    }
}
