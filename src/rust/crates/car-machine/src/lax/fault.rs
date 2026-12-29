use std::borrow::Cow;
use std::fmt;

// Generate both directions from the same spellings. Each group shares a class suffix.
macro_rules! fault_classes {
    ($($suffix:literal { $($kind:ident => $stem:literal,)* })*) => {
        /// A shared failure whose public class has a single established spelling.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum FaultKind {
            $($($kind,)*)*
        }

        impl FaultKind {
            pub const fn class(self) -> &'static str {
                match self {
                    $($(Self::$kind => concat!($stem, $suffix),)*)*
                }
            }

            pub fn from_class(class: &str) -> Option<Self> {
                match class {
                    $($(concat!($stem, $suffix) => Some(Self::$kind),)*)*
                    _ => None,
                }
            }
        }
    };
}

fault_classes! {
    "Error" {
        MissingField => "Key",
        MissingAttribute => "Attribute",
        WrongKind => "Type",
        InvalidValue => "Value",
        OutOfBounds => "Index",
        NumberOverflow => "Overflow",
        NestingLimit => "Recursion",
        Encoding => "UnicodeEncode",
        Decoding => "UnicodeDecode",
        InvalidJson => "JSONDecode",
        Io => "OS",
        PermissionDenied => "Permission",
        FileNotFound => "FileNotFound",
        Database => "Database",
        DatabaseOperation => "Operational",
        Runtime => "Runtime",
        Store => "Store",
        State => "State",
        Adapter => "Adapter",
        Configuration => "Config",
        Settings => "Settings",
        Control => "Control",
    }
    "" {
        UpgradePending => "UpgradePending",
        RecordSchemaMismatch => "RecordSchemaMismatch",
        NewerState => "StateFromNewerVersion",
        EngineNotJoined => "EngineNotJoined",
        Unreadable => "Unreadable",
        Unavailable => "Unavailable",
        UnexpectedPanic => "Exception",
    }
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

/// A failure with a stable class name and its original diagnostic text.
#[derive(Clone, PartialEq, Eq)]
pub struct Fault {
    class: Class<&'static str>,
    message: String,
}

impl Fault {
    pub fn new(kind: FaultKind, message: impl Into<String>) -> Self {
        Self {
            class: Class::Known(kind),
            message: message.into(),
        }
    }

    /// Accept an existing static class, including names outside the shared set.
    pub fn of(class: &'static str, message: impl Into<String>) -> Self {
        Self {
            class: Class::parse(class),
            message: message.into(),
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

impl std::error::Error for Fault {}

/// A diagnostic at a boundary, borrowing its text or taking ownership of supplied strings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FaultContext<'a> {
    class: Class<Cow<'a, str>>,
    message: Cow<'a, str>,
}

impl<'a> FaultContext<'a> {
    pub fn new(kind: FaultKind, message: impl Into<Cow<'a, str>>) -> Self {
        Self {
            class: Class::Known(kind),
            message: message.into(),
        }
    }

    pub fn from_external(class: impl Into<Cow<'a, str>>, message: impl Into<Cow<'a, str>>) -> Self {
        Self {
            class: Class::parse(class.into()),
            message: message.into(),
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
