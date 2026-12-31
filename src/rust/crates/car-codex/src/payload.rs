//! `codex/payload.py`: reading one interruption out of what Codex recorded.
//!
//! `detect` turns a failed turn into the record the engine keeps, and the two checks after it answer whether a
//! message in Codex's history or queue is a continuation of ours: by its marker, or - for one sent with none - by the
//! client id it was queued under.

use std::collections::BTreeSet;

use car_machine::domain::ids;
use car_machine::json::{Map, Str, Value};
use car_machine::lax::{Decode, Number};
use car_machine::pyval::{self, Py};
use car_policy::classify::failures;

use crate::errors::{Error, Result, by_name};
use crate::turn::{Failure, Status, TurnRow};
use crate::values::{epoch, json_of};

static NULL: Value = Value::Null;

fn field<'a>(map: &'a Map, key: &str) -> &'a Value {
    map.get(key).unwrap_or(&NULL)
}

fn dict_field<'a>(value: &'a Value, key: &str) -> &'a Value {
    match value {
        Value::Object(map) => field(map, key),
        _ => &NULL,
    }
}

fn written(found: Result<Option<Failure>>) -> Result<Option<Map>> {
    Ok(found?.map(|failure| failure.to_map()))
}

/// `detect(row)`: a failed turn this tool is willing to recover, or None.
///
/// `unknown` and every terminal category stop here: they are never registered, so they can never be retried by a
/// later change somewhere else in the pipeline.
pub fn detect(row: &Value) -> Py<Option<Map>> {
    let Value::Object(map) = row else {
        return Ok(None);
    };
    by_name(written(Failure::recoverable(&TurnRow::of_map(map))))
}

/// `_needing(row, kinds)`: a failed turn whose category is one of `kinds`, normalized as `detect` normalizes one and
/// with the id it would have - or None. Never passed to `detect`, and never registered.
pub fn needing(row: &Value, kinds: &[&str]) -> Py<Option<Map>> {
    let Value::Object(map) = row else {
        return Ok(None);
    };
    by_name(written(Failure::of_kinds(&TurnRow::of_map(map), kinds)))
}

/// `judge(row, needs_you, admissible, shapes)`: one failed latest turn as `latest_failures` brings it, or None:
/// `detect`'s, else - from the same read - one of the `needs_you` kinds, else one the plug may take up
/// (`admissible`), marked so; and with `shapes`, its error's shape, never a word of a message.
pub fn judge(
    row: &Map,
    needs_you: &BTreeSet<String>,
    admissible: bool,
    shapes: bool,
) -> Py<Option<Map>> {
    by_name(written(Failure::judge(
        &TurnRow::of_map(row),
        needs_you,
        admissible,
        shapes,
    )))
}

fn id_of(value: &Value) -> Option<String> {
    pyval::text(value)
        .filter(|_| ids::is_uuid(value))
        .map(str::to_owned)
}

fn text_or_null(found: Option<&str>) -> Value {
    found.map_or(Value::Null, Value::from)
}

/// Who started a turn after the failed one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Starter {
    /// Our own message.
    Ours,
    /// It runs, and its first message is not recorded yet.
    Undetermined,
    /// It ended with no message of a person's at all.
    NoMessage,
    /// Someone else.
    Someone,
}

impl Starter {
    fn words(self) -> (&'static str, Option<&'static str>) {
        match self {
            Starter::Ours => ("ours", None),
            Starter::Undetermined => ("undetermined", None),
            Starter::NoMessage => ("foreign", Some("turn_without_user_item")),
            Starter::Someone => ("foreign", Some("later_turn_exists")),
        }
    }
}

/// One turn after the failed one, as it was stored and as the two questions about its first message were answered.
#[derive(Clone, Debug)]
pub(crate) struct LaterRow {
    pub turn: Value,
    pub status: Value,
    pub ordinal: Value,
    pub has_first: bool,
    pub first_is_ours: bool,
}

