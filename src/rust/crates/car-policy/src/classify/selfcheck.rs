//! The public details of the running watcher's self-check. Stored cells stay untouched.

use car_machine::domain::public::note::{Blocked, Field, StoredNote};
use car_machine::json::{
    Str, Value,
    Value::{Bool, Float, Int, Null, Object},
};
use car_machine::lax::FaultKind;
use car_machine::pyval;
use car_machine::scalar::number_of;
use car_machine::vocab_gen::domain_public::SELF_CHECK_FORMAT;

use super::failures::tag_shape;
use super::value::{Row, get, object, text};

fn version(cell: &Value) -> Option<&Str> {
    let Value::Str(word) = cell else { return None };
    let mut chars = word.as_str()?.chars();
    (chars.next()?.is_ascii_alphanumeric()
        && chars.clone().count() < 32
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-')))
    .then_some(word)
}

fn integer(cell: &Value) -> Option<i64> {
    let Int(number) = cell else { return None };
    number.as_i64()
}

fn positive_count(row: &Row) -> Option<i64> {
    integer(get(row, "count")).filter(|n| (1..1_000_000).contains(n))
}

/// An unfamiliar code with a displayable count.
struct ErrorView<'a> {
    code: &'a Str,
    count: i64,
}

impl<'a> ErrorView<'a> {
    fn read(cell: &'a Value) -> Option<Self> {
        let Object(row) = cell else { return None };
        let Value::Str(code) = get(row, "code") else {
            return None;
        };
        if !tag_shape(code.as_str()?) {
            return None;
        }
        Some(Self {
            code,
            count: positive_count(row)?,
        })
    }

    fn to_value(&self) -> Value {
        object([
            ("code", self.code.clone().into()),
            ("count", self.count.into()),
        ])
    }
}

/// The two origins a label can describe.
enum LabelKind {
    ThreadSource,
    Originator,
}

/// A counted label with an optional engine version and a definite pointer flag.
struct LabelView<'a> {
    kind: LabelKind,
    word: &'a str,
    count: i64,
    engine: Option<&'a Str>,
    pointer: bool,
}

impl<'a> LabelView<'a> {
    fn read(cell: &'a Value) -> Option<Self> {
        let Object(row) = cell else { return None };
        let kind = match text(get(row, "kind"))? {
            "thread_source" => LabelKind::ThreadSource,
            "originator" => LabelKind::Originator,
            _ => return None,
        };
        let word = text(get(row, "word"))?;
        if !(1..=32).contains(&word.len())
            || !word
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
        {
            return None;
        }
        Some(Self {
            kind,
            word,
            count: positive_count(row)?,
            engine: version(get(row, "engine")),
            pointer: matches!(get(row, "pointer"), Bool(true)),
        })
    }

    fn to_value(&self) -> Value {
        let kind = match self.kind {
            LabelKind::ThreadSource => "thread_source",
            LabelKind::Originator => "originator",
        };
        object([
            ("kind", Str::lit(kind).into()),
            ("word", self.word.into()),
            ("count", self.count.into()),
            ("engine", self.engine.cloned().map_or(Null, Into::into)),
            ("pointer", Bool(self.pointer)),
        ])
    }
}

/// A ready wait with a known explanation, excluding private counters and receipts.
pub struct WaitView<'a> {
    cause: &'a Str,
    count: i64,
    since: i64,
}

impl<'a> WaitView<'a> {
    pub fn from_note(note: &'a Row) -> Option<Self> {
        Self::read(get(note, "all_wait"))
    }

    pub fn read(cell: &'a Value) -> Option<Self> {
        let Object(wait) = cell else { return None };
        if !matches!(get(wait, "ready"), Bool(true)) {
            return None;
        }
        let Value::Str(cause) = get(wait, "cause") else {
            return None;
        };
        explanation(cause.as_str()?)?;
        Some(Self {
            cause,
            count: integer(get(wait, "count")).filter(|n| (0..1_000_000).contains(n))?,
            since: integer(get(wait, "since")).filter(|n| (0..=253_402_300_799).contains(n))?,
        })
    }

    pub fn to_row(&self) -> Row {
        let mut row = Row::new();
        row.insert("cause".into(), self.cause.clone().into());
        row.insert("count".into(), self.count.into());
        row.insert("since".into(), self.since.into());
        row
    }

    pub fn to_value(&self) -> Value {
        Object(self.to_row())
    }
}

/// A nonempty display projection borrowed from a note matching the current start.
pub struct SelfCheckView<'a> {
    blocked: Option<Blocked>,
    error: Option<ErrorView<'a>>,
    layout: Option<&'a Str>,
    updated: Option<&'a Str>,
    label: Option<LabelView<'a>>,
    wait: Option<WaitView<'a>>,
}

