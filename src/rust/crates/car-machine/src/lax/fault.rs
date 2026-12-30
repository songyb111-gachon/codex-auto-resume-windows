use std::borrow::Cow;
use std::error::Error;
use std::fmt;
use std::sync::Arc;

// One list for both directions. Every outside name stands whole, so a search for it finds this place.
macro_rules! fault_classes {
    ($($kind:ident => $class:literal,)*) => {
        /// A shared failure whose public class has a single established spelling.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum FaultKind {
            $($kind,)*
        }

        impl FaultKind {
            pub const fn class(self) -> &'static str {
                match self {
                    $(Self::$kind => $class,)*
                }
            }

            pub fn from_class(class: &str) -> Option<Self> {
                match class {
                    $($class => Some(Self::$kind),)*
                    _ => None,
                }
            }
        }
    };
}

fault_classes! {
    MissingField => "KeyError",
    MissingAttribute => "AttributeError",
    WrongKind => "TypeError",
    InvalidValue => "ValueError",
    OutOfBounds => "IndexError",
    NumberOverflow => "OverflowError",
    NestingLimit => "RecursionError",
    Encoding => "UnicodeEncodeError",
    Decoding => "UnicodeDecodeError",
    InvalidJson => "JSONDecodeError",
    Io => "OSError",
    PermissionDenied => "PermissionError",
    FileNotFound => "FileNotFoundError",
    Database => "DatabaseError",
    DatabaseOperation => "OperationalError",
    Runtime => "RuntimeError",
    Store => "StoreError",
    State => "StateError",
    Adapter => "AdapterError",
    Configuration => "ConfigError",
    Settings => "SettingsError",
    Control => "ControlError",
    UpgradePending => "UpgradePending",
    RecordSchemaMismatch => "RecordSchemaMismatch",
    NewerState => "StateFromNewerVersion",
    EngineNotJoined => "EngineNotJoined",
    Unreadable => "Unreadable",
    Unavailable => "Unavailable",
    UnexpectedPanic => "Exception",
}

/// Only an unrecognized name retains the caller's original storage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class<S> {
    Known(FaultKind),
    External(S),
}

impl<S: AsRef<str>> Class<S> {
    fn parse(class: S) -> Self {
        match FaultKind::from_class(class.as_ref()) {
            Some(kind) => Self::Known(kind),
            None => Self::External(class),
        }
    }

    fn kind(&self) -> Option<FaultKind> {
        match self {
            Self::Known(kind) => Some(*kind),
            Self::External(_) => None,
        }
    }
}

/// Where a boundary still answers with the word alone, `?` gives it the word.
impl From<FaultKind> for &'static str {
    fn from(kind: FaultKind) -> Self {
        kind.class()
    }
}

/// The decisions available before a database operation is translated to a public refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatabaseCause {
    BusyOrLocked,
    Constraint,
    Other,
}

/// A single native failure shared by clones. Its diagnostic is never appended to the message.
#[derive(Clone)]
struct DatabaseFailure {
    cause: DatabaseCause,
    source: Arc<dyn Error + Send + Sync>,
}

impl PartialEq for DatabaseFailure {
    fn eq(&self, other: &Self) -> bool {
        self.cause == other.cause
    }
}
impl Eq for DatabaseFailure {}

/// A failure with a stable class name and its original diagnostic text.
#[derive(Clone, PartialEq, Eq)]
pub struct Fault {
    class: Class<&'static str>,
    message: String,
    database: Option<DatabaseFailure>,
}

impl Fault {
    /// Preserve one source at the database boundary. A clone shares that source.
    pub fn database(cause: DatabaseCause, source: impl Into<Box<dyn Error + Send + Sync>>) -> Self {
        let source = source.into();
        let mut fault = Self::new(FaultKind::DatabaseOperation, source.to_string());
        fault.database = Some(DatabaseFailure {
            cause,
            source: Arc::from(source),
        });
        fault
    }

    pub fn database_cause(&self) -> Option<DatabaseCause> {
        self.database.as_ref().map(|db| db.cause)
    }

    pub fn new(kind: FaultKind, message: impl Into<String>) -> Self {
        Self {
            class: Class::Known(kind),
            message: message.into(),
            database: None,
        }
    }

    /// Accept an existing static class, including names outside the shared set.
    pub fn of(class: &'static str, message: impl Into<String>) -> Self {
        Self {
            class: Class::parse(class),
            message: message.into(),
            database: None,
        }
    }

    pub fn from_class(class: &'static str) -> Self {
        Self::of(class, String::new())
    }

    pub fn kind(&self) -> Option<FaultKind> {
        self.class.kind()
    }

    pub fn class(&self) -> &'static str {
        match self.class {
            Class::Known(kind) => kind.class(),
            Class::External(class) => class,
        }
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn context(&self) -> FaultContext<'_> {
        FaultContext {
            class: match self.class {
                Class::Known(kind) => Class::Known(kind),
                Class::External(class) => Class::External(Cow::Borrowed(class)),
            },
            message: Cow::Borrowed(&self.message),
            database: self.database.as_ref(),
        }
    }
}

impl From<&'static str> for Fault {
    fn from(class: &'static str) -> Self {
        Self::from_class(class)
    }
}

impl fmt::Debug for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Fault")
            .field("class", &self.class())
            .field("message", &self.message)
            .finish()
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.context().fmt(formatter)
    }
}

impl Error for Fault {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.database
            .as_ref()
            .map(|db| db.source.as_ref() as &dyn Error)
    }
}

/// A diagnostic at a boundary, borrowing its text or taking ownership of supplied strings.
#[derive(Clone, PartialEq, Eq)]
pub struct FaultContext<'a> {
    class: Class<Cow<'a, str>>,
    message: Cow<'a, str>,
    database: Option<&'a DatabaseFailure>,
}

impl fmt::Debug for FaultContext<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FaultContext")
            .field("class", &self.class)
            .field("message", &self.message)
            .finish()
    }
}

impl Error for FaultContext<'_> {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.database.map(|db| db.source.as_ref() as &dyn Error)
    }
}

impl<'a> FaultContext<'a> {
    pub fn database_cause(&self) -> Option<DatabaseCause> {
        self.database.map(|db| db.cause)
    }

    pub fn new(kind: FaultKind, message: impl Into<Cow<'a, str>>) -> Self {
        Self {
            class: Class::Known(kind),
            message: message.into(),
            database: None,
        }
    }

    pub fn from_external(class: impl Into<Cow<'a, str>>, message: impl Into<Cow<'a, str>>) -> Self {
        Self {
            class: Class::parse(class.into()),
            message: message.into(),
            database: None,
        }
    }

    pub fn kind(&self) -> Option<FaultKind> {
        self.class.kind()
    }

    pub fn class(&self) -> &str {
        match &self.class {
            Class::Known(kind) => kind.class(),
            Class::External(class) => class,
        }
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for FaultContext<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.message() {
            "" => formatter.write_str(self.class()),
            message => write!(formatter, "{}: {message}", self.class()),
        }
    }
}
