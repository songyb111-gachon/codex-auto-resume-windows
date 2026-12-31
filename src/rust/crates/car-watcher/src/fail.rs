//! The watcher logs the fault class and keeps the message for callers.

use car_control::error::{ControlError, Failure};
use car_machine::caught::{Payload, catch, class_of, raised};
use car_machine::lax::FaultKind;
use car_store::errors::Kind;
use car_surface::seam::FailureClass;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Newer {
    State,
    RecordShape,
}

/// A failure's kind and words. The kinds the loop decides by stand apart; the words are kept as they were said.
#[derive(Clone, Debug)]
pub enum Fault {
    Newer {
        kind: Newer,
        message: String,
    },
    Unreadable {
        message: String,
    },
    Store {
        kind: Kind,
        message: String,
    },
    /// With the refusal itself, its code and its sentence, where the control layer let one out.
    Control {
        message: String,
        refusal: Option<ControlError>,
    },
    NotJoined {
        message: String,
    },
    Panic {
        class: FailureClass,
        message: String,
    },
    Named {
        class: FailureClass,
        message: String,
    },
}

impl Fault {
    /// A failure of one of the shared kinds.
    pub fn new(kind: FaultKind, message: impl Into<String>) -> Self {
        let message = message.into();
        match kind {
            FaultKind::NewerState => Self::Newer {
                kind: Newer::State,
                message,
            },
            FaultKind::RecordSchemaMismatch => Self::Newer {
                kind: Newer::RecordShape,
                message,
            },
            FaultKind::Unreadable => Self::Unreadable { message },
            FaultKind::Store => Self::Store {
                kind: Kind::Store,
                message,
            },
            FaultKind::UpgradePending => Self::Store {
                kind: Kind::UpgradePending,
                message,
            },
            FaultKind::Control => Self::Control {
                message,
                refusal: None,
            },
            FaultKind::EngineNotJoined => Self::NotJoined { message },
            kind => Self::Named {
                class: FailureClass::Known(kind),
                message,
            },
        }
    }

    /// One whose class came from another crate as text.
    pub fn named(class: &str, message: impl Into<String>) -> Self {
        match FaultKind::from_class(class) {
            Some(kind) => Self::new(kind, message),
            None => Self::Named {
                class: FailureClass::External(class.into()),
                message: message.into(),
            },
        }
    }

    pub fn class(&self) -> &str {
        let kind = match self {
            Self::Newer { kind, .. } => match kind {
                Newer::State => FaultKind::NewerState,
                Newer::RecordShape => FaultKind::RecordSchemaMismatch,
            },
            Self::Unreadable { .. } => FaultKind::Unreadable,
            Self::Control { .. } => FaultKind::Control,
            Self::NotJoined { .. } => FaultKind::EngineNotJoined,
            Self::Store { kind, .. } => return kind.class(),
            Self::Panic { class, .. } | Self::Named { class, .. } => return class.as_str(),
        };
        kind.class()
    }
    pub fn message(&self) -> &str {
        match self {
            Self::Newer { message, .. }
            | Self::Unreadable { message }
            | Self::Store { message, .. }
            | Self::Control { message, .. }
            | Self::NotJoined { message }
            | Self::Panic { message, .. }
            | Self::Named { message, .. } => message,
        }
    }
    pub fn is_newer(&self) -> bool {
        matches!(self, Self::Newer { .. })
    }
    pub fn is_store_refusal(&self) -> bool {
        matches!(self, Self::Store { .. })
    }

    pub fn of_panic(payload: &Payload) -> Self {
        let message = raised(&**payload)
            .map(|found| found.message.clone())
            .or_else(|| {
                payload
                    .downcast_ref::<&str>()
                    .map(|text| (*text).to_owned())
            })
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_default();
        // A panic carrying a known class must still reach that class's loop branch.
        match Self::named(&class_of(&**payload), message) {
            Self::Named { class, message } => Self::Panic { class, message },
            classified => classified,
        }
    }
}

// As before, two exceptions with the same class and text compare equal whatever raised them.
impl PartialEq for Fault {
    fn eq(&self, other: &Self) -> bool {
        self.class() == other.class() && self.message() == other.message()
    }
}
impl Eq for Fault {}

impl std::fmt::Display for Fault {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.class(), self.message())
    }
}

impl From<car_store::errors::Error> for Fault {
    fn from(error: car_store::errors::Error) -> Fault {
        Fault::named(error.class(), error.message())
    }
}

impl From<Failure> for Fault {
    fn from(error: Failure) -> Fault {
        match error {
            Failure::Control(refused) => Self::Control {
                message: lossy(&refused.message),
                refusal: Some(refused),
            },
            Failure::Other(class) => Fault::named(&class, ""),
        }
    }
}

impl From<car_control::host::Raised> for Fault {
    fn from(error: car_control::host::Raised) -> Fault {
        match error.as_control() {
            Some(refused) => Failure::Control(refused).into(),
            None => Fault::named(&error.class, error.message),
        }
    }
}

impl From<Fault> for car_control::host::Raised {
    fn from(failed: Fault) -> Self {
        match &failed {
            Fault::Control {
                refusal: Some(refused),
                ..
            } => Self::control(refused),
            _ => Self::new(failed.class(), failed.message()),
        }
    }
}

/// A result of the watcher's own.
pub type Res<T> = Result<T, Fault>;

/// `try: body() except Exception`: the body's own error, or a panic read as the exception it stands for (D15).
pub fn guarded<T>(body: impl FnOnce() -> Res<T>) -> Res<T> {
    match catch(body) {
        Ok(result) => result,
        Err(payload) => Err(Fault::of_panic(&payload)),
    }
}

/// The body, any panic in it caught and dropped: a thread's or a callback's last word (D15).
pub fn quietly(body: impl FnOnce()) {
    let _ = catch(body);
}

/// A Python `str` as Rust text, a surrogate as U+FFFD.
pub fn lossy(text: &car_machine::json::Str) -> String {
    text.code_points()
        .map(|point| char::from_u32(point).unwrap_or('\u{fffd}'))
        .collect()
}
