//! Persisted edits are distinct from in-memory patches. Column replacement keeps its original position.
use super::{RecordState, Row, Str};
use car_machine::json::Value::{self, Float, Int, Null};
use car_machine::lax::Number;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecordChanges {
    columns: Row,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RecordEdit {
    State(RecordState),
    LastError(Option<Str>),
    QueueId(Option<Str>),
    RecoveryClientId(Option<Str>),
    NextRetryAt(Option<Number>),
    SubmittedAt(Option<Number>),
    LastClaimAt(Option<Number>),
    OutcomeAt(Option<Number>),
    WithdrawnAt(Option<Number>),
    WithdrawReason(Option<Str>),
    WithdrawDeleted(bool),
    AttemptCount(i64),
    GateEval(Option<Str>),
    GateEvalAt(Option<Number>),
}

fn number(value: Option<Number>) -> Value {
    match value {
        Some(Number::Int(n)) => Int(n),
        Some(Number::Float(n)) => Float(n),
        None => Null,
    }
}

impl RecordChanges {
    pub fn new() -> Self {
        Self::default()
    }

    /// Unchecked input still goes through the ordinary column and whole-record checks.
    pub fn from_columns(columns: Row) -> Self {
        Self { columns }
    }

    pub fn as_columns(&self) -> &Row {
        &self.columns
    }

    pub fn into_columns(self) -> Row {
        self.columns
    }

    pub fn push(&mut self, edit: RecordEdit) {
        use RecordEdit::*;
        let text = |v: Option<Str>| v.map_or(Null, Into::into);
        let (key, value) = match edit {
            State(state) => ("state", Value::lit(state.as_str())),
            LastError(v) => ("last_error", text(v)),
            QueueId(v) => ("queue_id", text(v)),
            RecoveryClientId(v) => ("recovery_client_id", text(v)),
            NextRetryAt(v) => ("next_retry_at", number(v)),
            SubmittedAt(v) => ("submitted_at", number(v)),
            LastClaimAt(v) => ("last_claim_at", number(v)),
            OutcomeAt(v) => ("outcome_at", number(v)),
            WithdrawnAt(v) => ("withdrawn_at", number(v)),
            WithdrawReason(v) => ("withdraw_reason", text(v)),
            WithdrawDeleted(v) => ("withdraw_deleted", v.into()),
            AttemptCount(v) => ("attempt_count", v.into()),
            GateEval(v) => ("gate_eval", text(v)),
            GateEvalAt(v) => ("gate_eval_at", number(v)),
        };
        self.columns.insert(Str::lit(key), value);
    }
}
