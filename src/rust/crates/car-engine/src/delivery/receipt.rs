//! What a send answered: the outcome, and the one fixed word that says why.
use crate::Row;
use crate::rec::columns;
use car_machine::domain::record::{ColumnsRef, Field};
use car_machine::json::Str;

/// Any other word, and an answer with none, prove neither a delivery nor a refusal.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    Accepted,
    NotStarted,
    Unknown,
}

#[derive(Clone, Copy)]
pub(crate) struct Receipt<'a>(ColumnsRef<'a>);

impl<'a> Receipt<'a> {
    pub(crate) fn of(response: &'a Row) -> Self {
        Self(columns(response))
    }

    pub(crate) fn outcome(self) -> Outcome {
        match self.0.outcome().as_str() {
            Some("accepted") => Outcome::Accepted,
            Some("not_started") => Outcome::NotStarted,
            _ => Outcome::Unknown,
        }
    }

    pub(crate) fn code(self) -> Option<&'a str> {
        self.0.error_code().as_str()
    }

    /// Whether this program itself held the launch back: nothing can have reached Codex.
    pub(crate) fn refused_here(self) -> bool {
        self.outcome() == Outcome::NotStarted
            && matches!(self.code(), Some("local_refusal" | "engine_incompatible"))
    }

    pub(crate) fn queue_id(self) -> Field<'a, &'a Str> {
        self.0.queue_id()
    }

    pub(crate) fn detail(self) -> Option<&'a str> {
        self.0.receipt_detail().as_str()
    }

    /// How the process ended, where that is a number a process can end with.
    pub(crate) fn exit_code(self) -> Option<i64> {
        let code = self.0.exit_code().present();
        code.filter(|code| (0..=255).contains(code))
    }
}
