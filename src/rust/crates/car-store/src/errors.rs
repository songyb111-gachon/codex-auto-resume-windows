//! What the store refuses with (store/errors.py).
//!
//! Four, and each is a different answer: the state is unreadable, it belongs to a newer release, an
//! older one still owns it, or a row is not shaped the way this release writes rows. Python raises each
//! as its own class, all four `StoreError`s; the control layer maps them to its error codes, so the class
//! is kept here as a [`Kind`], with the message word for word.
//!
//! Beside them, the few Python exceptions the store lets through unwrapped - a `ValueError` for an
//! argument outside a closed list, an `OverflowError` for an `int` too large to be a time - as
//! [`Error::Python`], named by their class.

use car_machine::lax::{DatabaseCause, Fault};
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
    /// The Python class name.
    pub fn class(self) -> &'static str {
        match self {
            Kind::Store => "StoreError",
            Kind::UpgradePending => "UpgradePending",
            Kind::StateFromNewerVersion => "StateFromNewerVersion",
            Kind::RecordSchemaMismatch => "RecordSchemaMismatch",
        }
    }
}

/// A refusal of the store, or SQLite's own error before the transaction that met it named it.
#[derive(Debug)]
pub enum Error {
    /// One of the four store errors, with its message.
    Store(Kind, String),
    /// A Python exception the store does not wrap: its class name and message.
    Python(&'static str, String),
    /// SQLite's error, inside the store only: every way out turns it into a `StoreError` with the
    /// sentence Python's store gives at that place.
    Sqlite(rusqlite::Error),
}

impl Error {
    /// `StoreError(message)`.
    pub fn store(message: impl Into<String>) -> Error {
        Error::Store(Kind::Store, message.into())
    }

    /// The Python class name the reference raises for this.
    pub fn class(&self) -> &'static str {
        match self {
            Error::Store(kind, _) => kind.class(),
            Error::Python(class, _) => class,
            Error::Sqlite(_) => "OperationalError",
        }
    }

    /// `str(exc)`.
    pub fn message(&self) -> String {
        match self {
            Error::Store(_, message) | Error::Python(_, message) => message.clone(),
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
            Error::Store(kind, message) => Some(Fault::of(kind.class(), message.clone())),
            Error::Python(class, message) => Some(Fault::of(class, message.clone())),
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

impl std::error::Error for Error {}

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
        rusqlite::Error::InvalidQuery => Some(rusqlite::Error::InvalidQuery),
        _ => None,
    }
}

impl From<Error> for Fault {
    fn from(error: Error) -> Self {
        let cause = error.database_cause();
        match error {
            Error::Sqlite(source) => Fault::database(cause, source),
            Error::Store(kind, message) => Fault::of(kind.class(), message),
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
        let kind = match fault.class() {
            "StoreError" => Kind::Store,
            "UpgradePending" => Kind::UpgradePending,
            "StateFromNewerVersion" => Kind::StateFromNewerVersion,
            "RecordSchemaMismatch" => Kind::RecordSchemaMismatch,
            class => return Error::Python(class, fault.message().to_owned()),
        };
        Error::Store(kind, fault.message().to_owned())
    }
}

/// The store's result.
pub type Result<T> = std::result::Result<T, Error>;
