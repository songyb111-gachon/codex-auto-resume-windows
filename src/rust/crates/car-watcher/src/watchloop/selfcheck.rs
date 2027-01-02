//! The loop's self-check between ticks and the layout it says (`_self_check`, `_layout_said`).

use super::*;
mod disabled;
use car_codex::unknown::Counted;
use car_machine::domain::public::note::{
    Blocked, Field, LayoutVersion, SelfCheckNote, StoredNote, UnknownError, UnknownLabel,
    UpdatedFrom,
};
use car_machine::json::{Int, Str};
use car_machine::lax::Decode;
use std::collections::BTreeSet;

// The tray and headless surfaces offer notices after the minute note.
// A clean stop may be the last chance to persist an accepted receipt.
pub(super) fn flush_receipts(world: &mut dyn World, state: &mut Loop) {
    let Some(Value::Object(note)) = &mut state.self_check_written else {
        return;
    };
    if let Some(memory) = world.warning_memory() {
        let before = note.get("warning_receipts").cloned();
        memory.save_receipts(note);
        disabled::fit(note);
        if state.retry.write.is_none() && before.as_ref() == note.get("warning_receipts") {
            return;
        }
    } else {
        return;
    }
    if let Err(failed) = guarded(|| world.write_self_check(&Value::Object(note.clone()))) {
        world.record_failure("writing the self-check", &failed);
    }
}

impl Loop {
    /// Whether the watcher's own judge found that recovery cannot work here (the snapshot's `blocked`).
    pub fn blocked(&self) -> bool {
        self.self_check_written
            .as_ref()
            .and_then(StoredNote::read)
            .and_then(|note| note.field(Field::Blocked))
            .is_some_and(|word| !matches!(word, Value::Null))
    }
}

#[derive(Default)]
pub(super) struct Retry {
    pub(super) notice: Option<f64>,
    write: Option<f64>,
    pub(super) clear: all_wait::Clear,
}

impl Retry {
    pub(super) fn due(last: Option<f64>, now: f64) -> bool {
        last.is_none_or(|at| now < at || now - at >= impossible::LOOK_EVERY_SECONDS)
    }
}

