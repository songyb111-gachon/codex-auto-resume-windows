//! One record as every interface shows it, and the listings built from it: Pending, History, the timeline and the
//! statistics. [`describe_record`] is the wire shape the window, the panel and the command line all read, held to the
//! byte by `tests/golden/`.

use std::collections::{BTreeMap, BTreeSet};

use car_codex::LocalSource;
use car_machine::domain::newtypes::InterruptionId;
use car_machine::domain::public;
use car_machine::domain::record::{Field, IdRef, NumberRef, Record, RecordRef, Timestamp};
use car_machine::domain::states::RecordState;
use car_machine::json::{Map, Str, Value};
use car_machine::pyval;
use car_machine::vocab_gen::domain_vocabulary::FailureCategory;
use car_policy::classify::gates::{GATES, decode_gates, would_send_at};
use car_policy::settings::homes;
use car_store::Store;
use car_store::value::{Row, get, text_of};

use crate::error::{MAX_BUDGET_RESETS, Refused, Res, interruption_id};
use crate::layer::{Control, State, from_store};
use crate::look::{self, Look};
use crate::oncewords::OnceWords;

/// The journal entries that change a schedule or a flag and never the record's stored reason.
const REASON_UNCHANGED: &[&str] = &[
    "retry_now",
    "cancel_requested",
    "would_send",
    "rescan_rechecked",
    "rescan_unresolved",
    "rescan_changed",
    "postponed",
    "unpostponed",
    "held",
    "hold_released",
    "usage_checked",
];

fn object(pairs: Vec<(&str, Value)>) -> Value {
    let mut map = Map::new();
    for (key, value) in pairs {
        map.insert(Str::from(key), value);
    }
    Value::Object(map)
}

pub(crate) fn in_state(record: RecordRef<'_>, group: fn(RecordState) -> bool) -> bool {
    record.state().required().is_ok_and(group)
}

/// An id as the store and the readers take it. One that is no text names nothing: the empty one.
fn plain<'a, T>(id: Field<'a, IdRef<'a, T>>) -> &'a str {
    match id {
        Field::Present(id) => id.as_text().as_str().unwrap_or_default(),
        _ => "",
    }
}

pub(crate) fn id_text(record: &Record) -> &str {
    plain(record.as_ref().id())
}

pub(crate) fn thread_text(record: &Record) -> &str {
    plain(record.as_ref().thread_id())
}

/// The Codex home a record belongs to. The default home's records name none.
pub(crate) fn home_text(record: &Record) -> &str {
    plain(record.as_ref().home_key())
}

fn origin_text(record: &Record) -> &str {
    plain(record.as_ref().chain_origin_id())
}

fn detected_at(record: &Record) -> f64 {
    record.as_ref().timestamp(Timestamp::Detected).or_zero()
}

/// How many records one History holds, the Dashboard's page included.
pub(crate) const HISTORY_ROWS: i64 = 200;

/// What delivery showed of one continuation, and when.
fn receipt(record: RecordRef<'_>) -> Option<(&'static str, Value)> {
    let told = |which| record.timestamp(which).or_zero() != 0.0;
    let at = |which| match record.timestamp(which) {
        Field::Present(NumberRef::Int(at)) => Value::Int(at.clone()),
        Field::Present(NumberRef::Float(at)) => Value::Float(at),
        Field::Odd(at) => at.clone(),
        Field::Missing | Field::Null => Value::Null,
    };
    if !plain(record.recovery_turn_id()).is_empty() && told(Timestamp::TurnStarted) {
        Some(("seen", at(Timestamp::TurnStarted)))
    } else if record.state() == Field::Present(RecordState::SubmissionUnknown) {
        // It may have been sent, and Codex never said.
        let when = if told(Timestamp::Submitted) {
            Timestamp::Submitted
        } else {
            Timestamp::LastClaim
        };
        Some(("uncertain", at(when)))
    } else if told(Timestamp::FirstQueued) {
        Some(("queued", at(Timestamp::FirstQueued)))
    } else {
        None
    }
}

