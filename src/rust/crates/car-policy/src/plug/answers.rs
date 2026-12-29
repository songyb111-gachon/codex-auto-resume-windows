//! Answers accepted at each point. Rejection is a decline, never a hook failure.
use car_machine::domain::newtypes::ThreadId;
use car_machine::domain::record::{Record, RecordRef};
use car_machine::json::Value::{self, Array, Null, Object, Str as Text};
use car_machine::json::{Map, Str};
use car_machine::lax::Fault;

use super::{Alternative, Answer, Route, SessionKind, Widening, hands};

macro_rules! decision {
    ($name:ident { $($word:ident),* }) => {
        #[derive(Clone,Copy,Debug,PartialEq,Eq)]
        pub enum $name {$($word),*}
        impl TryFrom<Alternative> for $name {
            type Error=Alternative;
            fn try_from(word:Alternative)->Result<Self,Self::Error>{
                match word {
                    $(Alternative::$word => Ok(Self::$word),)*
                    _=>Err(word),
                }
            }
        }
        impl From<$name> for Alternative {
            fn from(value:$name)->Self {
                match value { $($name::$word=>Self::$word,)* }
            }
        }
    }
}
decision!(AdmissionDecision {
    Admit,
    AsNetworkTransient,
    AsTimeout,
    AsRateLimitTransient,
    AsServer5xx,
    AsStreamInterrupted,
    Capacity
});
decision!(ScheduleDecision {
    Early,
    Hold,
    Resend,
    SendNow
});
decision!(DeliveryDecision { ClientId, Silent });
decision!(VerifyDecision { NotConfirmed });
decision!(SupervisionDecision { Restart, Supervise });
decision!(ClaimDecision { Hold });
decision!(QueuedRoute {
    QueueForOpen,
    ToSession
});
decision!(OutcomeDecision {});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GateDecision {
    Hold,
    Admit(AdmissionDecision),
    VerifiedReset,
}
impl TryFrom<Alternative> for GateDecision {
    type Error = Alternative;
    fn try_from(word: Alternative) -> Result<Self, Self::Error> {
        match word {
            Alternative::Hold => Ok(Self::Hold),
            Alternative::VerifiedReset => Ok(Self::VerifiedReset),
            other => AdmissionDecision::try_from(other).map(Self::Admit),
        }
    }
}
impl From<GateDecision> for Alternative {
    fn from(value: GateDecision) -> Self {
        match value {
            GateDecision::Hold => Self::Hold,
            GateDecision::VerifiedReset => Self::VerifiedReset,
            GateDecision::Admit(word) => word.into(),
        }
    }
}

impl<T> Answer<T> {
    pub fn map<U>(self, convert: impl FnOnce(T) -> U) -> Answer<U> {
        match self {
            Self::Defer => Answer::Defer,
            Self::Is(value) => Answer::Is(convert(value)),
        }
    }
    pub fn checked<U>(self, convert: impl FnOnce(T) -> Option<U>) -> Answer<U> {
        match self {
            Self::Defer => Answer::Defer,
            Self::Is(value) => convert(value).map_or(Answer::Defer, Answer::Is),
        }
    }
}
impl Answer<Alternative> {
    pub fn decision<D: TryFrom<Alternative>>(self) -> Answer<D> {
        self.checked(|word| D::try_from(word).ok())
    }
}