/// `_self_check(store, engine, started)`: one tick of the watcher's judge of its own looks, and what it says written
/// beside the heartbeat, only when that changed.
pub(super) fn self_check(
    world: &mut dyn World,
    state: &mut Loop,
    store: &Store,
    mut engine: Option<&mut Box<dyn TickEngine>>,
    started: f64,
    power: bool,
) {
    let mut samples = Vec::new();
    let mut judge = state.judge.take().unwrap_or_default();
    let now = world.now();
    let mut look = all_wait::Look {
        power,
        ..Default::default()
    };
    let looked = guarded(|| {
        let missing = engine.is_none() && world.settings_good();
        let unreadable = engine
            .as_deref()
            .is_some_and(|engine| engine.detection_failed() == Some(true));
        let runs = if missing || unreadable {
            let running = state
                .build_retry
                .running
                .unwrap_or_else(|| world.app_runs() == Some(true));
            state.build_retry.was_running = running;
            running
        } else {
            false
        };
        let mut facts = BTreeMap::new();
        facts.insert("engine_missing", missing);
        facts.insert("history_unreadable", unreadable);
        if runs {
            look.detection = Some(if missing {
                "engine_missing"
            } else {
                "history_unreadable"
            });
        }
        if !state.build_retry.skipped || !runs {
            judge.tick(runs, &facts);
        }
        match &mut engine {
            None => judge.look(now, false, &BTreeMap::new()),
            Some(engine) => {
                if now - state.judged_at >= impossible::LOOK_EVERY_SECONDS || now < state.judged_at
                {
                    state.judged_at = now;
                    let (runs, facts) = world.recovery_facts(store, &mut ***engine)?;
                    look.sampled = true;
                    if runs == Some(true) {
                        look.rule = ["stale_database", "locks_unread", "held_elsewhere"]
                            .into_iter()
                            .find(|key| facts.get(key) == Some(&Some(true)));
                    }
                    judge.look(now, runs == Some(true), &facts);
                    state.unknown_error =
                        unknown_errors(&mut ***engine, now, state.unknown_error.take());
                    if let Ok(main) = guarded(|| unknown_labels(&mut ***engine, store, now, "")) {
                        samples.push(main);
                    }
                    for run in state
                        .homes
                        .runs
                        .iter_mut()
                        .filter(|r| !r.retiring)
                        .take(car_policy::settings::homes::MAX_EXTRA)
                    {
                        if let Ok(other) =
                            guarded(|| unknown_labels(&mut *run.engine, store, now, &run.key))
                        {
                            samples.push(other);
                        }
                    }
                }
            }
        }
        Ok(())
    });
    if let Err(failed) = looked {
        state.retry.clear = Default::default();
        world.record_failure("the self-check", &failed);
        judge.look(now, false, &BTreeMap::new());
    }
    let layout = guarded(|| layout_said(world)).unwrap_or_else(|failed| {
        world.record_failure("the self-check", &failed);
        LayoutSaid::default()
    });
    let word = judge.word(now).as_deref().and_then(Blocked::parse);
    state.judge = Some(judge);
    let first = state.self_check_written.is_none();
    if first {
        state.self_check_written = world.previous_check();
        if let Some(memory) = world.warning_memory() {
            memory.restore_receipts(state.self_check_written.as_ref());
        }
    }
    let pointer = world.edition_badge().is_some();
    if !samples.is_empty() {
        // One diagnostic slot, but each active home can have a different
        // unfamiliar label. They share the same bounded notice memory.
        let changed = samples.iter().map(|s| s.changed).sum();
        let mut latest = Labels::default();
        let mut offered = BTreeSet::new();
        for sample in samples {
            if !sample.covered
                && let Some(newest) = &sample.newest
            {
                let engine = sample.engine(&layout);
                told_label(world, state, (newest, engine, pointer), &mut offered);
            }
            if sample.at > latest.at {
                latest = sample;
            }
        }
        latest.changed = changed;
        state.labels = latest;
        look.checked_labels = true;
    }
    let label = state
        .labels
        .newest
        .as_ref()
        .map(|newest| Value::Object(labelled(newest, state.labels.engine(&layout), pointer)));
    let unknown = state.unknown_error.as_ref().map(UnknownCode::cell);
    let untested = layout.untested.as_deref().map(Value::from);
    let updated = layout.updated_from.clone().map(Value::Str);
    let mut fresh = SelfCheckNote::new(started);
    if let Some(blocked) = word {
        fresh = fresh.blocked(blocked);
    }
    if let Some(error) = unknown.as_ref().and_then(UnknownError::new) {
        fresh = fresh.unknown_error(error);
    }
    if let Some(layout) = untested.as_ref().and_then(LayoutVersion::new) {
        fresh = fresh.layout_untested(layout);
    }
    if let Some(version) = updated.as_ref().and_then(UpdatedFrom::new) {
        fresh = fresh.updated_from(version);
    }
    if let Some(detail) = label.as_ref().and_then(UnknownLabel::new) {
        fresh = fresh.unknown_label(detail);
    }
    let mut written = fresh.to_value();
    if let Value::Object(note) = &mut written {
        if let Some(memory) = world.warning_memory() {
            memory.save_receipts(note);
        }
        // Carry even an unrecognized cell until the guarded look replaces it.
        if let Some(cell) = state
            .self_check_written
            .as_ref()
            .and_then(StoredNote::read)
            .and_then(|before| before.field(Field::AllWait))
        {
            note.insert("all_wait".into(), cell.clone());
        }
        match guarded(|| {
            look.apply(
                world,
                store,
                state,
                engine.as_ref().map(|e| &***e),
                note,
                (now, layout.engine.as_deref()),
            )
        }) {
            Ok(Some((detail, key))) => {
                // Only queue admission is a receipt. A crash before saving it can
                // repeat a notice, never silence one the queue refused.
                let result = guarded(|| world.queue_warning("all_wait", detail));
                if matches!(result, Ok(true)) {
                    all_wait::accepted(note, key);
                    state.retry.notice = None;
                } else {
                    state.retry.notice = Some(now);
                    if let Err(error) = result {
                        world.record_failure("the recovery wait notice", &error);
                    }
                }
            }
            Ok(None) => {}
            Err(failed) => {
                state.retry.clear = Default::default();
                world.record_failure("checking due recoveries", &failed);
            }
        }
    }
    if let Value::Object(note) = &mut written {
        let main = engine
            .as_ref()
            .into_iter()
            .map(|e| ("", e.disabled_stops()));
        let other = state
            .homes
            .runs
            .iter()
            .filter(|r| !r.retiring)
            .map(|r| (r.key.as_str(), r.engine.disabled_stops()));
        disabled::write(note, main.chain(other));
    }
    if !Retry::due(state.retry.write, now) {
        state.self_check_written = Some(written);
        return;
    }
    if !first
        && state.retry.write.is_none()
        && state
            .self_check_written
            .as_ref()
            .is_some_and(|before| *before == written)
    {
        return;
    }
    match guarded(|| world.write_self_check(&written)) {
        Ok(()) => {
            state.retry.write = None;
            if let Some(blocked) = word {
                world.info(&format!("self-check: {}", blocked.as_str()));
            }
        }
        Err(failed) => {
            state.retry.write = Some(now);
            world.record_failure("writing the self-check", &failed);
        }
    }
    state.self_check_written = Some(written);
}