/// What delivery showed of each continuation of one chain, oldest first.
fn receipts(chain: &[Record]) -> Vec<Value> {
    let mut sorted: Vec<&Record> = chain.iter().collect();
    sorted.sort_by(|a, b| {
        detected_at(a)
            .partial_cmp(&detected_at(b))
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| id_text(a).cmp(id_text(b)))
    });
    let shown = |record: &Record| {
        let (kind, at) = receipt(record.as_ref())?;
        Some(object(vec![
            ("interruption_id", record.field("interruption_id").clone()),
            ("kind", Value::from(kind)),
            ("at", at),
        ]))
    };
    sorted.into_iter().filter_map(shown).collect()
}

/// The verdict of every gate at the last evaluation, or null before the first.
fn gates_shown(record: &Record) -> Value {
    if !matches!(record.as_ref().gate_eval(), Field::Present(text) if !text.is_empty()) {
        return Value::Null;
    }
    let vector = decode_gates(record.field("gate_eval"));
    Value::Object(
        GATES
            .iter()
            .map(|name| {
                let (result, reason) = vector.or_unknown(name);
                // The stored gate stays readable by older watchers. Only the explanation is more specific.
                let reason = if *name == "engine_compatible"
                    && result == "BLOCK"
                    && reason == "projection_table_missing"
                    && text_of(record.to_row(), "last_error") == Some("history_page_budget")
                {
                    "history_page_budget"
                } else {
                    &reason
                };
                let verdict = Value::Array(vec![Value::from(result), Value::from(reason)]);
                (Str::from(*name), verdict)
            })
            .collect(),
    )
}

/// One record as every interface shows it. A stored cell goes out as it is held.
fn describe_record(
    record: &Record,
    enabled: &Value,
    thread_enabled: bool,
    watcher: &Value,
) -> Res<Map> {
    let mut described = public::describe(
        record.as_value(),
        enabled,
        &Value::Bool(thread_enabled),
        watcher,
    )?
    .into_object()
    .unwrap_or_default();
    let mut part = |name: &str| described.shift_remove(name).unwrap_or(Value::Null);
    let held = |name: &str| record.field(name).clone();
    let read = record.as_ref();
    let resets = read.budget_resets().required().unwrap_or(0);
    let postponed = car_store::machine::own_postponement(record.to_row(), None)
        .map_err(from_store)?
        .map_or(Value::Null, Value::Float);
    let mut out = Map::new();
    let mut put = |name: &str, value: Value| {
        out.insert(Str::from(name), value);
    };
    put("interruption_id", held("interruption_id"));
    put("thread_id", held("thread_id"));
    put("state", held("state"));
    for name in ["code", "reason", "overlays", "eligible_at", "terminal"] {
        put(name, part(name));
    }
    for name in [
        "category",
        "detected_at",
        "reset_at",
        "next_retry_at",
        "recovery_attempts",
        "no_progress_count",
        "chain_continuations",
        "chain_origin_id",
        "parent_interruption_id",
        "budget_resets",
    ] {
        put(name, held(name));
    }
    put(
        "budget_resets_left",
        Value::from((MAX_BUDGET_RESETS - resets).max(0)),
    );
    put(
        "cancel_requested",
        Value::Bool(read.cancel_requested().coerced()),
    );
    put("recovery_turn_status", held("recovery_turn_status"));
    put("user_joined", Value::Bool(read.user_joined().coerced()));
    put(
        "after_user_work",
        Value::Bool(read.after_user_work().coerced()),
    );
    put("outcome_at", held("outcome_at"));
    put("first_queued_at", held("first_queued_at"));
    put("gates", gates_shown(record));
    put("gates_at", held("gate_eval_at"));
    put("not_before", held("not_before"));
    put("postponed_until", postponed);
    put("hold", held("hold"));
    put("would_send_at", would_send_at(record.to_row()));
    put("context_tokens", held("context_tokens"));
    Ok(out)
}

/// A Codex home Settings add, under the key its records carry.
#[derive(Clone)]
pub(crate) struct OtherHome {
    pub(crate) key: String,
    pub(crate) alias: Value,
    pub(crate) path: Str,
}

/// The Codex homes Settings add, each once: of two entries for one folder the later counts.
pub(crate) fn other_homes(control: &Control, configured: Option<&Value>) -> Vec<OtherHome> {
    let os = control.host.os();
    let none = Value::Array(Vec::new());
    let configured = configured.filter(|value| pyval::truthy(value));
    let Value::Array(entries) = &homes::coerce(&*os, configured.unwrap_or(&none), &none) else {
        return Vec::new();
    };
    let mut found: Vec<OtherHome> = Vec::new();
    for entry in entries {
        let Value::Object(map) = entry else { continue };
        let (Some(Value::Str(path)), Some(alias)) = (map.get("path"), map.get("alias")) else {
            continue;
        };
        let Ok(key) = homes::key(&*os, path) else {
            continue;
        };
        found.retain(|each| each.key != key);
        found.push(OtherHome {
            key,
            alias: alias.clone(),
            path: path.clone(),
        });
    }
    found
}

