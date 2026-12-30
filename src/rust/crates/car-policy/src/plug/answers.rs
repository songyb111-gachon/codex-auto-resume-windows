//! Answers accepted at each point. Rejection is a decline, never a hook failure.
use car_machine::domain::newtypes::ThreadId;
use car_machine::domain::record::{Record, RecordRef};
use car_machine::json::Value::{self, Array, Int, Null, Object, Str as Text};
use car_machine::json::{Map, Str};
use car_machine::lax::Fault;

use super::{Alternative, Answer, Route, SessionKind, Widening, hands, questions::field};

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
        let Int(n) = value else { return None };
        Self::new(n.as_i64()?)
    }
    pub fn get(self) -> i64 {
        self.into()
    }
}
impl From<WorkerCount> for i64 {
    fn from(count: WorkerCount) -> Self {
        count.0.into()
    }
}

impl From<WorkerCount> for Value {
    fn from(count: WorkerCount) -> Self {
        i64::from(count).into()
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
        Self::candidate(value)?.finish()
    }

    /// Decode only the bounded pair. Even a typed provider can hand back
    /// an invalid id, so the guard checks the ids and their order once.
    pub fn candidate(value: &Value) -> Option<Self> {
        let Object(row) = value else { return None };
        if row.len() != 2 {
            return None;
        }
        let tasks = field(value, "tasks", |v| match v {
            Text(word) => PowerTasks::parse(word.as_str()?),
            _ => None,
        })
        .present()?;
        let ids = field(value, "threads", |v| match v {
            Array(items) => Some(items.as_slice()),
            _ => None,
        })
        .present()?;
        if ids.len() > hands::POWER_THREADS {
            return None;
        }
        let threads = ids
            .iter()
            .map(|id| match id {
                Text(text) => Some(ThreadId::new(text.clone())),
                _ => None,
            })
            .collect::<Option<_>>()?;
        Some(Self { tasks, threads })
    }

    pub(super) fn finish(mut self) -> Option<Self> {
        if self.threads.len() > hands::POWER_THREADS {
            return None;
        }
        let mut kept = Vec::with_capacity(self.threads.len());
        for thread in self.threads {
            if !car_machine::domain::ids::is_uuid(&thread.to_value()) {
                return None;
            }
            if !kept.contains(&thread) {
                kept.push(thread);
            }
        }
        self.threads = kept;
        Some(self)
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
        let Some(record) = RecordRef::from_value(value) else {
            return Ok(None);
        };
        Ok(hands::record(record)?.map(Self))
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
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn into_values(self) -> Vec<Value> {
        self.0
    }
    pub fn finish(self) -> Result<Vec<PlugRecord>, Fault> {
        hands::checked_records(&self.0)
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
