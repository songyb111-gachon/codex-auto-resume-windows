//! Evidence about the latest turn. Only a verified structural status can
//! rule a turn out. There is no measured positive signature yet. What
//! `cloud_time` finds is another answer: it goes by the time, not by a reason.

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Decision {
    OrdinaryLimit,
    /// The last activity fell in the time usage was used up. No reason was read.
    LimitByTime,
    DifferentFailure,
    PersonStopped,
    Active,
    Completed,
    #[default]
    InsufficientEvidence,
}

impl Decision {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OrdinaryLimit => "ordinary_limit",
            Self::LimitByTime => "limit_by_time",
            Self::DifferentFailure => "different_failure",
            Self::PersonStopped => "person_stopped",
            Self::Active => "active",
            Self::Completed => "completed",
            Self::InsufficientEvidence => "insufficient_evidence",
        }
    }
}

/// Borrow untrusted text only for the duration of the check. Never log it.
#[derive(Default)]
pub enum Latest<'a> {
    #[default]
    Unknown,
    Running,
    Finished,
    Cancelled,
    Interrupted,
    Approval,
    SignIn,
    SpendCap,
    CreditsDepleted,
    Failed,
    FailedDuringBlock,
    OwnAttempt,
    Error(&'a str),
    Title(&'a str),
    Directory(&'a str),
    Message(&'a str),
    Response(&'a str),
}

pub fn classify(input: Latest<'_>) -> Decision {
    use Latest::*;
    match input {
        Running => Decision::Active,
        Finished => Decision::Completed,
        Interrupted | Cancelled => Decision::PersonStopped,
        Approval | SignIn | SpendCap | CreditsDepleted => Decision::DifferentFailure,
        // The observed turn.failed had only a message. The list exposed
        // an update time, never the cause of a stop inside a running turn.
        Unknown | Failed | FailedDuringBlock | OwnAttempt | Error(_) | Title(_) | Directory(_)
        | Message(_) | Response(_) => Decision::InsufficientEvidence,
    }
}
