//! Every way this layer refuses, and the two ways it reads an identity.
//!
//! A [`ControlError`] is a refusal somebody can act on: the English sentence a command line prints and a stable code a
//! front end puts in its own language. Everything else that goes wrong in a call is [`Failure::Other`], which the
//! bridge answers with one general refusal and no detail.

use car_machine::domain::ids;
use car_machine::json::{Str, Value};
use car_machine::lax::{Fault, FaultKind};

/// The code for a refusal with nothing more specific to say.
pub const FALLBACK_CODE: &str = "request_failed";
/// The most a budget may be given back.
pub const MAX_BUDGET_RESETS: i64 = car_store::actions::MAX_BUDGET_RESETS;

/// A refusal, and the code a front end knows it by.
#[derive(Clone, Debug, PartialEq)]
pub struct ControlError {
    /// The sentence. One that carries a setting's name keeps it whole, whatever characters it has.
    pub message: Str,
    pub code: String,
}

impl ControlError {
    pub fn new(message: impl Into<Str>, code: &str) -> ControlError {
        ControlError {
            message: message.into(),
            code: car_machine::vocab_gen::domain_vocabulary::ErrorCode::parse(code)
                .map_or(FALLBACK_CODE, |known| known.as_str())
                .to_owned(),
        }
    }

    /// A refusal under the fallback code.
    pub fn plain(message: impl Into<Str>) -> ControlError {
        ControlError::new(message, FALLBACK_CODE)
    }
}

#[test]
fn a_front_end_never_gets_an_unregistered_refusal_code() {
    assert_eq!(ControlError::new("busy", "state_busy").code, "state_busy");
    for unknown in ["", "unregistered_value", "failure\nextra"] {
        assert_eq!(ControlError::new("failed", unknown).code, FALLBACK_CODE);
    }
}

/// What leaves a call of this layer: its own refusal, or another failure by its name.
#[derive(Clone, Debug, PartialEq)]
pub enum Failure {
    Control(ControlError),
    /// Any other failure, under the name the rest of the product knows it by ([`FaultKind::class`]). Made from a
    /// kind or a fault, never from a name written out; the name is text for the callers that carry it on.
    Other(String),
}

impl Failure {
    /// The failure of `kind`, under the name the other parts of the product know it by.
    pub fn of(kind: FaultKind) -> Failure {
        Failure::Other(kind.class().to_owned())
    }

    /// Which of the shared kinds this is. A refusal of this layer, and a failure named by nobody here, is None.
    pub fn kind(&self) -> Option<FaultKind> {
        match self {
            Failure::Control(_) => None,
            Failure::Other(class) => FaultKind::from_class(class),
        }
    }
}

/// Only the failure's name leaves this layer; what it said stays where it happened.
impl From<Fault> for Failure {
    fn from(fault: Fault) -> Failure {
        Failure::Other(fault.class().to_owned())
    }
}

/// A calculation of another crate says only which failure it met.
impl From<&'static str> for Failure {
    fn from(class: &'static str) -> Failure {
        Fault::from_class(class).into()
    }
}

impl From<ControlError> for Failure {
    fn from(error: ControlError) -> Failure {
        Failure::Control(error)
    }
}

pub type Res<T> = Result<T, Failure>;

/// The refusal `message`, under `code`.
pub fn refuse<T>(message: impl Into<Str>, code: &str) -> Res<T> {
    Err(Failure::Control(ControlError::new(message, code)))
}

/// What the store says when it refuses, as the sentence and the code (`_REFUSALS_*`): `(detail, sentence, code)`.
pub type Refusals = &'static [(Option<&'static str>, &'static str, &'static str)];

/// `_REFUSALS_RESTORE`.
pub const REFUSALS_RESTORE: Refusals = &[
    (
        Some("not_exhausted"),
        "that recovery has not been exhausted",
        "not_exhausted",
    ),
    (
        Some("finished"),
        "that recovery has already finished",
        "already_finished",
    ),
    (
        Some("cancel_requested"),
        "that recovery was cancelled",
        "cancel_requested",
    ),
    (
        Some("possibly_sent"),
        "that recovery may already have been sent",
        "possibly_sent",
    ),
    (
        Some("reset_limit"),
        "its budget was already reset %d times; continue this task in Codex yourself",
        "reset_limit",
    ),
    (
        Some("unknown_record"),
        "no such interruption",
        "no_such_interruption",
    ),
    (None, "that recovery cannot be continued", "cannot_continue"),
];

/// `_REFUSALS_RETRY`.
pub const REFUSALS_RETRY: Refusals = &[
    (
        Some("finished"),
        "that recovery has already finished",
        "already_finished",
    ),
    (
        Some("cancel_requested"),
        "that recovery was cancelled",
        "cancel_requested",
    ),
    (
        Some("claimed"),
        "that recovery is being sent now",
        "being_sent",
    ),
    (
        Some("in_flight"),
        "that recovery is already in Codex",
        "in_flight",
    ),
    (
        Some("observing"),
        "that recovery is already running in Codex",
        "observing",
    ),
    (
        Some("unknown_record"),
        "no such interruption",
        "no_such_interruption",
    ),
    (
        None,
        "that recovery cannot be checked now",
        "cannot_check_now",
    ),
];