/// The home of `record` among those Settings add; None for the default one's, and for a home no longer listed.
pub(crate) fn home_of<'a>(others: &'a [OtherHome], record: &Record) -> Option<&'a OtherHome> {
    let wanted = home_text(record);
    others.iter().find(|each| each.key == wanted)
}

/// A record's usage check, with whether the recovery has been continued since it lifted the reset.
fn usage_check(check: Option<&Value>, record: &Record) -> Value {
    let Some(Value::Object(check)) = check else {
        return Value::Null;
    };
    if check.is_empty() {
        return Value::Null;
    }
    let sent = record.as_ref().timestamp(Timestamp::Submitted).arithmetic();
    let at = check.get("at").and_then(car_store::value::number);
    let lifted = check.get("lifted").is_some_and(pyval::truthy);
    let continued = lifted && sent.is_some_and(|sent| sent >= at.unwrap_or(0.0));
    let mut merged = check.clone();
    merged.insert(Str::from("continued"), Value::Bool(continued));
    Value::Object(merged)
}

/// The listing adds these fields after the record's public description.
struct Listing<'a> {
    record: &'a Record,
    thread_enabled: bool,
    tier: Value,
    attempt_limit: Value,
    name: Value,
    project: Value,
    cwd_basename: Value,
    home: Value,
    /// Null while they cannot be read.
    once_words: Option<bool>,
    usage_check: Value,
}

impl Listing<'_> {
    fn render(self, enabled: &Value, watcher: &Value) -> Res<Value> {
        let mut item = describe_record(self.record, enabled, self.thread_enabled, watcher)?;
        item.insert(
            Str::from("thread_enabled"),
            Value::Bool(self.thread_enabled),
        );
        item.insert(Str::from("tier"), self.tier);
        item.insert(Str::from("attempt_limit"), self.attempt_limit);
        item.insert(Str::from("name"), self.name);
        item.insert(Str::from("project"), self.project);
        item.insert(Str::from("cwd_basename"), self.cwd_basename);
        item.insert(Str::from("home"), self.home);
        item.insert(
            Str::from("once_words"),
            self.once_words.map_or(Value::Null, Value::Bool),
        );
        item.insert(Str::from("usage_check"), self.usage_check);
        Ok(Value::Object(item))
    }
}

/// A list can be rendered from a tick or a one-shot query. Neither needs the other's storage.
struct ListingRead<'a> {
    rows: &'a [Record],
    enabled: bool,
    disabled: &'a BTreeSet<String>,
    tiers: &'a Map,
    watcher: Value,
}

impl Control {
    fn described(
        &self,
        state: &State,
        read: impl FnOnce(&Store) -> car_store::Result<Vec<Record>>,
        source: Option<&LocalSource>,
    ) -> Res<Vec<Value>> {
        let State::Current(store) = state else {
            return Err(crate::layer::upgrade_pending());
        };
        let rows = read(store).map_err(from_store)?;
        let settings_row = store.settings_facts().map_err(from_store)?;
        let disabled = look::disabled(store)?;
        let tiers = store.thread_tiers().map_err(from_store)?;
        let watcher = self.watcher(state)?;
        self.render_listing(
            store,
            ListingRead {
                rows: &rows,
                enabled: settings_row.enabled,
                disabled: &disabled,
                tiers: &tiers,
                watcher,
            },
            source,
        )
    }

    pub fn pending_with(
        &self,
        store: &Store,
        look: &Look,
        source: Option<&LocalSource>,
    ) -> Res<Vec<Value>> {
        let disabled = look.disabled.as_ref().map_err(Clone::clone)?;
        let tiers = look.tiers.as_ref().map_err(Clone::clone)?;
        // The description has always tolerated a missing or unreadable heartbeat.
        let watcher = self.watcher_value(
            self.watcher_running(),
            look.heartbeat.as_ref().ok().and_then(Option::as_ref),
        )?;
        self.render_listing(
            store,
            ListingRead {
                rows: &look.pending,
                enabled: look.settings.enabled,
                disabled,
                tiers,
                watcher,
            },
            source,
        )
    }

