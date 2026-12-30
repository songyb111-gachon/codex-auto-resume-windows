//! What a probe or a seam of a measurement fails with, and what each of its callers makes of it.

use car_adv_machine::raised::CapabilityFault;
use car_machine::json::{Str, Value};
use car_machine::lax::{FaultContext, FaultKind};

use crate::codex::session::SessionError;
use crate::evidence::Fault;
use crate::vocabulary::Measurement;

/// A failure out of a probe or a seam, by what the reference does with it.
#[derive(Clone, Debug, PartialEq)]
pub enum ProbeFault {
    /// `AdapterError` and its subclasses: `class` is the class's name, `method` the attribute a `RefusedByCodex`
    /// carries (`hasattr(exc, "method")`), `code` its `code`.
    Adapter {
        class: String,
        method: Option<String>,
        code: Value,
    },
    /// `EvidenceUnavailable(reason)`.
    Unavailable(&'static str),
    /// `SessionRefused`.
    Refused,
    /// `EvidenceError` (evidence.build/write) or another error class out of them.
    Evidence(Fault),
    /// Any other failure, with what is known of its kind, its cause and its place: it leaves `run()`.
    Other(CapabilityFault),
    /// A probe that is not ported.
    Unported(Measurement),
}

/// The name an unread history has outside.
const TURNS_UNAVAILABLE: &str = "TurnsUnavailable";

impl ProbeFault {
    pub fn class(&self) -> String {
        match self {
            ProbeFault::Adapter { class, .. } => class.clone(),
            ProbeFault::Unavailable(_) => "EvidenceUnavailable".into(),
            ProbeFault::Refused => "SessionRefused".into(),
            ProbeFault::Evidence(fault) => fault.class().into(),
            ProbeFault::Other(fault) => fault.diagnostic.class().into(),
            ProbeFault::Unported(_) => "NotPorted".into(),
        }
    }

    pub(super) fn is_adapter(&self) -> bool {
        matches!(self, ProbeFault::Adapter { .. })
    }

    /// `except (AdapterError, SessionRefused, OSError)` (MAL's read).
    pub(super) fn is_read_failure(&self) -> bool {
        match self {
            ProbeFault::Adapter { .. } | ProbeFault::Refused => true,
            ProbeFault::Other(fault) if fault.diagnostic.class() == "TimeoutError" => true,
            _ => self.is(&[
                FaultKind::Io,
                FaultKind::FileNotFound,
                FaultKind::PermissionDenied,
            ]),
        }
    }

    /// A failure of one kind, at the caller's place.
    #[track_caller]
    pub fn of(kind: FaultKind) -> ProbeFault {
        ProbeFault::Other(CapabilityFault::here(FaultContext::new(kind, "")))
    }

    /// A file or a folder that could not be read or written, with what Windows said.
    #[track_caller]
    pub fn io<E: std::fmt::Display>(error: E) -> ProbeFault {
        let said = error.to_string();
        ProbeFault::Other(CapabilityFault::here(FaultContext::new(
            FaultKind::Io,
            said,
        )))
    }

    /// Whether it is a failure of one of `kinds`.
    pub(super) fn is(&self, kinds: &[FaultKind]) -> bool {
        matches!(self, ProbeFault::Other(fault) if fault.diagnostic.kind().is_some_and(|kind| kinds.contains(&kind)))
    }

    /// `except (TurnsUnavailable, OSError, ValueError)`: a look for one conversation's file that did not succeed.
    pub(super) fn is_failed_look(&self) -> bool {
        self.is_unread_history()
            || self.is(&[
                FaultKind::Io,
                FaultKind::InvalidValue,
                FaultKind::Decoding,
                FaultKind::FileNotFound,
                FaultKind::PermissionDenied,
            ])
    }

    /// Whether Codex's history could not be read, the one failure a look at it reports instead of ending with.
    pub(super) fn is_unread_history(&self) -> bool {
        matches!(self, ProbeFault::Other(fault) if fault.diagnostic.class() == TURNS_UNAVAILABLE)
    }
}

/// A read of Codex's databases that did not answer, as the reference raises it: `TurnsUnavailable` (what
/// `except TurnsUnavailable` catches) or the class it lets out.
impl From<crate::codex::turns::Failure> for ProbeFault {
    #[track_caller]
    fn from(failure: crate::codex::turns::Failure) -> Self {
        use crate::codex::turns::Failure;
        let said = match failure {
            Failure::Unavailable(reason) => FaultContext::from_external(TURNS_UNAVAILABLE, reason),
            Failure::Raised(class) => FaultContext::from_external(class, ""),
        };
        ProbeFault::Other(CapabilityFault::here(said))
    }
}

impl From<SessionError> for ProbeFault {
    fn from(error: SessionError) -> Self {
        match error {
            SessionError::Refused => ProbeFault::Refused,
            SessionError::Adapter(code) => ProbeFault::Adapter {
                class: "AdapterError".into(),
                method: None,
                code: Value::Str(Str::new(code)),
            },
            SessionError::ByCodex { method, code } => ProbeFault::Adapter {
                class: "RefusedByCodex".into(),
                method: Some(method),
                code: code.map_or(Value::Null, Value::from),
            },
            SessionError::Raised(class) => ProbeFault::Other(class.into()),
        }
    }
}

pub type Res<T> = Result<T, ProbeFault>;