/// `_REFUSALS_POSTPONE`: `_BOUND` and its own.
pub const REFUSALS_POSTPONE: Refusals = &[
    (
        Some("unknown_record"),
        "no such interruption",
        "no_such_interruption",
    ),
    (
        Some("thread_mismatch"),
        "that recovery belongs to a different conversation",
        "thread_mismatch",
    ),
    (
        Some("finished"),
        "that recovery has already finished",
        "already_finished",
    ),
    (
        Some("cancel_requested"),
        "that recovery was cancelled",
        "cancel_requested",
    ),
    (
        Some("claimed"),
        "that recovery is being sent now",
        "being_sent",
    ),
    (
        Some("in_flight"),
        "that recovery is already in Codex",
        "in_flight",
    ),
    (
        Some("observing"),
        "that recovery is already running in Codex",
        "observing",
    ),
    (
        Some("invalid_time"),
        "that is not a time to postpone a recovery to",
        "invalid_time",
    ),
    (
        Some("not_later"),
        "a recovery can only be postponed to a later time",
        "not_later",
    ),
    (
        Some("too_far"),
        "a recovery can be postponed by a week at most",
        "too_far",
    ),
    (None, "the request could not be completed", "request_failed"),
];

/// `_REFUSALS_RELEASE`.
pub const REFUSALS_RELEASE: Refusals = &[
    (
        Some("unknown_record"),
        "no such interruption",
        "no_such_interruption",
    ),
    (
        Some("thread_mismatch"),
        "that recovery belongs to a different conversation",
        "thread_mismatch",
    ),
    (
        Some("finished"),
        "that recovery has already finished",
        "already_finished",
    ),
    (
        Some("cancel_requested"),
        "that recovery was cancelled",
        "cancel_requested",
    ),
    (
        Some("not_held"),
        "that recovery is not waiting for you",
        "not_held",
    ),
    (None, "that recovery cannot be continued", "cannot_continue"),
];

/// `_REFUSALS_UNPOSTPONE`.
pub const REFUSALS_UNPOSTPONE: Refusals = &[
    (
        Some("unknown_record"),
        "no such interruption",
        "no_such_interruption",
    ),
    (
        Some("thread_mismatch"),
        "that recovery belongs to a different conversation",
        "thread_mismatch",
    ),
    (
        Some("finished"),
        "that recovery has already finished",
        "already_finished",
    ),
    (
        Some("cancel_requested"),
        "that recovery was cancelled",
        "cancel_requested",
    ),
    (
        Some("claimed"),
        "that recovery is being sent now",
        "being_sent",
    ),
    (
        Some("in_flight"),
        "that recovery is already in Codex",
        "in_flight",
    ),
    (
        Some("observing"),
        "that recovery is already running in Codex",
        "observing",
    ),
    (
        Some("not_postponed"),
        "that recovery has no postponement of yours to take away",
        "not_postponed",
    ),
    (None, "the request could not be completed", "request_failed"),
];

/// `_refusal(table, detail)`: the sentence and the code for what the store refused, or the table's last resort.
pub fn refusal(table: Refusals, detail: Option<&str>) -> (String, &'static str) {
    let (_, message, code) = table
        .iter()
        .find(|entry| detail.is_some() && entry.0 == detail)
        .or_else(|| table.iter().find(|entry| entry.0.is_none()))
        .expect("every table ends in its last resort");
    (message.replace("%d", &MAX_BUDGET_RESETS.to_string()), code)
}

/// Why the store turned a person's request down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    UnknownRecord,
    ThreadMismatch,
    Finished,
    CancelRequested,
    Claimed,
    InFlight,
    Observing,
    InvalidTime,
    NotLater,
    TooFar,
    NotPostponed,
    NotHeld,
    NotExhausted,
    PossiblySent,
    ResetLimit,
}

impl Refused {
    /// The reason in the store's answer. A word of no reason known here is None: the action's last resort.
    pub fn read(detail: &Value) -> Option<Refused> {
        let Value::Str(word) = detail else {
            return None;
        };
        Some(match word.as_str()? {
            "unknown_record" => Refused::UnknownRecord,
            "thread_mismatch" => Refused::ThreadMismatch,
            "finished" => Refused::Finished,
            "cancel_requested" => Refused::CancelRequested,
            "claimed" => Refused::Claimed,
            "in_flight" => Refused::InFlight,
            "observing" => Refused::Observing,
            "invalid_time" => Refused::InvalidTime,
            "not_later" => Refused::NotLater,
            "too_far" => Refused::TooFar,
            "not_postponed" => Refused::NotPostponed,
            "not_held" => Refused::NotHeld,
            "not_exhausted" => Refused::NotExhausted,
            "possibly_sent" => Refused::PossiblySent,
            "reset_limit" => Refused::ResetLimit,
            _ => return None,
        })
    }

