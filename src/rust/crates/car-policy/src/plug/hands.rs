//! What core takes of a plug's answers (`domain/plughands.py`'s checks): the records of the plug's own core carries
//! out (P2), how many sends may wait at once (P12), a surface's fields (P10), the session kinds and the widening
//! (P18, P19), and how the tasks a person armed the power action for stand (P21, `Guarded.power`).
//!
//! Each takes an answer as a plug could give it - any value - and keeps only what core can carry out; anything else
//! is the standard edition's answer. A question Python answers with an exception answers with that exception's class.

use car_machine::domain::{ids, states};
use car_machine::json::Value::{self, Bool, Float, Int, Null, Object, Str as Text};
use car_machine::json::{self, Options, Str};
use car_machine::pyval::{self, Num, Py};

use super::vocab_gen::domain_plughands as words;
use super::{Guarded, PlugRecord, View, WorkerCount};
use car_machine::domain::record::{Record, RecordRef};
use car_machine::lax::{Fault, FaultKind};

impl Guarded {
    /// P2: the records the plug hands over that core can carry out. The Python's exception class where its check
    /// raises one (a time too large for a float).
    pub fn records(&self, view: &dyn View) -> Result<Vec<Value>, &'static str> {
        self.record_candidates(view.into())
            .map(|rows| rows.into_iter().map(Into::into).collect())
            .map_err(|fault| fault.class())
    }

    pub fn resumes_after_pause(&self, id: &str) -> bool {
        self.quietly(|plug| plug.resumes_after_pause(id), false)
    }
}

/// How many records of the plug's own core takes in one tick (P2), at most.
pub const RECORDS_LIMIT: usize = 8;
/// P12: at most this many sends wait for their receipts at once.
pub const MAX_WORKERS: i64 = 8;
/// How long the words of a record may be, at most.
pub const WORDS_LIMIT: usize = 30000;
/// How many guards one errand may ask for in one tick.
pub const ERRAND_GUARDS: usize = 8;
/// P21: how many conversations its answer may name at most.
pub const POWER_THREADS: usize = 64;
pub const BASE_RECORD_KEYS: &[&str] = words::BASE_RECORD_KEYS;
pub const RECORD_KEYS: &[&str] = words::RECORD_KEYS;

/// `workers(answer)`: a whole number 2 to MAX_WORKERS as it is, and 1 for anything else.
pub fn workers(answer: Option<&Value>) -> i64 {
    answer
        .and_then(WorkerCount::checked)
        .map_or(1, WorkerCount::get)
}

/// `kinds_of` and `widening_of`: the closed words in a set or a tuple of them (`None` is any other answer), sorted;
/// the empty set for anything else.
pub fn words_of(answer: Option<&[Value]>, closed: &[&str]) -> Vec<String> {
    let Some(found) = answer else {
        return Vec::new();
    };
    if found.iter().any(|word| pyval::hashable(word).is_err()) {
        return Vec::new();
    }
    let mut kept: Vec<String> = Vec::new();
    for word in found {
        match pyval::text(word) {
            Some(text) if closed.contains(&text) => kept.push(text.to_owned()),
            _ => return Vec::new(),
        }
    }
    kept.sort();
    kept.dedup();
    kept
}

/// P18's words (`kinds_of`).
pub fn kinds_of(answer: Option<&[Value]>) -> Vec<String> {
    words_of(answer, words::SESSION_KINDS)
}

/// P19's words (`widening_of`).
pub fn widening_of(answer: Option<&[Value]>) -> Vec<String> {
    words_of(answer, words::WIDENINGS)
}

