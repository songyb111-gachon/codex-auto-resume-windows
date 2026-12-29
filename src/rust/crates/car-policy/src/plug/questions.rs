//! Short-lived views of the arguments held at each decision.
use car_machine::domain::record::{Field, NumberRef, RecordRef};
use car_machine::domain::states::RecordState;
use car_machine::json::Value::{Array, Float, Int, Null, Object, Str as Text};
use car_machine::json::{Str, Value};

use super::{Ledger, Point, RecordMove, Surface, View};
use crate::classify::gates::Vector;

type Cell<'a> = &'a Value;

fn field<'a, T>(
    source: Cell<'a>,
    key: &str,
    read: impl FnOnce(Cell<'a>) -> Option<T>,
) -> Field<'a, T> {
    let Object(row) = source else {
        return Field::Odd(source);
    };
    match row.get(key) {
        None => Field::Missing,
        Some(Null) => Field::Null,
        Some(v) => read(v).map_or(Field::Odd(v), Field::Present),
    }
}

fn number(cell: Cell<'_>) -> Option<NumberRef<'_>> {
    match cell {
        Int(i) => Some(NumberRef::Int(i)),
        Float(f) => Some(NumberRef::Float(*f)),
        _ => None,
    }
}

macro_rules! borrowed {
    ($field:ident: $source:ty => $($question:ident),+) => {$(
        #[derive(Clone,Copy)]
        pub struct $question<'a> { pub $field: $source }

        impl<'a> From<$source> for $question<'a> {
            fn from($field: $source) -> Self {Self { $field }}
        }
        impl<'a> From<$question<'a>> for $source {
            fn from(q:$question<'a>) -> Self {q.$field}
        }
    )+}
}
borrowed!(view: &'a dyn View => RecordQuery, TickQuestion, ResidentQuestion);
borrowed!(record: RecordRef<'a> => SenderQuestion, DeliveryQuestion, UnloadedQuestion, FailureFacts);
borrowed!(fields: Cell<'a> => StartRequest, SupervisionFacts, NoticeFacts, PowerFacts);

impl<'a> SupervisionFacts<'a> {
    pub fn phase(self) -> Field<'a, &'a Str> {
        field(self.fields, "phase", |v| {
            if let Text(s) = v { Some(s) } else { None }
        })
    }
}
impl<'a> FailureFacts<'a> {
    pub fn takes(self) -> Field<'a, &'a [Value]> {
        field(self.record.as_value(), "takes", |v| {
            if let Array(items) = v {
                Some(items.as_slice())
            } else {
                None
            }
        })
    }
    pub fn completed_at(self) -> Field<'a, NumberRef<'a>> {
        field(self.record.as_value(), "completed_at", number)
    }
    pub fn chain(self) -> Field<'a, RecordRef<'a>> {
        field(self.record.as_value(), "chain", RecordRef::from_value)
    }
}

#[derive(Clone, Copy)]
pub struct GateQuestion<'a> {
    pub name: &'a str,
    pub record: RecordRef<'a>,
    pub gates: &'a Vector,
}
impl<'a> GateQuestion<'a> {
    pub fn new(name: &'a str, record: RecordRef<'a>, gates: &'a Vector) -> Self {
        Self {
            name,
            record,
            gates,
        }
    }

    pub fn gate_values(self) -> Value {
        Object(
            self.gates
                .0
                .iter()
                .map(|(key, (result, reason))| {
                    (
                        key.as_str().into(),
                        Array(vec![result.as_str().into(), reason.as_str().into()]),
                    )
                })
                .collect(),
        )
    }

    /// Keep the owner with the caller so the question can borrow it.
    pub fn read_gates(facts: Cell<'_>) -> Option<Vector> {
        let Object(row) = facts else { return None };
        let mut gates = Vector::default();
        for (key, pair) in row {
            let Array(pair) = pair else { return None };
            let [Text(result), Text(reason)] = pair.as_slice() else {
                return None;
            };
            gates.0.push((
                key.as_str()?.into(),
                (result.as_str()?.into(), reason.as_str()?.into()),
            ));
        }
        Some(gates)
    }
}

#[derive(Clone, Copy)]
pub struct ScheduleQuestion<'a> {
    pub record: RecordRef<'a>,
    pub due: Field<'a, NumberRef<'a>>,
}
impl<'a> ScheduleQuestion<'a> {
    pub fn from_due(record: RecordRef<'a>, due: Cell<'a>) -> Self {
        let due = match due {
            Null => Field::Null,
            v => number(v).map_or(Field::Odd(v), Field::Present),
        };
        Self { record, due }
    }
    pub fn due_value(self) -> Value {
        match self.due {
            Field::Null | Field::Missing => Null,
            Field::Odd(v) => v.clone(),
            Field::Present(NumberRef::Int(i)) => Int(i.clone()),
            Field::Present(NumberRef::Float(f)) => Float(f),
        }
    }
}

#[derive(Clone, Copy)]
pub struct VerifyQuestion<'a> {
    pub record: RecordRef<'a>,
    pub now: f64,
}
impl<'a> VerifyQuestion<'a> {
    pub fn new(record: RecordRef<'a>, now: f64) -> Self {
        Self { record, now }
    }
    pub fn from_told(told: Cell<'a>) -> Option<Self> {
        let Field::Present(NumberRef::Float(now)) = field(told, "now", number) else {
            return None;
        };
        Some(Self::new(RecordRef::from_value(told)?, now))
    }
    pub fn with_clock(self) -> Value {
        let mut row = self.record.to_row().clone();
        row.insert(Str::lit("now"), Float(self.now));
        Object(row)
    }
}

pub struct ClaimQuestion<'a> {
    pub connection: &'a mut dyn Ledger,
    pub record: RecordRef<'a>,
    pub now: f64,
    pub carried: &'a [Point],
}
impl<'a> ClaimQuestion<'a> {
    pub fn new(
        connection: &'a mut dyn Ledger,
        record: RecordRef<'a>,
        now: f64,
        carried: &'a [Point],
    ) -> Self {
        Self {
            connection,
            record,
            now,
            carried,
        }
    }
}

#[derive(Clone, Copy)]
pub struct PartitionQuestion<'a> {
    pub records: &'a [RecordRef<'a>],
}
impl<'a> PartitionQuestion<'a> {
    pub fn new(records: &'a [RecordRef<'a>]) -> Self {
        Self { records }
    }
    pub fn read_records(rows: &'a [Value]) -> Option<Vec<RecordRef<'a>>> {
        rows.iter().map(RecordRef::from_value).collect()
    }
    /// The old hook needs one contiguous slice, even across unrelated owners.
    pub fn into_values(self) -> Vec<Value> {
        self.records.iter().map(|r| r.as_value().clone()).collect()
    }
}