    /// The sentence and the code a front end is told.
    const fn told(self) -> (&'static str, &'static str) {
        match self {
            Refused::UnknownRecord => ("no such interruption", "no_such_interruption"),
            Refused::ThreadMismatch => (
                "that recovery belongs to a different conversation",
                "thread_mismatch",
            ),
            Refused::Finished => ("that recovery has already finished", "already_finished"),
            Refused::CancelRequested => ("that recovery was cancelled", "cancel_requested"),
            Refused::Claimed => ("that recovery is being sent now", "being_sent"),
            Refused::InFlight => ("that recovery is already in Codex", "in_flight"),
            Refused::Observing => ("that recovery is already running in Codex", "observing"),
            Refused::InvalidTime => (
                "that is not a time to postpone a recovery to",
                "invalid_time",
            ),
            Refused::NotLater => (
                "a recovery can only be postponed to a later time",
                "not_later",
            ),
            Refused::TooFar => ("a recovery can be postponed by a week at most", "too_far"),
            Refused::NotPostponed => (
                "that recovery has no postponement of yours to take away",
                "not_postponed",
            ),
            Refused::NotHeld => ("that recovery is not waiting for you", "not_held"),
            Refused::NotExhausted => ("that recovery has not been exhausted", "not_exhausted"),
            Refused::PossiblySent => ("that recovery may already have been sent", "possibly_sent"),
            Refused::ResetLimit => (
                "its budget was already reset %d times; continue this task in Codex yourself",
                "reset_limit",
            ),
        }
    }
}

impl From<Refused> for Failure {
    fn from(why: Refused) -> Failure {
        let (sentence, code) = why.told();
        Failure::Control(ControlError::new(
            sentence.replace("%d", &MAX_BUDGET_RESETS.to_string()),
            code,
        ))
    }
}

/// What a person asked the store to do with one recovery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Restore,
    Retry,
    Postpone,
    Unpostpone,
    Release,
}

impl Asked {
    /// The reasons this action has words for.
    const fn reasons(self) -> &'static [Refused] {
        use Refused::*;
        match self {
            Asked::Restore => &[
                NotExhausted,
                Finished,
                CancelRequested,
                PossiblySent,
                ResetLimit,
                UnknownRecord,
            ],
            Asked::Retry => &[
                Finished,
                CancelRequested,
                Claimed,
                InFlight,
                Observing,
                UnknownRecord,
            ],
            Asked::Postpone => &[
                UnknownRecord,
                ThreadMismatch,
                Finished,
                CancelRequested,
                Claimed,
                InFlight,
                Observing,
                InvalidTime,
                NotLater,
                TooFar,
            ],
            Asked::Unpostpone => &[
                UnknownRecord,
                ThreadMismatch,
                Finished,
                CancelRequested,
                Claimed,
                InFlight,
                Observing,
                NotPostponed,
            ],
            Asked::Release => &[
                UnknownRecord,
                ThreadMismatch,
                Finished,
                CancelRequested,
                NotHeld,
            ],
        }
    }

    /// The refusal for `why`, or this action's last resort where it has no words for it.
    pub fn refused(self, why: Option<Refused>) -> Failure {
        if let Some(why) = why.filter(|why| self.reasons().contains(why)) {
            return why.into();
        }
        let (sentence, code) = match self {
            Asked::Restore | Asked::Release => {
                ("that recovery cannot be continued", "cannot_continue")
            }
            Asked::Retry => ("that recovery cannot be checked now", "cannot_check_now"),
            Asked::Postpone | Asked::Unpostpone => {
                ("the request could not be completed", FALLBACK_CODE)
            }
        };
        Failure::Control(ControlError::new(sentence, code))
    }
}

/// Interruption ids are opaque lowercase hex; nothing else addresses a record. A value that is no text is read as the
/// text it is written as, and a missing or empty one as the empty text.
pub fn interruption_id(value: &Value) -> Res<String> {
    let text = if car_machine::pyval::truthy(value) {
        car_machine::pytext::py_str(value)
    } else {
        String::new()
    };
    match ids::read_interruption_id(&text) {
        Some(key) => Ok(key),
        None => refuse("invalid interruption id", "invalid_id"),
    }
}

/// Any value, read as its text, that is a thread id; a UUID written another way is refused
/// with a sentence saying so.
pub fn thread_id(value: &Value) -> Res<String> {
    match ids::uuid_problem(value, true) {
        Some(problem) if problem == car_machine::vocab_gen::domain_ids::MALFORMED => {
            refuse("thread id must be a canonical UUID", "invalid_thread_id")
        }
        Some(_) => refuse(
            "thread id must be lowercase canonical UUID text",
            "invalid_thread_id",
        ),
        None => Ok(car_machine::pytext::py_str(value)),
    }
}

/// A Windows error as every log and answer of this product writes it: `[WinError 2] The system cannot find the file
/// specified`, the message's trailing full stop and line break taken away.
pub fn os_error_text(error: &std::io::Error) -> String {
    match error.raw_os_error() {
        Some(code) => {
            let text = error.to_string();
            let message = text
                .rsplit_once(" (os error ")
                .map_or(text.as_str(), |(head, _)| head);
            format!(
                "[WinError {code}] {}",
                message.trim_end_matches(['.', '\r', '\n', ' '])
            )
        }
        None => error.to_string(),
    }
}
