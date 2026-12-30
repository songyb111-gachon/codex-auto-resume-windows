use std::marker::PhantomData;

use super::{Array, Cell, Columns, Float, Int, Null, Object, RecordState, Str, Text, column};
use crate::domain::newtypes::{HomeKey, InterruptionId, ThreadId, TurnId};
use crate::json::{self, NULL};
use crate::lax::Decode;
use crate::vocab_gen::domain_vocabulary::FailureCategory;

/// A column retains its presence and lends any unexpected input unchanged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Field<'a, T> {
    Missing,
    Null,
    Present(T),
    Odd(Cell<'a>),
}

impl<'a, T> Field<'a, T> {
    /// A supplied key may still contain null or a value of an unexpected kind.
    pub fn supplied(&self) -> bool {
        !matches!(self, Self::Missing)
    }

    /// Report the offending cell, using the legacy null for an absent key.
    pub fn required(self) -> Result<T, Cell<'a>> {
        match self {
            Self::Present(value) => Ok(value),
            Self::Missing | Self::Null => Err(&NULL),
            Self::Odd(value) => Err(value),
        }
    }

    /// Optional columns accept both absence and null.
    pub fn optional(self) -> Result<Option<T>, Cell<'a>> {
        match self {
            Self::Missing | Self::Null => Ok(None),
            Self::Present(value) => Ok(Some(value)),
            Self::Odd(value) => Err(value),
        }
    }

    /// Only a value of the expected kind.
    pub fn present(self) -> Option<T> {
        match self {
            Self::Present(value) => Some(value),
            _ => None,
        }
    }

    /// No column, or null in it. False, zero and empty text are values.
    pub fn absent(&self) -> bool {
        matches!(self, Self::Missing | Self::Null)
    }
}

impl<T: PartialEq> Field<'_, T> {
    /// The cell as it was: nothing for nothing, and otherwise the like of its kind. 1 is not 1.0.
    pub fn unchanged(self, before: Self) -> bool {
        self == before || (self.absent() && before.absent())
    }
}

impl<T> Field<'_, T> {
    /// A value of another kind that still says something: not false, not zero, not "", not an empty collection.
    fn odd_and_set(self) -> bool {
        self.required().err().is_some_and(crate::pyval::truthy)
    }
}

impl<'a> Field<'a, &'a Str> {
    /// Text without a lone surrogate.
    pub fn as_str(self) -> Option<&'a str> {
        self.present()?.as_str()
    }

    /// Anything that is no such text reads as "".
    pub fn or_empty(self) -> &'a str {
        self.as_str().unwrap_or_default()
    }

    /// Whether it says something: any text but "", and a value of another kind that is not false, zero or empty.
    pub fn is_set(self) -> bool {
        match self {
            Self::Present(text) => !text.is_empty(),
            odd => odd.odd_and_set(),
        }
    }

    /// Two absent texts are the same one. Unexpected values compare by their contents.
    pub fn same(self, other: Self) -> bool {
        match (self, other) {
            (Self::Present(one), Self::Present(other)) => one == other,
            (Self::Odd(one), Self::Odd(other)) => crate::pyval::eq(one, other),
            (one, other) => one.absent() && other.absent(),
        }
    }

    /// The cell to hand on as it came. A missing column hands on null.
    pub fn to_cell(self) -> json::Value {
        match self {
            Self::Present(text) => Text(text.clone()),
            other => other.required().err().cloned().unwrap_or(Null),
        }
    }
}

impl Field<'_, i64> {
    /// A count that is not zero, or a value of another kind that is not false, zero or empty.
    pub fn is_set(self) -> bool {
        match self {
            Self::Present(count) => count != 0,
            odd => odd.odd_and_set(),
        }
    }

    /// Two absent counts are the same one. A boolean and a float compare by their number.
    pub fn same(self, other: Self) -> bool {
        match (self, other) {
            (Self::Present(one), Self::Present(other)) => one == other,
            (Self::Present(count), Self::Odd(odd)) | (Self::Odd(odd), Self::Present(count)) => {
                crate::pyval::eq(&count.into(), odd)
            }
            (Self::Odd(one), Self::Odd(other)) => crate::pyval::eq(one, other),
            (one, other) => one.absent() && other.absent(),
        }
    }
}