#[derive(Clone, Copy)]
pub struct SurfaceFacts<'a> {
    pub name: Surface,
    pub fields: Cell<'a>,
}
impl<'a> SurfaceFacts<'a> {
    pub fn new(name: Surface, fields: Cell<'a>) -> Self {
        Self { name, fields }
    }
}

#[derive(Clone, Copy)]
pub struct OutcomeQuestion<'a> {
    pub record: RecordRef<'a>,
    pub outcome: &'a str,
}
impl<'a> OutcomeQuestion<'a> {
    pub fn new(record: RecordRef<'a>, outcome: &'a str) -> Self {
        Self { record, outcome }
    }
}

#[derive(Clone, Copy)]
pub struct TextQuestion<'a> {
    pub record: RecordRef<'a>,
    pub text: &'a Str,
}
impl<'a> TextQuestion<'a> {
    pub fn new(record: RecordRef<'a>, text: &'a Str) -> Self {
        Self { record, text }
    }
}

#[derive(Clone, Copy)]
pub struct Movement<'a> {
    pub record: RecordRef<'a>,
    pub state: MovementState<'a>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MovementState<'a> {
    Core(RecordState),
    Own(RecordMove),
    SessionWithdrawn,
    Other(&'a str),
}
impl<'a> Movement<'a> {
    pub fn new(record: RecordRef<'a>, word: &'a str) -> Self {
        let row = record.to_row();
        let state = if word == "session_withdrawn" {
            MovementState::SessionWithdrawn
        } else if row.contains_key("record_id") && !row.contains_key("interruption_id") {
            RecordMove::parse(word).map_or(MovementState::Other(word), MovementState::Own)
        } else {
            RecordState::parse(word).map_or(MovementState::Other(word), MovementState::Core)
        };
        Self { record, state }
    }
}
impl<'a> MovementState<'a> {
    pub fn as_str(self) -> &'a str {
        match self {
            Self::Core(state) => state.as_str(),
            Self::Own(state) => state.as_str(),
            Self::SessionWithdrawn => "session_withdrawn",
            Self::Other(word) => word,
        }
    }
}