/// One turn after the failed one: ours, someone else's, or not yet knowable.
#[derive(Clone, Debug, PartialEq)]
pub struct LaterTurn {
    pub turn: Option<String>,
    /// As it was stored: one without a number still counts as a turn.
    pub ordinal: Value,
    pub status: Option<Status>,
    pub starter: Starter,
}

impl LaterRow {
    fn of_map(row: &Map) -> LaterRow {
        LaterRow {
            turn: field(row, "turn_id").clone(),
            status: field(row, "status").clone(),
            ordinal: field(row, "rollout_ordinal").clone(),
            has_first: pyval::truthy(field(row, "has_first")),
            first_is_ours: pyval::truthy(field(row, "first_is_ours")),
        }
    }

    pub(crate) fn read(self) -> Result<LaterTurn> {
        let status = Status::stored(&self.status)?;
        Ok(LaterTurn {
            turn: id_of(&self.turn),
            ordinal: self.ordinal,
            status,
            starter: match (self.first_is_ours, self.has_first) {
                (true, _) => Starter::Ours,
                (false, true) => Starter::Someone,
                (false, false) if status == Some(Status::InProgress) => Starter::Undetermined,
                (false, false) => Starter::NoMessage,
            },
        })
    }
}

impl LaterTurn {
    pub fn to_map(&self) -> Map {
        let (kind, reason) = self.starter.words();
        let mut found = Map::new();
        found.insert(Str::lit("turn_id"), text_or_null(self.turn.as_deref()));
        found.insert(Str::lit("ordinal"), self.ordinal.clone());
        found.insert(Str::lit("status"), Status::value(self.status));
        found.insert(Str::lit("kind"), Value::from(kind));
        found.insert(Str::lit("reason"), text_or_null(reason));
        found
    }
}

/// `later_turn(row)`: one turn after the failed one, as `later_turns` classifies it: ours, someone else's, or not yet
/// knowable - booleans and ids only. `row` holds `status`, `first_is_ours`, `has_first`, `turn_id`, `rollout_ordinal`.
pub fn later_turn(row: &Map) -> Py<Map> {
    match LaterRow::of_map(row).read() {
        Ok(turn) => Ok(turn.to_map()),
        Err(error) => Err(error.class()),
    }
}

/// One history row holding our proof, as it was stored.
#[derive(Clone, Debug)]
pub(crate) struct EvidenceRow {
    pub turn: Value,
    pub ordinal: Value,
    pub status: Value,
    pub first_unset: bool,
    pub starts_turn: bool,
    pub item: Value,
}

/// Our own message in the history, with the facts about its turn.
#[derive(Clone, Debug, PartialEq)]
pub struct Evidence {
    pub turn: Option<String>,
    /// A whole number, or the place in a list of an answer that came without one.
    pub ordinal: Option<Number>,
    pub status: Option<Status>,
    /// Who started the turn cannot be said yet.
    pub first_unset: bool,
    pub starts_turn: bool,
    pub client: Option<String>,
}

impl EvidenceRow {
    pub(crate) fn of_map(row: &Map) -> EvidenceRow {
        EvidenceRow {
            turn: field(row, "turn_id").clone(),
            ordinal: field(row, "rollout_ordinal").clone(),
            status: field(row, "status").clone(),
            first_unset: pyval::truthy(field(row, "first_unset")),
            starts_turn: pyval::truthy(field(row, "starts_turn")),
            item: field(row, "item_json").clone(),
        }
    }

    /// The evidence and whether the message holds the proof twice: one message can contain both copies, also in two
    /// distinct text parts. None where it is not ours after all.
    pub(crate) fn checked(&self, marker: &str) -> Result<Option<(Evidence, bool)>> {
        let payload = json_of(&self.item).ok_or("SourceError")?;
        let copies = checked_copies(&payload, marker)?;
        self.facts(&payload, copies)
    }