/// What the last look at Codex's layout says to the note, each absent where it says nothing.
#[derive(Default)]
struct LayoutSaid {
    /// Codex's version where the app runs in a layout this version has not been tested on.
    untested: Option<String>,
    /// The version of this product it was updated from where no look since has paired a server, as it was stored.
    updated_from: Option<Str>,
    /// v0.6.27 beta.2: the Codex engine's version, the engine a label was seen on.
    engine: Option<String>,
}

/// `_layout_said()`.
fn layout_said(world: &mut dyn World) -> Res<LayoutSaid> {
    use car_machine::domain::public::version_word;
    let Ok(kept) = world.layout()?.into_object() else {
        return Ok(LayoutSaid::default());
    };
    let is = |name: &str, on: bool| kept.get(name).and_then(bool::decode) == Some(on);
    let engine = kept.get("engine_version").and_then(version_word);
    // `type(found.get(name)) is int and found[name] > 0`: a bool is not an int here, and one of any size counts.
    let some = |count: &Int| {
        count
            .as_i64()
            .map_or_else(|| !count.to_string().starts_with('-'), |count| count > 0)
    };
    let app_open = match kept.get("layout") {
        Some(Value::Object(found)) => ["mains", "helpers"]
            .iter()
            .any(|name| matches!(found.get(*name), Some(Value::Int(count)) if some(count))),
        _ => false,
    };
    let untested = if app_open && is("catalogued", false) {
        kept.get("app_version")
            .and_then(version_word)
            .or_else(|| engine.clone())
    } else {
        None
    };
    let updated_from = if is("unpaired_after_update", true) {
        kept.get("updated_from").and_then(Str::decode)
    } else {
        None
    };
    Ok(LayoutSaid {
        untested,
        updated_from,
        engine,
    })
}

/// v0.6.27 beta.2: `_unknown_labels(engine, now)`: the newest label of Codex's (a `thread_source` or an
/// originator) that no list of this version knows, among the conversations passed over for their kind in the last day,
/// with how many conversations carry it - `{kind, word, count}` - or null. A look that fails keeps what was kept.
pub(super) struct Labels {
    newest: Option<Counted>,
    at: f64,
    /// The version of an extra home's own engine, which can be known to say none. The default home has the layout's.
    version: Option<Option<String>>,
    pub(super) changed: i64,
    covered: bool,
}

impl Default for Labels {
    fn default() -> Self {
        Self {
            newest: None,
            at: f64::NEG_INFINITY,
            version: None,
            changed: 0,
            covered: false,
        }
    }
}

impl Labels {
    fn engine<'a>(&'a self, layout: &'a LayoutSaid) -> Option<&'a str> {
        self.version.as_ref().unwrap_or(&layout.engine).as_deref()
    }
}

fn unknown_labels(engine: &mut dyn TickEngine, store: &Store, now: f64, home: &str) -> Res<Labels> {
    use car_codex::unknown;
    use car_machine::pyval::text;
    let rows = engine.passed_over((now - 86_400.0).max(0.0))?;
    let newest = unknown::newest(&rows);
    let mut candidates = BTreeMap::new();
    for row in &rows {
        if let Value::Object(row) = row
            && !row.contains_key("history_outdated")
            && let Some(Value::Bool(proved)) = row.get("changed_history")
            && let Some(id) = row.get("thread_id").and_then(text)
            && candidates.len() < 999_999
        {
            *candidates.entry(id).or_insert(false) |= *proved;
        }
    }
    store.check_changed_threads(home, &mut candidates)?;
    // Keep the label in Diagnostics, but do not toast the same failure twice.
    let mut covered = false;
    let mut at = f64::NEG_INFINITY;
    if let Some(top) = &newest {
        let mut latest = None;
        for row in &rows {
            if let Value::Object(m) = row
                && m.get("kind")
                    .and_then(text)
                    .and_then(unknown::unknown_label)
                    .as_ref()
                    == Some(&top.label)
            {
                let time = m
                    .get("completed_at")
                    .and_then(|v| car_machine::scalar::number_of(v).ok())
                    .unwrap_or(0.);
                // Source priority uses max_by, which keeps the last tie.
                if time >= at {
                    at = time;
                    latest = Some(m);
                }
            }
        }
        if let Some(m) = latest {
            covered = m.contains_key("history_outdated");
            if let Some(id) = m.get("thread_id").and_then(text)
                && let Some(proved) = candidates.get(id)
            {
                covered = *proved || !store.thread_enabled(id)?;
            }
        }
    }
    Ok(Labels {
        at,
        version: (!home.is_empty() && newest.is_some())
            .then(|| car_machine::domain::public::version_word(&engine.version_seen())),
        newest,
        changed: candidates.values().filter(|v| **v).count() as i64,
        covered,
    })
}

