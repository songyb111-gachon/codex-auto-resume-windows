//! Ordered storage for the watcher's self-check. Display rules belong to the reader.

use super::*;
use crate::json::{
    NULL,
    Value::{Array, Str as Text},
};

/// A blocking word drawn from the shared self-check vocabulary.
#[derive(Clone, Copy)]
pub struct Blocked(&'static str);

impl Blocked {
    pub fn as_str(self) -> &'static str {
        self.0
    }

    pub fn parse(word: &str) -> Option<Self> {
        table::WORDS
            .iter()
            .copied()
            .find(|known| *known == word)
            .map(Self)
    }
}

macro_rules! detail {
    ($name:ident, $shape:ident, $doc:literal) => {
        #[doc = $doc]
        pub struct $name<'a>(&'a Value);

        impl<'a> $name<'a> {
            pub fn new(cell: &'a Value) -> Option<Self> {
                matches!(cell, $shape(_)).then_some(Self(cell))
            }
        }
    };
}

detail!(
    LayoutVersion,
    Text,
    "The untested layout version as stored text."
);
detail!(UpdatedFrom, Text, "The previous version as stored text.");
detail!(
    UnknownError,
    Object,
    "An error object retained without display filtering."
);
detail!(
    UnknownLabel,
    Object,
    "A label object kept in its original key order."
);
detail!(
    AllWaitNote,
    Object,
    "The watcher's separate wait object, including any receipt."
);
detail!(
    WarningReceipts,
    Array,
    "The ordered array of saved warning receipts."
);

/// A fresh note borrows its details until the single ordered write.
pub struct SelfCheckNote<'a> {
    started_at: f64,
    blocked: Option<Blocked>,
    unknown_error: Option<UnknownError<'a>>,
    layout_untested: Option<LayoutVersion<'a>>,
    updated_from: Option<UpdatedFrom<'a>>,
    unknown_label: Option<UnknownLabel<'a>>,
    warning_receipts: Option<WarningReceipts<'a>>,
    all_wait: Option<AllWaitNote<'a>>,
}

impl<'a> SelfCheckNote<'a> {
    pub fn new(started_at: f64) -> Self {
        Self {
            started_at,
            blocked: None,
            unknown_error: None,
            layout_untested: None,
            updated_from: None,
            unknown_label: None,
            warning_receipts: None,
            all_wait: None,
        }
    }

    pub fn blocked(mut self, word: Blocked) -> Self {
        self.blocked = Some(word);
        self
    }

    pub fn unknown_error(mut self, error: UnknownError<'a>) -> Self {
        self.unknown_error = Some(error);
        self
    }

    pub fn layout_untested(mut self, version: LayoutVersion<'a>) -> Self {
        self.layout_untested = Some(version);
        self
    }

    pub fn updated_from(mut self, version: UpdatedFrom<'a>) -> Self {
        self.updated_from = Some(version);
        self
    }

    pub fn unknown_label(mut self, label: UnknownLabel<'a>) -> Self {
        self.unknown_label = Some(label);
        self
    }

    pub fn warning_receipts(mut self, receipts: WarningReceipts<'a>) -> Self {
        self.warning_receipts = Some(receipts);
        self
    }

    pub fn all_wait(mut self, wait: AllWaitNote<'a>) -> Self {
        self.all_wait = Some(wait);
        self
    }

    pub fn to_value(&self) -> Value {
        let mut note = Map::new();
        note.insert(
            Str::lit(Field::Format.key()),
            Str::lit(SELF_CHECK_FORMAT).into(),
        );
        note.insert(Str::lit(Field::StartedAt.key()), self.started_at.into());
        note.insert(
            Str::lit(Field::Blocked.key()),
            self.blocked.map_or(Null, |word| Str::lit(word.0).into()),
        );
        note.insert(
            Str::lit(Field::UnknownError.key()),
            self.unknown_error
                .as_ref()
                .map_or(Null, |cell| cell.0.clone()),
        );
        note.insert(
            Str::lit(Field::LayoutUntested.key()),
            self.layout_untested
                .as_ref()
                .map_or(Null, |cell| cell.0.clone()),
        );
        note.insert(
            Str::lit(Field::UpdatedFrom.key()),
            self.updated_from
                .as_ref()
                .map_or(Null, |cell| cell.0.clone()),
        );
        if let Some(label) = &self.unknown_label {
            note.insert(Str::lit(Field::UnknownLabel.key()), label.0.clone());
        }
        if let Some(receipts) = &self.warning_receipts {
            note.insert(Str::lit(Field::WarningReceipts.key()), receipts.0.clone());
        }
        if let Some(wait) = &self.all_wait {
            note.insert(Str::lit(Field::AllWait.key()), wait.0.clone());
        }
        Object(note)
    }
}

/// The known fields of a stored note, in fresh write order.
#[derive(Clone, Copy)]
pub enum Field {
    Format,
    StartedAt,
    Blocked,
    UnknownError,
    LayoutUntested,
    UpdatedFrom,
    UnknownLabel,
    WarningReceipts,
    AllWait,
}

/// A borrowed stored object preserves missing, null, malformed and additional fields.
pub struct StoredNote<'a>(&'a Value);

impl<'a> StoredNote<'a> {
    pub fn read(input: &'a Value) -> Option<Self> {
        matches!(input, Object(_)).then_some(Self(input))
    }

    pub fn as_value(&self) -> &'a Value {
        self.0
    }

    pub fn field(&self, field: Field) -> Option<&'a Value> {
        super::object_field(self.0, field.key())
    }
}

impl Field {
    fn key(self) -> &'static str {
        match self {
            Field::Format => "format",
            Field::StartedAt => "started_at",
            Field::Blocked => "blocked",
            Field::UnknownError => "unknown_error",
            Field::LayoutUntested => "layout_untested",
            Field::UpdatedFrom => "updated_from",
            Field::UnknownLabel => "unknown_label",
            Field::WarningReceipts => "warning_receipts",
            Field::AllWait => "all_wait",
        }
    }
}

/// `self_check_note(started_at, word, unknown, layout, updated_from)`: what the watcher writes beside its heartbeat.
pub fn self_check_note(
    started_at: &Value,
    word: &Value,
    unknown: &Value,
    layout: &Value,
    updated_from: &Value,
) -> Result<Value, &'static str> {
    self_check_note_with_label(started_at, word, unknown, layout, updated_from, &NULL)
}

/// v0.6.27 beta.2 (NU5): `self_check_note` and, where `label` is not null, the newest label of Codex's this version does
/// not know - `{kind, word, count, engine, pointer}` - as the note's last key. With none, the note is v0.6.26's, byte
/// for byte.
pub fn self_check_note_with_label(
    started_at: &Value,
    word: &Value,
    unknown: &Value,
    layout: &Value,
    updated_from: &Value,
    label: &Value,
) -> Result<Value, &'static str> {
    // Existing callers supply arbitrary details. Only the start and blocking
    // word are interpreted, and only a null label is omitted.
    let started_at = number_of(started_at).map_err(crate::lax::FaultKind::class)?;
    Ok(SelfCheckNote {
        blocked: text(word).and_then(Blocked::parse),
        unknown_error: Some(UnknownError(unknown)),
        layout_untested: Some(LayoutVersion(layout)),
        updated_from: Some(UpdatedFrom(updated_from)),
        unknown_label: (!matches!(label, Null)).then_some(UnknownLabel(label)),
        ..SelfCheckNote::new(started_at)
    }
    .to_value())
}