    fn render_listing(
        &self,
        store: &Store,
        read: ListingRead<'_>,
        source: Option<&LocalSource>,
    ) -> Res<Vec<Value>> {
        let ListingRead {
            rows,
            enabled,
            disabled,
            tiers,
            watcher,
        } = read;
        let values = self.get_settings()?;
        let attempts = values
            .get("max_recovery_attempts")
            .cloned()
            .unwrap_or(Value::Null);
        let others = other_homes(self, Some(get(&values, homes::FIELD)));
        // Each home's reader with the labels of every conversation listed from it, read at once (`LocalSource::identities`).
        let mut readers: Vec<(Str, BTreeMap<String, Map>)> = Vec::new();
        let named = |reader: &LocalSource, path: Option<&Str>| -> BTreeMap<String, Map> {
            reader
                .identities(
                    rows.iter()
                        .filter(|each| home_of(&others, each).map(|home| &home.path) == path)
                        .map(thread_text),
                )
                .into_iter()
                .map(|(thread, labels)| (thread.to_owned(), labels))
                .collect()
        };
        let own = source.map(|reader| named(reader, None)).unwrap_or_default();
        // None: the file is there and cannot be read now, which is not "none".
        let worded: Option<Vec<String>> = OnceWords::of(&self.paths.once_words_file, &*self.host)
            .read()
            .unwrap_or_else(|_| Some(Vec::new()))
            .map(|entries| entries.into_iter().map(|(key, _)| key).collect());
        let checked = store
            .usage_checks_shown(self.host.now() - 86400.0)
            .unwrap_or_default();
        let enabled = Value::Bool(enabled);
        let mut listed = Vec::new();
        for record in rows {
            let thread = thread_text(record);
            let home = home_of(&others, record);
            let mut labels = &own;
            if let (Some(OtherHome { path, .. }), Some(base)) = (home, source) {
                let at = readers.iter().position(|(each, _)| each == path);
                let at = match at {
                    Some(at) => at,
                    None => {
                        let made = path.as_str().and_then(|text| base.elsewhere(text).ok());
                        let found = made.map(|reader| named(&reader, Some(path)));
                        readers.push((path.clone(), found.unwrap_or_default()));
                        readers.len() - 1
                    }
                };
                labels = &readers[at].1;
            }
            let identity = labels.get(thread);
            let thread_enabled = !disabled.contains(thread);
            let said = |name: &str| {
                identity
                    .and_then(|labels| labels.get(name))
                    .cloned()
                    .unwrap_or(Value::Null)
            };
            let key = id_text(record);
            listed.push(
                Listing {
                    record,
                    thread_enabled,
                    tier: tiers.get(thread).cloned().unwrap_or(Value::Null),
                    // A usage limit is waited out, not tried a number of times.
                    attempt_limit: if record.as_ref().category()
                        == Field::Present(FailureCategory::UsageLimit)
                    {
                        Value::Null
                    } else {
                        attempts.clone()
                    },
                    name: said("name"),
                    project: said("project"),
                    cwd_basename: said("cwd_basename"),
                    home: home.map_or(Value::Null, |home| home.alias.clone()),
                    once_words: worded
                        .as_ref()
                        .map(|worded| worded.iter().any(|each| each == key)),
                    usage_check: usage_check(checked.get(key), record),
                }
                .render(&enabled, &watcher)?,
            );
        }
        Ok(listed)
    }

    /// Display names for conversations, read-only from Codex's own state, or None.
    pub fn labels(&self) -> Option<LocalSource> {
        LocalSource::new(self.host.os(), &self.host.codex_home(), None).ok()
    }

    pub fn list_pending(
        &self,
        include_terminal: bool,
        source: Option<&LocalSource>,
    ) -> Res<Vec<Value>> {
        let read = if include_terminal {
            Store::all_record_rows
        } else {
            Store::pending_records
        };
        self.described(&self.open(false)?, read, source)
    }

    /// Only a full History can have missed a more recent outcome.
    pub(crate) fn recent_outcomes(&self, source: Option<&LocalSource>) -> Res<Vec<Value>> {
        self.described(&self.open(false)?, Store::recent_outcome_records, source)
    }