    fn facts(&self, payload: &Value, copies: usize) -> Result<Option<(Evidence, bool)>> {
        if copies == 0 {
            return Ok(None);
        }
        let ordinal = match &self.ordinal {
            Value::Int(number) => Some(Number::Int(number.clone())),
            _ => None,
        };
        let client = dict_field(payload, "clientId");
        Ok(Some((
            Evidence {
                turn: id_of(&self.turn),
                status: Status::stored(&self.status)?,
                // A row whose turn is not projected yet cannot say who started it.
                first_unset: self.first_unset || ordinal.is_none(),
                ordinal,
                starts_turn: self.starts_turn,
                client: client_of(client),
            },
            copies > 1,
        )))
    }
}

/// The client id a queued message was sent under.
pub(crate) fn queue_client(payload: &Value) -> Option<String> {
    client_of(dict_field(dict_field(payload, "UserInput"), "client_id"))
}

/// A client id in the form one has, else none.
fn client_of(value: &Value) -> Option<String> {
    pyval::text(value)
        .filter(|_| ids::is_client_id(value))
        .map(str::to_owned)
}

impl Evidence {
    pub fn to_map(&self) -> Map {
        let mut found = Map::new();
        found.insert(Str::lit("turn_id"), text_or_null(self.turn.as_deref()));
        found.insert(
            Str::lit("ordinal"),
            self.ordinal.as_ref().map_or(Value::Null, Number::encode),
        );
        found.insert(Str::lit("status"), Status::value(self.status));
        found.insert(Str::lit("first_unset"), Value::Bool(self.first_unset));
        found.insert(Str::lit("starts_turn"), Value::Bool(self.starts_turn));
        found.insert(Str::lit("client_id"), text_or_null(self.client.as_deref()));
        found
    }
}

/// `marker_row(row, marker)`: one history row holding our marker, as `marker_rows` gives it - None where its message
/// is not ours after all.
pub fn marker_row(row: &Map, marker: &str) -> Py<Option<Map>> {
    // An arbitrary row has no SQL proof match. Only `EvidenceRow::checked` is used for reconciliation.
    let row = EvidenceRow::of_map(row);
    let payload = json_of(&row.item).unwrap_or(Value::Null);
    let copies = UserMessage::read(&payload).map_or(0, |item| item.copies(marker));
    match row.facts(&payload, copies) {
        Ok(found) => Ok(found.map(|(evidence, _)| evidence.to_map())),
        Err(error) => Err(error.class()),
    }
}

/// `admissible(row)`: a failed turn of a kind the standard edition never recovers alone and the edition's plug may
/// take up, as `detect` has a failure, or None.
pub fn admissible(row: &Value) -> Py<Option<Map>> {
    needing(row, failures::ADMISSIBLE)
}

/// Count only as far as ambiguity, without joining separate text parts.
fn marker_copies(items: &[Value], marker: &str) -> usize {
    let mut count = 0;
    for item in items {
        if pyval::is(dict_field(item, "type"), "text")
            && let Value::Str(text) = dict_field(item, "text")
        {
            if marker.is_empty() {
                return 1;
            }
            count += text
                .as_bytes()
                .windows(marker.len())
                .filter(|part| *part == marker.as_bytes())
                .take(2)
                .count();
            if count > 1 {
                return 2;
            }
        }
    }
    count
}

pub fn content_has_marker(content: &Value, marker: &str) -> bool {
    matches!(content, Value::Array(items) if marker_copies(items, marker) > 0)
}

/// The digest of a queued item's words: of its one text item, whatever pictures stand beside it (a message of the
/// edition's may have some) and whatever Codex marks in it. None where there is no one text to compare.
pub(crate) fn queue_words_hash(payload: &Value) -> Option<String> {
    let Value::Array(items) = dict_field(dict_field(payload, "UserInput"), "content") else {
        return None;
    };
    let mut texts = items.iter().filter_map(|item| match item {
        Value::Object(item) if pyval::is(field(item, "type"), "text") => Some(field(item, "text")),
        _ => None,
    });
    let (Some(Value::Str(words)), None) = (texts.next(), texts.next()) else {
        return None;
    };
    Some(car_machine::hash::hex(&car_machine::hash::sha256(
        words.as_bytes(),
    )))
}