impl<'a, T> Field<'a, IdRef<'a, T>> {
    /// Text without a lone surrogate.
    pub fn as_str(self) -> Option<&'a str> {
        self.present()?.as_text().as_str()
    }

    /// Anything that is no such text reads as "".
    pub fn or_empty(self) -> &'a str {
        self.as_str().unwrap_or_default()
    }

    /// Two absent identifiers are the same one. Unexpected values compare by their contents.
    pub fn same(self, other: Self) -> bool {
        match (self, other) {
            (Self::Present(one), Self::Present(other)) => one.as_text() == other.as_text(),
            (Self::Odd(one), Self::Odd(other)) => crate::pyval::eq(one, other),
            (one, other) => one.absent() && other.absent(),
        }
    }
}

impl Field<'_, bool> {
    /// Only a literal boolean grants a strict permission.
    pub fn literal_true(self) -> bool {
        matches!(self, Self::Present(true))
    }

    /// Cancellation and deletion also accept nonzero numbers and nonempty collections.
    pub fn coerced(self) -> bool {
        self.literal_true() || self.odd_and_set()
    }
}

/// An identifier borrows its original text and carries the role of its owned type.
#[derive(Debug, PartialEq, Eq)]
pub struct IdRef<'a, T> {
    text: &'a Str,
    role: PhantomData<T>,
}

impl<'a, T> IdRef<'a, T> {
    pub fn as_text(&self) -> &'a Str {
        self.text
    }
}

/// Integer timestamps borrow even arbitrarily large integers. Floats keep their bits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NumberRef<'a> {
    Int(&'a json::Int),
    Float(f64),
}

impl Field<'_, NumberRef<'_>> {
    /// Arithmetic accepts booleans as zero and one. Strict readers use the field directly.
    pub fn arithmetic(self) -> Option<f64> {
        match self {
            Self::Present(NumberRef::Int(n)) => Some(
                n.as_i64()
                    .map(|i| i as f64)
                    .or_else(|| n.as_u64().map(|i| i as f64))
                    .unwrap_or_else(|| n.to_string().parse().unwrap_or(f64::INFINITY)),
            ),
            Self::Present(NumberRef::Float(n)) => Some(n),
            Self::Odd(v) => crate::pyval::Num::of(v).map(|n| n.as_f64()),
            _ => None,
        }
    }

    /// The cell to hand on as it came. A missing column hands on null.
    pub fn to_cell(self) -> json::Value {
        match self {
            Self::Present(NumberRef::Int(number)) => Int(number.clone()),
            Self::Present(NumberRef::Float(number)) => Float(number),
            other => other.required().err().cloned().unwrap_or(Null),
        }
    }

    /// The number itself: a boolean is none.
    pub fn exact(self) -> Option<f64> {
        matches!(self, Self::Present(_))
            .then(|| self.arithmetic())
            .flatten()
    }

    /// Deadline checks also replace negative zero and nonnumeric cells with positive zero.
    pub fn or_zero(self) -> f64 {
        self.arithmetic().filter(|n| *n != 0.0).unwrap_or(0.0)
    }

    /// Whether a time is kept: a missing column, null, false, zero, "" and an empty collection keep none.
    /// NaN and text do.
    pub fn is_set(self) -> bool {
        match self {
            Self::Present(NumberRef::Int(n)) => n.as_i64() != Some(0),
            Self::Present(NumberRef::Float(n)) => n != 0.0,
            odd => odd.odd_and_set(),
        }
    }

    /// The time that is kept, or `default` where none is. None is a kept value that is no number.
    pub fn or(self, default: f64) -> Option<f64> {
        if self.is_set() {
            self.arithmetic()
        } else {
            Some(default)
        }
    }
}

