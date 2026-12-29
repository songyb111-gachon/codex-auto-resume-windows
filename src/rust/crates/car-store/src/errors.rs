//! The store owns four refusal kinds. Reports from other boundaries retain their own family,
//! even when the public class happens to match one of those four kinds.

use car_machine::lax::{DatabaseCause, Fault, FaultKind};
use std::error::Error as _;
use std::fmt;

/// Which of the four `StoreError` classes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// `StoreError`: invalid or unavailable local state; automatic resumes must stop.
    Store,
    /// `UpgradePending`: the state is an older schema and this caller may not migrate it.
    UpgradePending,
    /// `StateFromNewerVersion`: written by a newer version. Never a corruption.
    StateFromNewerVersion,
    /// `RecordSchemaMismatch`: a row has columns this version never wrote.
    RecordSchemaMismatch,
}

impl Kind {
    fn fault_kind(self) -> FaultKind {
        match self {
            Self::Store => FaultKind::Store,
            Self::UpgradePending => FaultKind::UpgradePending,
            Self::StateFromNewerVersion => FaultKind::NewerState,
            Self::RecordSchemaMismatch => FaultKind::RecordSchemaMismatch,
        }
    }

    pub fn class(self) -> &'static str {
        self.fault_kind().class()
    }
}

/// A refusal of the store, or SQLite's own error before the transaction that met it named it.
#[derive(Debug)]
pub enum Error {
    /// One of the four store errors, with its message.
    Store(Kind, String),
    /// Kept until the control opener and its exhaustive matches can migrate together.
    Python(&'static str, String),
    /// Native until the transaction owner has dealt with rollback and commit.
    Sqlite(rusqlite::Error),
}

impl Error {
    /// `StoreError(message)`.
    pub fn store(message: impl Into<String>) -> Error {
        Error::Store(Kind::Store, message.into())
    }

    pub fn reported(class: &'static str, message: impl Into<String>) -> Self {
        Self::Python(class, message.into())
    }

    pub fn typed(kind: FaultKind, message: impl Into<String>) -> Self {
        Self::reported(kind.class(), message)
    }

    pub fn into_fault(self) -> Fault {
        self.into()
    }

    pub fn class(&self) -> &'static str {
        match self {
            Error::Store(kind, _) => kind.class(),
            Self::Python(class, _) => class,
            Self::Sqlite(_) => FaultKind::DatabaseOperation.class(),
        }
    }

    /// `str(exc)`.
    pub fn message(&self) -> String {
        match self {
            Self::Store(_, message) | Self::Python(_, message) => message.clone(),
            Error::Sqlite(error) => error.to_string(),
        }
    }

    fn database_cause(&self) -> DatabaseCause {
        if self.is_busy() {
            DatabaseCause::BusyOrLocked
        } else if self.is_integrity() {
            DatabaseCause::Constraint
        } else {
            DatabaseCause::Other
        }
    }

    /// Borrowed conversion copies a native result code and its original optional message.
    /// Move the error into a fault to retain non-copyable driver errors as well.
    pub fn fault(&self) -> Option<Fault> {
        match self {
            Error::Store(kind, message) => Some(Fault::new(kind.fault_kind(), message.clone())),
            Self::Python(class, message) => Some(Fault::of(class, message.clone())),
            Error::Sqlite(error) => Some(match copy_result(error) {
                Some(source) => Fault::database(self.database_cause(), source),
                None => Fault::database(self.database_cause(), error.to_string()),
            }),
        }
    }

    /// Whether this is one of the store's own errors (`isinstance(exc, StoreError)`).
    pub fn is_store(&self) -> bool {
        matches!(self, Error::Store(..))
    }

    /// The kind, for a store error.
    pub fn kind(&self) -> Option<Kind> {
        match self {
            Error::Store(kind, _) => Some(*kind),
            _ => None,
        }
    }

    pub fn is_busy(&self) -> bool {
        matches!(self, Error::Sqlite(e) if matches!(e.sqlite_error_code(),
            Some(rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked)))
    }

    /// Whether SQLite refused it as a constraint (`sqlite3.IntegrityError`).
    pub fn is_integrity(&self) -> bool {
        matches!(self, Error::Sqlite(rusqlite::Error::SqliteFailure(failure, _))
            if failure.code == rusqlite::ErrorCode::ConstraintViolation)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.class(), self.message())
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Sqlite(source) => Some(source),
            Self::Store(..) | Self::Python(..) => None,
        }
    }
}

impl From<rusqlite::Error> for Error {
    fn from(error: rusqlite::Error) -> Error {
        Error::Sqlite(error)
    }
}

fn copy_result(error: &rusqlite::Error) -> Option<rusqlite::Error> {
    match error {
        rusqlite::Error::SqliteFailure(code, message) => {
            Some(rusqlite::Error::SqliteFailure(*code, message.clone()))
        }
        rusqlite::Error::InvalidParameterName(name) => {
            Some(rusqlite::Error::InvalidParameterName(name.clone()))
        }
        rusqlite::Error::InvalidQuery => Some(rusqlite::Error::InvalidQuery),
        _ => None,
    }
}

impl From<Error> for Fault {
    fn from(error: Error) -> Self {
        let cause = error.database_cause();
        match error {
            Error::Sqlite(source) => Fault::database(cause, source),
            Error::Store(kind, message) => Fault::new(kind.fault_kind(), message),
            Error::Python(class, message) => Fault::of(class, message),
        }
    }
}

impl From<Fault> for Error {
    fn from(fault: Fault) -> Self {
        if let Some(source) = fault
            .source()
            .and_then(|source| source.downcast_ref::<rusqlite::Error>())
            .and_then(copy_result)
        {
            return Error::Sqlite(source);
        }
        let kind = match fault.kind() {
            Some(FaultKind::Store) => Kind::Store,
            Some(FaultKind::UpgradePending) => Kind::UpgradePending,
            Some(FaultKind::NewerState) => Kind::StateFromNewerVersion,
            Some(FaultKind::RecordSchemaMismatch) => Kind::RecordSchemaMismatch,
            _ => return Self::reported(fault.class(), fault.message()),
        };
        Error::Store(kind, fault.message().to_owned())
    }
}

/// The store's result.
pub type Result<T> = std::result::Result<T, Error>;
