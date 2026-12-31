//! The proxy's partial turn and holder answers.
use super::{Res, Value, get};
use crate::codex::turns::{Failure, Read, Turn};
use crate::vocabulary::ObservedWord;
use car_machine::pyval;

pub(super) fn latest(found: Res<Value>) -> Read<Option<Turn>> {
    const NONE: Value = Value::Null;
    let field_of = |value: &'_ Value, name: &str| get(value, name).cloned().unwrap_or(NONE);
    match found {
        Ok(Value::Null) => Ok(None),
        Ok(value) => Ok(Some(Turn {
            turn_id: car_machine::scalar::scalar_text(&field_of(&value, "turn_id")),
            status: car_machine::scalar::scalar_text(&field_of(&value, "status")),
            errored: pyval::truthy(&field_of(&value, "errored")),
            completed_at: match &field_of(&value, "completed_at") {
                Value::Int(at) => at.as_i64(),
                _ => None,
            },
            final_agent: pyval::truthy(&field_of(&value, "final_agent")),
            ordinal: match &field_of(&value, "ordinal") {
                Value::Int(at) => at.as_i64().map_or(0, i128::from),
                _ => 0,
            },
            kinds: Vec::new(),
            started_at: None,
        })),
        Err(raised) if raised.is_unread_history() => Err(Failure::Unavailable("replaced".into())),
        Err(raised) => Err(Failure::Raised(Box::leak(raised.class().into_boxed_str()))),
    }
}

pub(super) fn holder(found: Res<Value>) -> &'static str {
    let said = found
        .map(|found| car_machine::scalar::scalar_text(&found))
        .unwrap_or_default();
    [
        ObservedWord::None,
        ObservedWord::App,
        ObservedWord::Session,
        ObservedWord::Unknown,
    ]
    .into_iter()
    .map(ObservedWord::as_str)
    .find(|word| *word == said)
    .unwrap_or(ObservedWord::Unknown.as_str())
}