/// The clock readings used to follow a record and schedule its next attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Timestamp {
    Detected,
    Submitted,
    NextRetry,
    Reset,
    FirstQueued,
    TurnStarted,
    Outcome,
    QueuedSince,
    Now,
    Completed,
    UsageProbe,
    NotBefore,
    Withdrawn,
    Started,
    Resumed,
    LastClaim,
    ChainFirstDetected,
    GateEval,
    Objection,
    ObjectionUntil,
    Sent,
    Seen,
    Created,
    ChainStarted,
}

fn read<'a, T>(
    row: Columns<'a>,
    name: &str,
    decode: impl FnOnce(Cell<'a>) -> Option<T>,
) -> Field<'a, T> {
    match column(row, name) {
        None => Field::Missing,
        Some(Null) => Field::Null,
        Some(value) => decode(value).map_or(Field::Odd(value), Field::Present),
    }
}

fn text(cell: Cell<'_>) -> Option<&Str> {
    match cell {
        Text(value) => Some(value),
        _ => None,
    }
}

fn id<T>(cell: Cell<'_>) -> Option<IdRef<'_, T>> {
    Some(IdRef {
        text: text(cell)?,
        role: PhantomData,
    })
}

fn category(cell: Cell<'_>) -> Option<FailureCategory> {
    FailureCategory::parse(text(cell)?.as_str()?)
}

fn items(cell: Cell<'_>) -> Option<impl ExactSizeIterator<Item = Cell<'_>>> {
    match cell {
        Array(values) => Some(values.iter()),
        _ => None,
    }
}

fn number(cell: Cell<'_>) -> Option<NumberRef<'_>> {
    match cell {
        Int(value) => Some(NumberRef::Int(value)),
        Float(value) => Some(NumberRef::Float(*value)),
        _ => None,
    }
}

macro_rules! fields {
    ($ty:ty, $decode:expr, $($method:ident => $key:literal),+ $(,)?) => {
        $(pub fn $method(self) -> Field<'a, $ty> {
            read(self.row, $key, $decode)
        })+
    };
}

/// Routing depends on the presence of identifiers, before either value is decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordKind {
    Recovery,
    Outgoing,
}

/// A borrowed record. Only the requested column is interpreted.
#[derive(Clone, Copy, Debug)]
pub struct RecordRef<'a> {
    object: Cell<'a>,
    columns: ColumnsRef<'a>,
}

impl<'a> RecordRef<'a> {
    pub fn from_value(object: Cell<'a>) -> Option<Self> {
        let Object(row) = object else { return None };
        let columns = ColumnsRef { row };
        Some(Self { object, columns })
    }

    pub fn as_value(self) -> Cell<'a> {
        self.object
    }

    pub fn to_row(self) -> Columns<'a> {
        self.columns.row
    }
}

impl<'a> std::ops::Deref for RecordRef<'a> {
    type Target = ColumnsRef<'a>;
    fn deref(&self) -> &ColumnsRef<'a> {
        &self.columns
    }
}

/// The same columns where no enclosing object is at hand to lend.
#[derive(Clone, Copy, Debug)]
pub struct ColumnsRef<'a> {
    row: Columns<'a>,
}

impl<'a> ColumnsRef<'a> {
    pub fn of(row: Columns<'a>) -> Self {
        Self { row }
    }

    pub fn kind(self) -> RecordKind {
        if column(self.row, "record_id").is_some() && column(self.row, "interruption_id").is_none()
        {
            RecordKind::Outgoing
        } else {
            RecordKind::Recovery
        }
    }

    /// A claim additionally requires a phase key, even when its value is null.
    pub fn owns_claim(self) -> bool {
        self.kind() == RecordKind::Outgoing && column(self.row, "phase").is_some()
    }

    pub fn record_id(self) -> Field<'a, &'a Str> {
        read(self.row, "record_id", text)
    }

    pub fn phase(self) -> Field<'a, &'a Str> {
        read(self.row, "phase", text)
    }

    pub fn id(self) -> Field<'a, IdRef<'a, InterruptionId>> {
        read(self.row, "interruption_id", id)
    }