pub enum Unloaded {
    Route(Box<dyn Route>),
    Queued(QueuedRoute),
}
pub enum UnloadedAnswer {
    Defer,
    Queued(QueuedRoute),
    Route { route: Box<dyn Route>, words: bool },
}
impl TryFrom<super::Unloaded> for Unloaded {
    type Error = Alternative;
    fn try_from(value: super::Unloaded) -> Result<Self, Self::Error> {
        match value {
            super::Unloaded::Route(route) => Ok(Self::Route(route)),
            super::Unloaded::Queued(word) => QueuedRoute::try_from(word).map(Self::Queued),
        }
    }
}
impl From<Unloaded> for super::Unloaded {
    fn from(value: Unloaded) -> Self {
        match value {
            Unloaded::Route(route) => Self::Route(route),
            Unloaded::Queued(word) => Self::Queued(word.into()),
        }
    }
}
impl From<super::UnloadedAnswer> for UnloadedAnswer {
    fn from(value: super::UnloadedAnswer) -> Self {
        match value {
            super::UnloadedAnswer::Defer => Self::Defer,
            super::UnloadedAnswer::Queued(word) => {
                QueuedRoute::try_from(word).map_or(Self::Defer, Self::Queued)
            }
            super::UnloadedAnswer::Route { route, words } => Self::Route { route, words },
        }
    }
}
impl From<UnloadedAnswer> for super::UnloadedAnswer {
    fn from(value: UnloadedAnswer) -> Self {
        match value {
            UnloadedAnswer::Defer => Self::Defer,
            UnloadedAnswer::Queued(word) => Self::Queued(word.into()),
            UnloadedAnswer::Route { route, words } => Self::Route { route, words },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkerCount(u8);
impl WorkerCount {
    pub fn new(value: i64) -> Option<Self> {
        (2..=hands::MAX_WORKERS)
            .contains(&value)
            .then_some(Self(value as u8))
    }
    pub fn checked(value: &Value) -> Option<Self> {
        Self::new(hands::workers(Some(value)))
    }
    pub fn get(self) -> i64 {
        i64::from(self.0)
    }
}
impl From<WorkerCount> for Value {
    fn from(count: WorkerCount) -> Self {
        Self::Int(count.get().into())
    }
}

#[derive(Debug, PartialEq)]
pub struct SurfaceFields(Map);
impl SurfaceFields {
    pub fn checked(value: &Value) -> Option<Self> {
        Self::from_checked(hands::fields(value)?)
    }
    pub(super) fn from_checked(value: Value) -> Option<Self> {
        value.into_object().ok().map(Self)
    }
    pub fn into_map(self) -> Map {
        self.0
    }
}
impl From<SurfaceFields> for Value {
    fn from(value: SurfaceFields) -> Self {
        Object(value.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerTasks {
    Running,
    Met,
    NotMet,
    Unknown,
}
impl PowerTasks {
    pub fn parse(word: &str) -> Option<Self> {
        match word {
            "running" => Some(Self::Running),
            "met" => Some(Self::Met),
            "not_met" => Some(Self::NotMet),
            "unknown" => Some(Self::Unknown),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Met => "met",
            Self::NotMet => "not_met",
            Self::Unknown => "unknown",
        }
    }
}
#[derive(Debug, PartialEq, Eq)]
pub struct PowerAnswer {
    pub tasks: PowerTasks,
    pub threads: Vec<ThreadId>,
}
impl PowerAnswer {
    pub fn checked(value: &Value) -> Option<Self> {
        Self::from_checked(hands::power_of(value)?)
    }
    pub(super) fn from_checked(value: Value) -> Option<Self> {
        let mut row = value.into_object().ok()?;
        let tasks = PowerTasks::parse(row.shift_remove("tasks")?.into_text().ok()?.as_str()?)?;
        let threads = row
            .shift_remove("threads")?
            .into_array()
            .ok()?
            .into_iter()
            .map(|id| id.into_text().ok().map(ThreadId::new))
            .collect::<Option<_>>()?;
        Some(Self { tasks, threads })
    }
    pub fn into_value(self) -> Value {
        let threads = self
            .threads
            .into_iter()
            .map(|id| Text(id.into_text()))
            .collect();
        Object(
            [
                (Str::lit("tasks"), self.tasks.as_str().into()),
                (Str::lit("threads"), Array(threads)),
            ]
            .into_iter()
            .collect(),
        )
    }
}

#[derive(Debug, PartialEq)]
pub struct PlugRecord(Record);
impl PlugRecord {
    pub fn checked(value: &Value) -> Result<Option<Self>, Fault> {
        Ok(hands::record(value)
            .map_err(Fault::from_class)?
            .map(Self::from_checked))
    }
    fn from_checked(value: Value) -> Self {
        Self(Record::from_row(
            value.into_object().expect("validated record"),
        ))
    }
    pub fn as_ref(&self) -> RecordRef<'_> {
        self.0.as_ref()
    }
    pub fn into_record(self) -> Record {
        self.0
    }
}
impl From<PlugRecord> for Value {
    fn from(record: PlugRecord) -> Self {
        Object(record.0.into_row())
    }
}

/// Validation can fail after the provider returns successfully.
pub struct RecordCandidates(Vec<Value>);
impl RecordCandidates {
    pub fn new(rows: Vec<Value>) -> Self {
        Self(rows)
    }
    pub fn into_values(self) -> Vec<Value> {
        self.0
    }
    pub fn finish(self) -> Result<Vec<PlugRecord>, Fault> {
        let checked = hands::records_of(Some(&self.0)).map_err(Fault::from_class)?;
        Ok(checked.into_iter().map(PlugRecord::from_checked).collect())
    }
}

pub fn session_kinds(values: &[Value]) -> Vec<SessionKind> {
    hands::kinds_of(Some(values))
        .iter()
        .filter_map(|s| SessionKind::parse(s))
        .collect()
}
pub fn widenings(values: &[Value]) -> Vec<Widening> {
    hands::widening_of(Some(values))
        .iter()
        .filter_map(|s| Widening::parse(s))
        .collect()
}
pub fn session_values(kinds: &[SessionKind]) -> Vec<Value> {
    kinds.iter().map(|kind| kind.as_str().into()).collect()
}
pub fn widening_values(words: &[Widening]) -> Vec<Value> {
    words.iter().map(|word| word.as_str().into()).collect()
}

pub fn held_reason(value: Value) -> Option<Str> {
    value.into_text().ok()
}

pub fn held_value(reason: Option<Str>) -> Value {
    reason.map_or(Null, Text)
}