/// `_queue_has_marker(payload, marker)`.
pub fn queue_has_marker(payload: &Value, marker: &str) -> bool {
    let Value::Object(map) = payload else {
        return false;
    };
    // TurnInput's serde shape is version-pinned; unknown shapes fail closed.
    // {"UserInput": {"content": [...], "client_id": ...}}.
    let Some(content) = map.get("UserInput") else {
        return false;
    };
    if map.len() != 1 || !matches!(content, Value::Object(_)) {
        return false;
    }
    if ids::is_marker(&Value::from(marker)) {
        return content_has_marker(dict_field(content, "content"), marker);
    }
    // A marker-free continuation is ours by the client id it was queued under, and by nothing in its words.
    pyval::is(dict_field(content, "client_id"), marker)
}

// Only called for a userMessage containing the candidate proof in the raw data.
pub(crate) fn checked_copies(item: &Value, proof: &str) -> Result<usize> {
    let Some(message) = UserMessage::read(item) else {
        return Err(Error::Python("SourceError"));
    };
    if ids::is_marker(&Value::from(proof)) {
        let Some(parts) = message.content else {
            return Err(Error::Python("SourceError"));
        };
        for part in parts {
            match pyval::text(dict_field(part, "type")) {
                Some("text") if matches!(dict_field(part, "text"), Value::Str(_)) => (),
                Some("image" | "localImage" | "skill" | "mention") => (),
                _ => return Err(Error::Python("SourceError")),
            }
        }
    }
    Ok(message.copies(proof))
}

/// A history message can carry either marker text or a client id.
pub struct UserMessage<'a> {
    content: Option<&'a [Value]>,
    client_id: Option<&'a str>,
}

impl<'a> UserMessage<'a> {
    pub fn read(item: &'a Value) -> Option<Self> {
        if !pyval::is(dict_field(item, "type"), "userMessage") {
            return None;
        }
        Some(Self {
            content: match dict_field(item, "content") {
                Value::Array(parts) => Some(parts),
                _ => None,
            },
            client_id: pyval::text(dict_field(item, "clientId")),
        })
    }

    /// Count matches only as far as ambiguity.
    pub fn copies(&self, proof: &str) -> usize {
        if ids::is_marker(&Value::from(proof)) {
            return marker_copies(self.content.unwrap_or_default(), proof);
        }
        usize::from(self.client_id == Some(proof))
    }
}

/// When a limit resets, and how sure that is.
#[derive(Clone, Debug, PartialEq)]
pub struct ResetHint {
    pub at: Option<Number>,
    /// The bucket and its window.
    pub limit: Str,
    pub uncertain: bool,
}

impl ResetHint {
    /// `UNKNOWN_RESET`.
    pub fn unknown() -> ResetHint {
        ResetHint {
            at: None,
            limit: Str::lit("unknown"),
            uncertain: true,
        }
    }

    pub fn to_map(&self) -> Map {
        let mut found = Map::new();
        found.insert(
            Str::lit("reset_at"),
            self.at.as_ref().map_or(Value::Null, Number::encode),
        );
        found.insert(Str::lit("limit_type"), Value::Str(self.limit.clone()));
        found.insert(Str::lit("uncertain"), Value::Bool(self.uncertain));
        found
    }
}

/// One window of a rate-limit snapshot, as Codex wrote it.
struct Window<'a> {
    used: &'a Value,
    reset: &'a Value,
}