    /// Recent recoveries, newest first. None the history was cleared of.
    pub fn history(&self, source: Option<&LocalSource>) -> Res<Vec<Value>> {
        let read = |store: &Store| store.history_records(false, HISTORY_ROWS);
        self.described(&self.open(false)?, read, source)
    }

    /// The history's records and every recovery that waits, oldest first, and whether older ones may be left out: what a
    /// model's list with the finished ones is. None the history was cleared of; one read, as one list is.
    pub fn history_and_waiting(&self) -> Res<(Vec<Value>, bool)> {
        let mut full = false;
        let read = |store: &Store| {
            let mut found = store.history_records(false, HISTORY_ROWS)?;
            full = found.len() as i64 >= HISTORY_ROWS;
            for waiting in store.pending_records()? {
                if !found.iter().any(|each| id_text(each) == id_text(&waiting)) {
                    found.push(waiting);
                }
            }
            pyval::sort_by(&mut found, &mut |a, b| {
                detected_at(a)
                    .total_cmp(&detected_at(b))
                    .then_with(|| id_text(a).cmp(id_text(b)))
            });
            Ok(found)
        };
        let listed = self.described(&self.open(false)?, read, None)?;
        Ok((listed, full))
    }

    /// The content-free journal of one recovery's whole chain, oldest first.
    pub fn timeline(&self, id: &Value) -> Res<Value> {
        let key = interruption_id(id)?;
        let store = self.open_current()?;
        let record = store
            .record(&InterruptionId::new(Str::from(key.as_str())))
            .map_err(from_store)?
            .ok_or(Refused::UnknownRecord)?;
        let origin = origin_text(&record);
        let mut events = store.events(None, Some(origin), 500).map_err(from_store)?;
        let mut chain = store.all_record_rows().map_err(from_store)?;
        chain.retain(|each| origin_text(each) == origin);
        drop(store);
        // Each recovery's last code. An owner is compared as stored: an entry may belong to none.
        let mut codes: Vec<(Value, Value)> = Vec::new();
        for event in &mut events {
            let owner = get(event, "interruption_id").clone();
            let before = codes.iter().position(|(each, _)| pyval::eq(each, &owner));
            let code = if !pyval::truthy(get(event, "to_state")) {
                None
            } else if let Some(before) = before
                && says_no_reason(event)
            {
                Some(codes[before].1.clone())
            } else {
                Some(code_after(event)?)
            };
            event.insert(
                Str::from("to_code"),
                code.as_ref().map_or(Value::Null, Value::clone),
            );
            match (code, before) {
                (Some(code), Some(before)) => codes[before].1 = code,
                (Some(code), None) => codes.push((owner, code)),
                (None, _) => {}
            }
        }
        Ok(object(vec![
            ("interruption_id", Value::from(key)),
            ("chain_origin_id", Value::from(origin)),
            (
                "events",
                Value::Array(events.into_iter().map(Value::Object).collect()),
            ),
            ("receipts", Value::Array(receipts(&chain))),
        ]))
    }

    /// The outcomes of the last `days`, or of every recovery there is for none, null and zero.
    pub fn statistics(&self, days: Option<&Value>) -> Res<Value> {
        let since = match days {
            Some(Value::Float(_) | Value::Int(_)) => days.and_then(car_store::value::number),
            _ => None,
        }
        .filter(|days| *days != 0.0)
        .map_or(0.0, |days| (self.host.now() - days * 86400.0).max(0.0));
        let store = self.open_current()?;
        let mut result = store.statistics(since, None).map_err(from_store)?;
        result.insert(
            Str::from("period_days"),
            days.cloned().unwrap_or(Value::Null),
        );
        Ok(Value::Object(result))
    }
}

/// Whether a journal entry changed a schedule or a flag and left the record in the state, and with the reason, it had.
fn says_no_reason(event: &Row) -> bool {
    pyval::eq(get(event, "from_state"), get(event, "to_state"))
        && text_of(event, "code").is_some_and(|word| REASON_UNCHANGED.contains(&word))
}

/// The public code of the state an entry moved its record to, for the reason it gives.
fn code_after(event: &Row) -> Res<Value> {
    let moved = object(vec![
        ("state", get(event, "to_state").clone()),
        ("last_error", get(event, "reason").clone()),
    ]);
    Ok(Value::from(public::public_code(&moved)?))
}

#[cfg(test)]
#[path = "receipt_chain.rs"]
mod receipt_chain;