    pub fn thread_id(self) -> Field<'a, IdRef<'a, ThreadId>> {
        read(self.row, "thread_id", id)
    }

    pub fn turn_id(self) -> Field<'a, IdRef<'a, TurnId>> {
        read(self.row, "turn_id", id)
    }

    pub fn home_key(self) -> Field<'a, IdRef<'a, HomeKey>> {
        read(self.row, "home_key", id)
    }

    pub fn state(self) -> Field<'a, RecordState> {
        read(self.row, "state", RecordState::decode)
    }

    pub fn attempts(self) -> Field<'a, i64> {
        read(self.row, "attempt_count", i64::decode)
    }

    /// Detection accepts only integers here, including values outside the machine range.
    pub fn retry_after(self) -> Field<'a, &'a json::Int> {
        read(self.row, "retry_after", |cell| match cell {
            Int(delay) => Some(delay),
            _ => None,
        })
    }

    /// Detection passes these extensible details to the classifier unchanged.
    pub fn shape(self) -> Field<'a, Columns<'a>> {
        read(self.row, "shape", |cell| match cell {
            Object(details) => Some(details),
            _ => None,
        })
    }

    pub fn chain(self) -> Field<'a, RecordRef<'a>> {
        read(self.row, "chain", RecordRef::from_value)
    }

    pub fn takes(self) -> Field<'a, impl ExactSizeIterator<Item = Cell<'a>>> {
        read(self.row, "takes", items)
    }

    pub fn categories(self) -> Field<'a, impl ExactSizeIterator<Item = Cell<'a>>> {
        read(self.row, "categories", items)
    }

    pub fn chain_origin_id(self) -> Field<'a, IdRef<'a, InterruptionId>> {
        read(self.row, "chain_origin_id", id)
    }

    pub fn held(self) -> bool {
        !matches!(self.hold(), Field::Missing | Field::Null)
    }

    fields!(&'a Str, text,
        state_text => "state",
        category_text => "category",
        holder => "holder",
        loaded => "loaded",
        hold => "hold",
        withdraw_reason => "withdraw_reason",
        last_error => "last_error",
        gate_eval => "gate_eval",
        limit_type => "limit_type",
        recovery_turn_status => "recovery_turn_status",
        task_print => "task_print",
        client_id => "client_id",
        words => "words",
        words_hash => "words_hash",
        purpose => "purpose",
        reason => "reason",
        gate => "gate",
        agent_host_version => "agent_host_version",
        item_id => "id",
        turn_kind => "kind",
        turn_status => "status",
        outcome => "outcome",
        error_code => "error_code",
        receipt_detail => "receipt_detail",
    );
    fields!(bool, bool::decode,
        cancel_requested => "cancel_requested",
        withdraw_deleted => "withdraw_deleted",
        user_joined => "user_joined",
        after_user_work => "after_user_work",
        uncertain => "uncertain",
        legacy => "legacy",
        withdraw => "withdraw",
        pause_keeps => "pause_keeps",
        session_delete_unknown => "session_delete_unknown",
        route => "route",
        app => "app",
        admissible => "admissible",
        opening => "opening",
        turn_idle => "turn_idle",
        exists => "exists",
        has_marker => "has_marker",
        read_only => "read_only",
        first_unset => "first_unset",
        starts_turn => "starts_turn",
    );
    fields!(i64, i64::decode,
        recovery_attempts => "recovery_attempts",
        retry_count => "retry_count",
        ordinal => "ordinal",
        budget_resets => "budget_resets",
        chain_continuations => "chain_continuations",
        no_progress_count => "no_progress_count",
        withdraw_failures => "withdraw_failures",
        context_tokens => "context_tokens",
        retry_now_count => "retry_now_count",
        exit_code => "exit_code",
    );
    fields!(NumberRef<'a>, number, usage_unavailable_seconds => "usage_unavailable_seconds");

    pub fn timestamp(self, which: Timestamp) -> Field<'a, NumberRef<'a>> {
        let name = match which {
            Timestamp::Detected => "detected_at",
            Timestamp::Submitted => "submitted_at",
            Timestamp::NextRetry => "next_retry_at",
            Timestamp::Reset => "reset_at",
            Timestamp::FirstQueued => "first_queued_at",
            Timestamp::TurnStarted => "turn_started_at",
            Timestamp::Outcome => "outcome_at",
            Timestamp::QueuedSince => "queued_since",
            Timestamp::Now => "now",
            Timestamp::Completed => "completed_at",
            Timestamp::UsageProbe => "usage_probe_at",
            Timestamp::NotBefore => "not_before",
            Timestamp::Withdrawn => "withdrawn_at",
            Timestamp::Started => "started_at",
            Timestamp::Resumed => "resumed_at",
            Timestamp::LastClaim => "last_claim_at",
            Timestamp::ChainFirstDetected => "chain_first_detected_at",
            Timestamp::GateEval => "gate_eval_at",
            Timestamp::Objection => "objection_at",
            Timestamp::ObjectionUntil => "objection_until",
            Timestamp::Sent => "sent_at",
            Timestamp::Seen => "seen_at",
            Timestamp::Created => "created_at",
            Timestamp::ChainStarted => "chain_started_at",
        };
        read(self.row, name, number)
    }

    pub fn category(self) -> Field<'a, FailureCategory> {
        read(self.row, "category", category)
    }

    pub fn queue_id(self) -> Field<'a, &'a Str> {
        read(self.row, "queue_id", text)
    }

    pub fn parent_id(self) -> Field<'a, IdRef<'a, InterruptionId>> {
        read(self.row, "parent_interruption_id", id)
    }

    pub fn recovery_turn_id(self) -> Field<'a, IdRef<'a, TurnId>> {
        read(self.row, "recovery_turn_id", id)
    }

    pub fn recovery_client_id(self) -> Field<'a, &'a Str> {
        read(self.row, "recovery_client_id", text)
    }

    pub fn marker(self) -> Field<'a, &'a Str> {
        read(self.row, "marker", text)
    }
}

