use car_machine::lax::{Fault, FaultContext, FaultKind};

/// A capability can report a name outside the shared vocabulary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapabilityFault {
    pub diagnostic: FaultContext<'static>,
    pub cause: Option<String>,
    pub at: Option<String>,
}

impl CapabilityFault {
    /// A failure met at the caller's own place: a file and a line, never a folder.
    #[track_caller]
    pub fn here(diagnostic: impl Into<FaultContext<'static>>) -> Self {
        Self {
            diagnostic: diagnostic.into(),
            cause: None,
            at: Some(place(std::panic::Location::caller())),
        }
    }
}

/// A name a caller supplied, whose kind is known only where the shared vocabulary has it.
impl From<String> for CapabilityFault {
    fn from(class: String) -> Self {
        Self {
            diagnostic: FaultContext::from_external(class, ""),
            cause: None,
            at: None,
        }
    }
}

impl From<&str> for CapabilityFault {
    fn from(class: &str) -> Self {
        class.to_owned().into()
    }
}

fn place(location: &std::panic::Location<'_>) -> String {
    let file = location.file().rsplit(['/', '\\']).next();
    format!("{}:{}", file.unwrap_or_default(), location.line())
}

impl From<Raised> for CapabilityFault {
    fn from(error: Raised) -> Self {
        Self {
            diagnostic: FaultContext::from_external(error.class, ""),
            cause: error.cause,
            at: error.at,
        }
    }
}

impl From<CapabilityFault> for Raised {
    fn from(error: CapabilityFault) -> Self {
        Self {
            class: error.diagnostic.class().to_owned(),
            cause: error.cause,
            at: error.at,
        }
    }
}

/// Database diagnostics share one kind. The runtime also needs the original
/// class for constraint and binding failures.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeFault {
    pub class: &'static str,
    pub diagnostic: Fault,
}

impl From<Fault> for RuntimeFault {
    fn from(diagnostic: Fault) -> Self {
        Self {
            class: diagnostic.class(),
            diagnostic,
        }
    }
}

pub type RuntimeResult<T> = Result<T, RuntimeFault>;
pub type CapabilityResult<T> = Result<T, CapabilityFault>;

/// A hook that raised (Python: any exception out of a capability's code). It costs its own answer and trips its
/// capability (or, kept on, passes it over for that record: K8). `class` is the exception's type, `cause` the type it
/// was raised from and `at` the edition's frames it passed (`file:line function < ...`), as the watcher's log line
/// says them (`runtime._said_raised`); a Rust code says what it knows of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Raised {
    pub class: String,
    pub cause: Option<String>,
    pub at: Option<String>,
}

impl Raised {
    /// Include the cause and place in the watcher log, never the diagnostic message.
    pub fn log_line(&self, capability: &str) -> String {
        use std::fmt::Write;
        let mut line = format!("advanced {capability}: a hook raised {}", self.class);
        if let Some(cause) = &self.cause {
            let _ = write!(line, " (from {cause})");
        }
        if let Some(at) = self.at.as_deref().filter(|at| !at.is_empty()) {
            let _ = write!(line, " at {at}");
        }
        line
    }

    /// An exception of `class`, from nothing, passing no frame of the edition's.
    pub fn new(class: &str) -> Self {
        Self {
            class: class.to_owned(),
            cause: None,
            at: None,
        }
    }

    /// What a code that has no hook at a point raises when asked there (Python's AttributeError).
    pub fn missing() -> Self {
        Self::new(FaultKind::MissingAttribute.class())
    }

    /// An exception of `class` raised at the caller's own place: `at` is Rust's location (`file name:line`) where
    /// the reference's line names its Python frames (`anchor.py:N look`) - the port has none (maintainer 2026-11-30,
    /// DECISIONS.md: test_advanced_window_anchor_state's SaidTests on the amendment list). Never a folder.
    #[track_caller]
    pub fn here(class: &str) -> Self {
        Self {
            class: class.to_owned(),
            cause: None,
            at: Some(place(std::panic::Location::caller())),
        }
    }
}