/// The note's `unknown_label` - the count's `{kind, word, count}` with the Codex version it was seen on and whether
/// the edition has a way to take such a conversation up.
fn labelled(counted: &Counted, engine: Option<&str>, pointer: bool) -> Map {
    let mut label = car_codex::unknown::cell(counted)
        .into_object()
        .unwrap_or_default();
    label.insert("engine".into(), engine.map_or(Value::Null, Value::from));
    label.insert("pointer".into(), Value::Bool(pointer));
    label
}

/// How many labels' notices a watcher remembers (the plug's notices are held to 64 as well).
const TOLD_LABELS: usize = 64;

/// One notice per Codex version and label, in this watcher's life: told the first time the label is seen on that
/// engine, never again while it lasts however its count moves.
fn told_label(
    world: &mut dyn World,
    state: &mut Loop,
    (counted, engine, pointer): (&Counted, Option<&str>, bool),
    offered: &mut BTreeSet<String>,
) {
    let key = format!(
        "label|{}|{}|{}",
        engine.unwrap_or_default(),
        counted.label.kind,
        counted.label.word
    );
    if !offered.insert(key.clone())
        || state.told_labels.contains(&key)
        || world.warning_memory().is_some_and(|m| m.label_seen(&key))
        || !car_policy::settings::notification_enabled(
            &world.values(),
            crate::notices::governing("unknown_label"),
        )
        .unwrap_or(false)
    {
        return;
    }
    match guarded(|| world.queue_warning("unknown_label", labelled(counted, engine, pointer))) {
        Ok(true) => {
            if let Some(memory) = world.warning_memory() {
                memory.accepted_label(&key);
            }
            state.told_labels.push(key);
            if state.told_labels.len() > TOLD_LABELS {
                state.told_labels.remove(0);
            }
        }
        Ok(false) => {}
        Err(failed) => world.record_failure("the unknown-label notice", &failed),
    }
}

/// An error code of Codex's that this version does not know, and how many of the latest turns failed with it.
pub(super) struct UnknownCode {
    code: Str,
    count: usize,
}

impl UnknownCode {
    fn cell(&self) -> Value {
        Value::Object(Map::from([
            ("code".into(), Value::Str(self.code.clone())),
            ("count".into(), Value::from(self.count as i64)),
        ]))
    }
}

/// `_unknown_errors(engine, now)`: the newest unknown code of the last day. A look that fails keeps what was kept.
fn unknown_errors(
    engine: &mut dyn TickEngine,
    now: f64,
    kept: Option<UnknownCode>,
) -> Option<UnknownCode> {
    use car_machine::pyval::{eq, greater, truthy};
    let Ok(read) = guarded(|| engine.latest_failures((now - 86_400.0).max(0.0))) else {
        return kept;
    };
    // When a turn ended is Codex's own cell, of whatever kind it wrote: compared as it stands, nothing as zero.
    let zero = Value::from(0);
    let mut found: Vec<(&Value, Str)> = Vec::new();
    for entry in &read {
        if let Value::Object(row) = entry
            && let Ok(code) = car_policy::classify::failures::unknown_code(entry)
            && let Some(code) = Str::decode(&code)
        {
            let at = row.get("completed_at").filter(|at| truthy(at));
            found.push((at.unwrap_or(&zero), code));
        }
    }
    // max(found): by time, then by code. Times that cannot be compared leave the first.
    let mut newest = found.first()?;
    for each in &found[1..] {
        if greater(each.0, newest.0).unwrap_or(false) || (eq(each.0, newest.0) && each.1 > newest.1)
        {
            newest = each;
        }
    }
    Some(UnknownCode {
        code: newest.1.clone(),
        count: found.iter().filter(|(_, code)| *code == newest.1).count(),
    })
}

#[cfg(test)]
mod nu5_tests {
    use super::*;

    fn counted() -> Counted {
        Counted {
            label: car_codex::unknown::Label {
                kind: "thread_source",
                word: "brand_new".into(),
            },
            count: 3,
        }
    }

    #[test]
    fn nu5_a_counted_label_carries_its_engine_and_the_editions_pointer() {
        let cell = labelled(&counted(), Some("26.1.2"), true);
        assert_eq!(cell.get("kind"), Some(&Value::from("thread_source")));
        assert_eq!(cell.get("word"), Some(&Value::from("brand_new")));
        assert_eq!(cell.get("count"), Some(&Value::from(3_i64)));
        assert_eq!(cell.get("engine"), Some(&Value::from("26.1.2")));
        assert_eq!(cell.get("pointer"), Some(&Value::Bool(true)));
        let cell = labelled(&counted(), None, false);
        assert_eq!(cell.get("engine"), Some(&Value::Null));
        assert_eq!(cell.get("pointer"), Some(&Value::Bool(false)));
    }
}