pub(super) fn record(found: RecordRef<'_>) -> Result<Option<Record>, Fault> {
    let map = found.to_row();
    let keys_fit = BASE_RECORD_KEYS.iter().all(|key| map.contains_key(*key))
        && map
            .keys()
            .all(|key| key.as_str().is_some_and(|key| RECORD_KEYS.contains(&key)));
    if !keys_fit {
        return Ok(None);
    }
    let (key, thread, state, words, sent) = (
        &map["record_id"],
        &map["thread_id"],
        &map["state"],
        &map["words"],
        &map["sent_at"],
    );
    let optional = |name: &str| map.get(name);
    let purpose = optional("purpose")
        .cloned()
        .unwrap_or_else(|| Text(Str::lit("message")));
    let ordinal = optional("ordinal").cloned().unwrap_or(Null);
    let queue_id = optional("queue_id").cloned().unwrap_or(Null);
    let withdraw = optional("withdraw").cloned().unwrap_or(Bool(false));
    let keeps = optional("pause_keeps").cloned().unwrap_or(Bool(false));
    if !matches!(keeps, Bool(_)) {
        return Ok(None);
    }
    let Text(key_text) = key else {
        return Ok(None);
    };
    if !ids::is_interruption_id(key, false) || ids::uuid_problem(thread, false).is_some() {
        return Ok(None);
    }
    let marker = ids::short_marker(key_text.as_str().unwrap_or_default());
    if !pyval::is(&map["marker"], &marker)
        || !pyval::in_tuple(&purpose, super::vocab_gen::domain_plug::RECORD_PURPOSES)
    {
        return Ok(None);
    }
    if pyval::in_tuple(&purpose, &["continuation", "wrap_up"]) {
        let whole = matches!(&ordinal, Int(int) if !int.to_string().starts_with('-'));
        if !whole {
            return Ok(None);
        }
    } else if !matches!(ordinal, Null) {
        return Ok(None);
    }
    if pyval::is(state, "waiting") {
        let words_ok = matches!(words, Text(text) if !text.is_empty() && text.len() <= WORDS_LIMIT);
        if !words_ok
            || !matches!(sent, Null)
            || !matches!(queue_id, Null)
            || withdraw != Bool(false)
        {
            return Ok(None);
        }
    } else if pyval::is(state, "in_flight") {
        let (low, high) = states::EPOCH_STORE;
        let sent_ok = matches!(sent, Null)
            || states::epoch(sent, low, high, false, true).map_err(Fault::from_class)?;
        let queue_ok = matches!(queue_id, Null) || ids::uuid_problem(&queue_id, false).is_none();
        if !matches!(words, Null) || !sent_ok || !queue_ok || !matches!(withdraw, Bool(_)) {
            return Ok(None);
        }
    } else {
        return Ok(None);
    }
    let out = [
        (Str::lit("record_id"), key.clone()),
        (Str::lit("thread_id"), thread.clone()),
        (Str::lit("marker"), map["marker"].clone()),
        (Str::lit("state"), state.clone()),
        (Str::lit("words"), words.clone()),
        (
            Str::lit("sent_at"),
            if matches!(sent, Null) {
                Null
            } else {
                Float(
                    Num::of(sent)
                        .ok_or_else(|| Fault::new(FaultKind::WrongKind, ""))?
                        .as_f64(),
                )
            },
        ),
        (Str::lit("purpose"), purpose),
        (Str::lit("ordinal"), ordinal),
        (Str::lit("queue_id"), queue_id),
        (Str::lit("withdraw"), withdraw),
        (Str::lit("pause_keeps"), keeps),
    ]
    .into_iter()
    .collect();
    Ok(Some(Record::from_row(out)))
}

/// `records_of(answer)`: the records of the plug's own core takes from P2's answer - a list or a tuple of records,
/// each checked, the first RECORDS_LIMIT looked at, a second record of one id dropped. `None` is any other answer.
pub fn records_of(answer: Option<&[Value]>) -> Py<Vec<Value>> {
    checked_records(answer.unwrap_or_default())
        .map(|rows| rows.into_iter().map(Into::into).collect())
        .map_err(|fault| fault.class())
}

pub(super) fn checked_records(found: &[Value]) -> Result<Vec<PlugRecord>, Fault> {
    let mut taken: Vec<PlugRecord> = Vec::new();
    // Limit the candidates, not the accepted rows. A duplicate is still
    // validated before its id is compared with the at most seven earlier ids.
    for each in found.iter().take(RECORDS_LIMIT) {
        if let Some(made) = PlugRecord::checked(each)?
            && !taken
                .iter()
                .any(|prior| prior.as_ref().record_id() == made.as_ref().record_id())
        {
            taken.push(made);
        }
    }
    Ok(taken)
}

/// `fields(answer)`: what a surface takes from a plug (P10) - a JSON object with text keys, copied through the writer's
/// own form - or None (DEFER there).
pub fn fields(answer: &Value) -> Option<Value> {
    let Object(_) = answer else {
        return None;
    };
    let text = json::to_string(answer, &Options::new()).ok()?;
    json::from_str(&text)
        .ok()
        .or_else(|| car_machine::compat::loads(&text).ok())
}

/// `Guarded.power`'s check of P21's answer: `{"tasks": a PowerTasks word, "threads": [ids]}` - exactly those two keys,
/// at most POWER_THREADS canonical ids, kept once each in their order - or None. `threads_tuple` says the answer's
/// threads were a list or a tuple (`None` for any other kind of value in that place).
pub fn power_of(answer: &Value) -> Option<Value> {
    super::PowerAnswer::checked(answer).map(super::PowerAnswer::into_value)
}