impl<'a> SelfCheckView<'a> {
    pub fn read(input: &'a Value, started_at: &Value) -> Result<Option<Self>, FaultKind> {
        let Some(note) = StoredNote::read(input) else {
            return Ok(None);
        };
        if note.field(Field::Format).and_then(text) != Some(SELF_CHECK_FORMAT)
            || !matches!(started_at, Int(_) | Float(_))
        {
            return Ok(None);
        }
        let Some(theirs @ (Bool(_) | Int(_) | Float(_))) = note.field(Field::StartedAt) else {
            return Ok(None);
        };
        // Only the caller's start is rounded. Of these two numeric kinds only a huge integer can fail.
        let mine = number_of(started_at).map_err(|_| FaultKind::NumberOverflow)?;
        if !pyval::eq(theirs, &Float(mine)) {
            return Ok(None);
        }
        let blocked = note
            .field(Field::Blocked)
            .and_then(text)
            .and_then(Blocked::parse);
        let error = note.field(Field::UnknownError).and_then(ErrorView::read);
        let layout = note.field(Field::LayoutUntested).and_then(version);
        let updated = note.field(Field::UpdatedFrom).and_then(version);
        let label = note.field(Field::UnknownLabel).and_then(LabelView::read);
        let wait = note.field(Field::AllWait).and_then(WaitView::read);
        if blocked.is_none()
            && error.is_none()
            && layout.is_none()
            && updated.is_none()
            && label.is_none()
            && wait.is_none()
        {
            return Ok(None);
        }
        Ok(Some(Self {
            blocked,
            error,
            layout,
            updated,
            label,
            wait,
        }))
    }

    pub fn to_value(&self) -> Value {
        let mut out = Row::new();
        out.insert(
            "blocked".into(),
            self.blocked
                .map_or(Null, |word| Str::lit(word.as_str()).into()),
        );
        out.insert(
            "unknown_error".into(),
            self.error.as_ref().map_or(Null, ErrorView::to_value),
        );
        out.insert(
            "layout_untested".into(),
            self.layout.cloned().map_or(Null, Into::into),
        );
        out.insert(
            "updated_from".into(),
            self.updated.cloned().map_or(Null, Into::into),
        );
        if let Some(label) = &self.label {
            out.insert("unknown_label".into(), label.to_value());
        }
        if let Some(wait) = &self.wait {
            out.insert("all_wait".into(), wait.to_value());
        }
        Object(out)
    }
}

pub fn self_check(value: &Value, started_at: &Value) -> Result<Value, &'static str> {
    Ok(SelfCheckView::read(value, started_at)
        .map_err(FaultKind::class)?
        .map_or(Null, |view| view.to_value()))
}

pub fn unknown_label_view(note: &Row) -> Value {
    LabelView::read(get(note, "unknown_label")).map_or(Null, |label| label.to_value())
}

pub fn all_wait_view(note: &Row) -> Value {
    WaitView::from_note(note).map_or(Null, |wait| wait.to_value())
}

pub fn wait_key(cause: &str) -> Option<String> {
    explanation(cause).map(str::to_owned)
}

pub fn explanation(cause: &str) -> Option<&'static str> {
    match cause {
        "conversation_unreadable" => Some("pending.unavailable"),
        "engine_missing" => Some("selfcheck.engine_missing"),
        "history_unreadable" => Some("selfcheck.history_unreadable"),
        "locks_unread" => Some("selfcheck.locks_unread"),
        "stale_database" => Some("selfcheck.stale_database"),
        "held_elsewhere" => Some("selfcheck.held_elsewhere"),
        "usage_protocol" => Some("selfcheck.usage_protocol"),
        "engine_incompatible" => Some("why.engine_incompatible"),
        "engine_unknown" => Some("why.engine_unknown"),
        "projection_table_missing" => Some("why.projection_table_missing"),
        "home_lock_unavailable" => Some("why.home_lock_unavailable"),
        "other_recovery_in_flight" => Some("why.other_recovery_in_flight"),
        "projection_stale" => Some("why.projection_stale"),
        "app_server_unmatched" => Some("why.app_server_unmatched"),
        "app_server_unmatched:named_engine" => Some("why.app_server_unmatched:named_engine"),
        "notLoaded" => Some("why.notLoaded"),
        "loaded_state_unknown" => Some("why.loaded_state_unknown"),
        "held_by_other_session" => Some("why.held_by_other_session"),
        "version_newer_than_engine" => Some("why.version_newer_than_engine"),
        "usage_unknown" => Some("why.usage_unknown"),
        "usage_probe_broken_answer" => Some("why.usage_probe_broken_answer"),
        "usage_probe_broken_request" => Some("why.usage_probe_broken_request"),
        "usage_probe_broken_start" => Some("why.usage_probe_broken_start"),
        "user_input_queued" => Some("why.user_input_queued"),
        "offline" => Some("why.offline"),
        "usage_unavailable" => Some("why.usage_unavailable"),
        "daily_submission_cap" => Some("why.daily_submission_cap"),
        "thread_submission_cooldown" => Some("why.thread_submission_cooldown"),
        _ => None,
    }
}