/// The three columns selected for a pending status code.
#[derive(Clone, Copy, Debug)]
pub struct PendingRef<'a>(Columns<'a>);

impl<'a> PendingRef<'a> {
    pub fn from_row(row: Columns<'a>) -> Self {
        Self(row)
    }

    pub fn to_row(self) -> Columns<'a> {
        self.0
    }

    pub fn state(self) -> Field<'a, RecordState> {
        read(self.0, "state", RecordState::decode)
    }

    pub fn last_error(self) -> Field<'a, &'a Str> {
        read(self.0, "last_error", text)
    }

    pub fn queue_id(self) -> Field<'a, &'a Str> {
        read(self.0, "queue_id", text)
    }
}

/// The shared projection for pending and history listings.
#[derive(Clone, Copy, Debug)]
pub struct ListedRef<'a>(Columns<'a>);

impl<'a> ListedRef<'a> {
    pub fn from_row(row: Columns<'a>) -> Self {
        Self(row)
    }

    pub fn to_row(self) -> Columns<'a> {
        self.0
    }

    pub fn id(self) -> Field<'a, IdRef<'a, InterruptionId>> {
        read(self.0, "interruption_id", id)
    }

    pub fn home_key(self) -> Field<'a, IdRef<'a, HomeKey>> {
        read(self.0, "home_key", id)
    }

    pub fn thread_id(self) -> Field<'a, IdRef<'a, ThreadId>> {
        read(self.0, "thread_id", id)
    }

    pub fn state(self) -> Field<'a, RecordState> {
        read(self.0, "state", RecordState::decode)
    }

    pub fn last_error(self) -> Field<'a, &'a Str> {
        read(self.0, "last_error", text)
    }

    pub fn category(self) -> Field<'a, FailureCategory> {
        read(self.0, "category", category)
    }

    pub fn gate_eval(self) -> Field<'a, &'a Str> {
        read(self.0, "gate_eval", text)
    }
}