impl<'a> Window<'a> {
    fn of(limits: &'a Map, name: &str) -> Option<Window<'a>> {
        let Value::Object(window) = field(limits, name) else {
            return None;
        };
        Some(Window {
            used: field(window, "used_percent"),
            reset: field(window, "resets_at"),
        })
    }

    /// Whether the use is a number at all.
    fn counted(&self) -> Result<bool> {
        Ok(matches!(self.used, Value::Int(_) | Value::Float(_)) && pyval::is_finite(self.used)?)
    }

    fn below(&self, percent: i64) -> Result<bool> {
        Ok(pyval::less(self.used, &Value::from(percent))?)
    }

    /// The reset, where it is a time and not before the turn's end.
    fn reset_after(&self, completed_at: &Value) -> Result<Option<Number>> {
        Ok(
            if epoch(self.reset)? && pyval::less_or_equal(completed_at, self.reset)? {
                Number::decode(self.reset)
            } else {
                None
            },
        )
    }
}

/// `_choose_reset(buckets, completed_at)`: the reset hint of the rate-limit snapshots before a usage-limit failure.
pub fn choose_reset(buckets: &Value, completed_at: &Value) -> Py<Map> {
    let found = match buckets {
        Value::Object(buckets) => blocking_reset(buckets, completed_at),
        _ => return Err("AttributeError"),
    };
    match found {
        Ok(hint) => Ok(hint.to_map()),
        Err(error) => Err(error.class()),
    }
}

pub(crate) fn blocking_reset(buckets: &Map, completed_at: &Value) -> Result<ResetHint> {
    // The largest (reset, "bucket:window") pair, as `max` of tuples orders them.
    let mut blocked: Vec<(Number, Str)> = Vec::new();
    let mut ambiguity = false;
    for (bucket, limits) in buckets {
        let Value::Object(limits) = limits else {
            return Err(Error::Python("AttributeError"));
        };
        let mut has_window = false;
        for name in ["primary", "secondary"] {
            let Some(window) = Window::of(limits, name) else {
                continue;
            };
            if !window.counted()? || window.below(0)? {
                continue;
            }
            has_window = true;
            if window.below(100)? {
                continue;
            }
            match window.reset_after(completed_at)? {
                Some(reset) => {
                    let mut joined = bucket.as_bytes().to_vec();
                    joined.extend_from_slice(format!(":{name}").as_bytes());
                    blocked.push((reset, Str::from_surrogatepass(joined).ok_or("ValueError")?));
                }
                None => ambiguity = true,
            }
        }
        if !has_window {
            ambiguity = true;
        }
    }
    let uncertain = ambiguity || blocked.len() > 1;
    let mut best: Option<(Number, Str)> = None;
    for (reset, limit) in blocked {
        let ahead = match &best {
            None => true,
            Some((held, name)) => match pyval::order(&reset.encode(), &held.encode())? {
                Some(std::cmp::Ordering::Greater) => true,
                Some(std::cmp::Ordering::Equal) => limit > *name,
                _ => false,
            },
        };
        if ahead {
            best = Some((reset, limit));
        }
    }
    if let Some((reset, limit)) = best {
        return Ok(ResetHint {
            at: Some(reset),
            limit,
            uncertain,
        });
    }
    // Actual sample is codex primary=98%, immediately followed by premium=null. Preserve its corroborating reset ONLY
    // when its own usage is high enough to plausibly be the block; a low-usage window's far-future reset must not
    // delay the first eligibility check. A fresh live availability check is still required.
    if let Value::Object(codex) = field(buckets, "codex")
        && let Some(primary) = Window::of(codex, "primary")
        && primary.counted()?
        && !primary.below(90)?
        && let Some(reset) = primary.reset_after(completed_at)?
    {
        return Ok(ResetHint {
            at: Some(reset),
            limit: Str::lit("codex:primary_hint"),
            uncertain: true,
        });
    }
    Ok(ResetHint::unknown())
}

/// `UNKNOWN_RESET`.
pub fn unknown_reset() -> Map {
    ResetHint::unknown().to_map()
}
