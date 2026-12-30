//! Every seam of the engine as one script: each call is written down with its arguments, and answers what the case set.
use car_engine::py::row;
use car_engine::seam::{Claimed, Correlate, Withdrawn};
use car_engine::{
    Backend, Claim, Engine, Given, LaunchGuard, OnceWords, Register, Row, Source, Store,
};
use car_machine::json::{self, Map, Options, Str, Value, Value::Null};
use car_machine::pyval::Py;
use car_policy::classify::clock::{LocalClock, Tm};
use car_policy::classify::gates::Vector;
use car_policy::plug::{Alternative, Answer, Guarded, Hook, HookFailed, Plug, Point, Unloaded};
use car_policy::settings::os::Os;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

pub const NOW: f64 = 1_790_000_000.0;
pub const KEY: &str = "00000000000000000000000000000000000000000000000000000000000000a1";

pub type Reply = Py<Value>;

#[derive(Clone, Default)]
pub struct Script {
    pub said: Arc<Mutex<Vec<String>>>,
    pub answers: Arc<Mutex<BTreeMap<&'static str, Reply>>>,
    /// What the store holds. A registration or a claim puts `later` here.
    pub current: Arc<Mutex<Option<Row>>>,
    pub later: Arc<Mutex<Option<Row>>>,
    pub plug: Arc<Mutex<Option<BTreeMap<&'static str, Alternative>>>>,
    pub home: String,
    pub settings: Row,
    pub words: bool,
}

/// JSON has no NaN and no infinity: they are written as those words.
pub fn shown(value: &Value) -> String {
    fn written(value: &Value) -> Value {
        match value {
            Value::Float(number) if !number.is_finite() => Value::from(number.to_string().as_str()),
            Value::Array(items) => Value::Array(items.iter().map(written).collect()),
            Value::Object(row) => {
                Value::Object(row.iter().map(|(k, v)| (k.clone(), written(v))).collect())
            }
            _ => value.clone(),
        }
    }
    json::to_string(&written(value), &Options::new()).unwrap()
}

pub fn object(pairs: Vec<(&str, Value)>) -> Value {
    Value::Object(row(pairs))
}

fn fields(value: &Value) -> &Row {
    static NONE: std::sync::LazyLock<Row> = std::sync::LazyLock::new(Row::new);
    match value {
        Value::Object(row) => row,
        _ => &NONE,
    }
}

fn map(answer: Reply) -> Py<Map> {
    Ok(answer?.into_object().unwrap_or_default())
}

fn array(answer: Value) -> Vec<Value> {
    match &answer {
        Value::Array(items) => items.clone(),
        _ => Vec::new(),
    }
}

fn maps(answer: Reply) -> Py<Vec<Map>> {
    let rows = array(answer?);
    Ok(rows
        .into_iter()
        .filter_map(|row| row.into_object().ok())
        .collect())
}

fn maybe(answer: Reply) -> Py<Option<Map>> {
    Ok(answer?.into_object().ok())
}

fn yes(answer: Reply) -> Py<bool> {
    Ok(answer? == Value::Bool(true))
}

fn count(answer: Reply) -> Py<i64> {
    Ok(match &answer? {
        Value::Int(number) => number.as_i64().unwrap_or(0),
        _ => 0,
    })
}

fn gates(vector: &Vector) -> String {
    let said = vector.0.iter();
    said.map(|(name, (state, why))| format!("{name}/{state}/{why}"))
        .collect::<Vec<_>>()
        .join(" ")
}

macro_rules! said {
    ($self:expr, $name:literal $(, $arg:expr)*) => {
        $self.ask($name, &[$($arg.to_string()),*])
    };
}

impl Script {
    pub fn set(&self, name: &'static str, reply: Reply) {
        self.answers.lock().unwrap().insert(name, reply);
    }

    fn note(&self, line: String) {
        self.said.lock().unwrap().push(line);
    }

    fn ask(&self, name: &'static str, args: &[String]) -> Reply {
        self.note(format!("{name}({})", args.join(",")));
        self.answers
            .lock()
            .unwrap()
            .get(name)
            .cloned()
            .unwrap_or(Ok(Null))
    }

    pub fn engine(&self) -> Engine {
        let (clock, log, notify, lock) = (self.clone(), self.clone(), self.clone(), self.clone());
        let (network, state) = (self.clone(), self.clone());
        let mut engine = Engine::new(
            Box::new(self.clone()),
            Box::new(self.clone()),
            Box::new(self.clone()),
            Given {
                dispatch_lock: None,
                clock: Box::new(move || {
                    clock.note("clock".into());
                    NOW
                }),
                log: Some(Box::new(move |thread, event, detail| {
                    log.note(format!("LOG {thread:?} {event} {}", shown(detail)))
                })),
                options: Map::new(),
                notify: Some(Box::new(move |event, payload| {
                    said!(
                        notify,
                        "notify",
                        event,
                        shown(&Value::Object(payload.clone()))
                    )
                    .map(|_| ())
                })),
                language: Some("en".into()),
                home_lock: Some(Box::new(move || {
                    lock.note("home_lock".into());
                    Ok(true)
                })),
                engine_state: Some(Box::new(move || {
                    state.note("engine_state".into());
                    Ok(Value::from("verified"))
                })),
                plug: match &*self.plug.lock().unwrap() {
                    None => Arc::new(Guarded::null()),
                    Some(_) => Arc::new(Guarded::new(Box::new(self.clone()))),
                },
                connectivity: Some(Box::new(move || said!(network, "connectivity"))),
                home_key: self.home.clone(),
                open_store: false,
                once_words: self
                    .words
                    .then(|| Box::new(self.clone()) as Box<dyn OnceWords>),
                draw: Box::new(|| 0.5),
                local: Box::new(Clock),
                environ: Box::new(|_| None),
                windows_languages: Box::new(Vec::new),
                os: Arc::new(Paths),
            },
        );
        engine.apply_policy(&Value::Object(self.settings.clone()), None);
        engine.monotonic = Box::new(|| 1000.0);
        self.said.lock().unwrap().clear();
        engine
    }
}

/// A place whose clock is UTC, and which knows no moment past the year 9999.
struct Clock;
impl LocalClock for Clock {
    fn localtime(&self, seconds: f64) -> Py<Tm> {
        if !seconds.is_finite() || !(0.0..253_402_300_800.0).contains(&seconds) {
            return Err("OverflowError");
        }
        let whole = seconds as i64;
        let (day, left) = (whole / 86_400, whole % 86_400);
        // Days since 1 March of year 0, in eras of 400 years.
        let past = day + 719_468;
        let (era, in_era) = (past / 146_097, past % 146_097);
        let years = (in_era - in_era / 1460 + in_era / 36_524 - in_era / 146_096) / 365;
        let in_year = in_era - (365 * years + years / 4 - years / 100);
        let month = (5 * in_year + 2) / 153;
        let mon = if month < 10 { month + 3 } else { month - 9 };
        Ok(Tm {
            year: years + era * 400 + i64::from(mon <= 2),
            mon,
            mday: in_year - (153 * month + 2) / 5 + 1,
            hour: left / 3600,
            min: left / 60 % 60,
            sec: left % 60,
            wday: (day + 3) % 7,
        })
    }
    fn mktime(&self, _: i64, _: i64, _: i64, _: i64, _: i64, _: i64) -> Py<f64> {
        panic!("unexpected mktime")
    }
}

struct Paths;
impl Os for Paths {
    fn is_symlink(&self, _: &Path) -> bool {
        false
    }
    fn is_junction(&self, _: &Path) -> bool {
        false
    }
    fn normcase(&self, text: &[u16]) -> Vec<u16> {
        text.to_vec()
    }
    fn abspath(&self, text: &[u16]) -> Vec<u16> {
        text.to_vec()
    }
    fn resolve(&self, text: &[u16]) -> Result<Vec<u16>, &'static str> {
        Ok(text.to_vec())
    }
}

impl car_scheduler::Store for Script {
    fn get(&self, key: &str) -> Py<Option<Row>> {
        said!(self, "get", key)?;
        if let Some(Ok(Value::Object(other))) = self.answers.lock().unwrap().get("get other")
            && key != KEY
        {
            return Ok(Some(other.clone()));
        }
        Ok(self.current.lock().unwrap().clone())
    }
    fn update(&self, key: &str, set: &Row, at: Option<f64>, event: Option<&str>, _: i64) -> Py<()> {
        let set = shown(&Value::Object(set.clone()));
        said!(
            self,
            "UPDATE",
            key,
            set,
            format!("{at:?}"),
            format!("{event:?}")
        )
        .map(|_| ())
    }
    fn thread_enabled(&self, thread: &str) -> Py<bool> {
        Ok(said!(self, "thread_enabled", thread)? != Value::Bool(false))
    }
    fn settings(&self) -> Py<Row> {
        map(said!(self, "settings"))
    }
    fn correlate(&self, key: &str, turn: &str, _: f64, options: &Correlate) -> Py<bool> {
        yes(said!(self, "CORRELATE", key, turn, format!("{options:?}")))
    }
    fn release_withdrawn(&self, key: &str, _: f64, _: &Withdrawn) -> Py<bool> {
        yes(said!(self, "RELEASE_WITHDRAWN", key))
    }
    fn records_where(
        &self,
        states: &[&str],
        home: Option<&str>,
        wanted: &mut dyn FnMut(&Row) -> bool,
    ) -> Py<Vec<Row>> {
        let rows = maps(said!(self, "records", states.len(), format!("{home:?}")))?;
        Ok(rows.into_iter().filter(|row| wanted(row)).collect())
    }
}

impl Store for Script {
    fn owns_record(&self, key: &str, folder: &str) -> Result<bool, car_machine::lax::Fault> {
        self.note(format!("owns({key},{folder})"));
        Ok(true)
    }
    fn entered_before(&self, key: &str, state: &str) -> Py<bool> {
        yes(said!(self, "entered_before", key, state))
    }
    fn usage_check_asked(&self, key: &str, _: f64) -> Py<Value> {
        said!(self, "usage_check_asked", key)
    }
    fn record_gates(&self, key: &str, vector: &Vector, _: f64) -> Py<()> {
        said!(self, "GATES", key, gates(vector)).map(|_| ())
    }
    fn record_would_send(&self, key: &str, vector: &Vector, _: f64, next: f64) -> Py<bool> {
        yes(said!(self, "WOULD_SEND", key, gates(vector), next))
    }
    fn submission_guard(&self, key: &str, body: &mut dyn FnMut(bool) -> Value) -> Py<Value> {
        said!(self, "guard", key)?;
        Ok(body(true))
    }
    fn recent_claims(&self, thread: &str, since: f64) -> Py<Vec<Value>> {
        Ok(array(said!(self, "recent_claims", thread, since)?))
    }
    fn recent_claim_count(&self, thread: &str, _: f64) -> Py<i64> {
        count(said!(self, "recent_claim_count", thread))
    }
    fn others_in_flight(&self, thread: &str, key: &str) -> Py<i64> {
        count(said!(self, "others_in_flight", thread, key))
    }
    fn reserve_detailed(&self, key: &str, _: f64, claim: &Claim) -> Py<Claimed> {
        let told = format!(
            "{:?} {:?} {:?} {:?} {} {:?}",
            claim.limits, claim.carried, claim.quiet_until, claim.relaxed, claim.forced, claim.caps
        );
        Ok(
            match &said!(self, "CLAIM", key, gates(&claim.gates), told)? {
                Value::Array(refused) => (
                    false,
                    refused
                        .first()
                        .and_then(car_engine::py::text)
                        .map(str::to_owned),
                    refused
                        .get(1)
                        .and_then(car_engine::py::text)
                        .map(str::to_owned),
                ),
                _ => {
                    if let Some(row) = self.later.lock().unwrap().take() {
                        self.current.lock().unwrap().replace(row);
                    } else if let Some(row) = self.current.lock().unwrap().as_mut() {
                        row.insert("state".into(), "submitting".into());
                        row.insert("submitted_at".into(), Value::Float(NOW));
                    }
                    (true, None, None)
                }
            },
        )
    }
    fn refund_launch(
        &self,
        before: &Row,
        stamp: &Value,
        target: &str,
        reason: &str,
        _: f64,
        next: f64,
    ) -> Py<bool> {
        let key = shown(before.get("interruption_id").unwrap_or(&Null));
        yes(said!(
            self,
            "REFUND",
            key,
            shown(stamp),
            target,
            reason,
            next
        ))
    }
    fn release_claim(&self, key: &str, to: &str, why: &str, _: f64, at: Option<f64>) -> Py<bool> {
        yes(said!(self, "RELEASE", key, to, why, format!("{at:?}")))
    }
    fn claimed_on_thread(&self, thread: &str) -> Py<Vec<Row>> {
        maps(said!(self, "claimed", thread))
    }
    fn chain_parent(&self, thread: &str, turn: &str, owner: Option<&str>) -> Py<Option<Row>> {
        maybe(said!(
            self,
            "chain_parent",
            thread,
            turn,
            format!("{owner:?}")
        ))
    }
    fn register(&self, detection: &Row, _: f64, options: &Register) -> Py<bool> {
        let detection = shown(&Value::Object(detection.clone()));
        let told = yes(said!(self, "REGISTER", detection, format!("{options:?}")))?;
        *self.current.lock().unwrap() = self.later.lock().unwrap().take();
        Ok(told)
    }
    fn thread_tier(&self, thread: &str) -> Py<Value> {
        said!(self, "thread_tier", thread)
    }
    fn enrol_conversation(&self, thread: &str, tier: &str, _: f64) -> Py<bool> {
        yes(said!(self, "ENROL", thread, tier))
    }
    fn hold_changed(&self, key: &str, print: &Value, _: f64) -> Py<bool> {
        yes(said!(self, "HOLD_CHANGED", key, shown(print)))
    }
    fn hold_waiting(&self, keys: &[String], hold: &str, _: f64) -> Py<i64> {
        count(said!(self, "HOLD_WAITING", keys.join("+"), hold))
    }
    fn cancel_waiting(&self, keys: &[String], _: f64, why: &str) -> Py<Vec<Value>> {
        said!(self, "CANCEL_WAITING", keys.join("+"), why).map(|_| Vec::new())
    }
    fn open_objection_window(&self, key: &str, until: f64, _: f64) -> Py<bool> {
        yes(said!(self, "OBJECTION", key, until))
    }
    fn raise_notice(&self, key: &str, thread: &str, kind: &str, _: f64) -> Py<bool> {
        yes(said!(self, "NOTICE", key, thread, kind))
    }
    fn watcher_status(&self) -> Py<Option<Row>> {
        maybe(said!(self, "watcher_status"))
    }
    fn usage_checks_asked(&self, _: f64) -> Py<Row> {
        map(said!(self, "usage_checks_asked"))
    }
    fn usage_not_checked(&self, key: &str, _: f64, why: &str) -> Py<()> {
        said!(self, "USAGE_NOT_CHECKED", key, why).map(|_| ())
    }
    fn usage_check_taken(&self, key: &str) -> Py<Value> {
        said!(self, "USAGE_TAKEN", key)
    }
    fn usage_answered(&self, key: &str, asked: f64, _: f64, read: &str) -> Py<Option<Row>> {
        maybe(said!(self, "USAGE_ANSWERED", key, asked, read))
    }
    fn retried_at(&self, key: &str, at: f64) -> Result<bool, car_machine::lax::Fault> {
        yes(said!(self, "retried_at", key, at)).map_err(car_machine::lax::Fault::from_class)
    }
    fn early_check_asked(&self, _: f64) -> Py<bool> {
        yes(said!(self, "early_check_asked"))
    }
    fn early_check_taken(&self) -> Py<()> {
        said!(self, "EARLY_TAKEN").map(|_| ())
    }
}

impl car_scheduler::Source for Script {
    fn marker_rows(&self, thread: &str, marker: &str) -> Py<Vec<Map>> {
        maps(said!(self, "marker_rows", thread, marker))
    }
    fn queued_rows(&self, thread: &str, marker: &str) -> Py<Vec<Map>> {
        maps(said!(self, "queued_rows", thread, marker))
    }
    fn queue_row(&self, thread: &str, queue: &str, marker: &str) -> Py<Map> {
        map(said!(self, "queue_row", thread, queue, marker))
    }
    fn later_turns(
        &self,
        thread: &str,
        at: &Value,
        turn: Option<&str>,
        proof: &str,
    ) -> Py<Vec<Map>> {
        maps(said!(
            self,
            "later_turns",
            thread,
            shown(at),
            format!("{turn:?}"),
            proof
        ))
    }
    fn foreign_queued(&self, thread: &str, marker: &str) -> Py<i64> {
        count(said!(self, "foreign_queued", thread, marker))
    }
}

impl Source for Script {
    fn gone(&self, thread: &str) -> Option<bool> {
        said!(self, "gone", thread)
            .ok()
            .map(|gone| gone == Value::Bool(true))
    }
    fn latest(&self, thread: &str) -> Py<Option<Map>> {
        maybe(said!(self, "latest", thread))
    }
    fn progress(&self, thread: &str, at: &Value, turn: Option<&str>) -> Py<Map> {
        map(said!(
            self,
            "progress",
            thread,
            shown(at),
            format!("{turn:?}")
        ))
    }
    fn latest_failures(&self, since: f64, needs: &[&str], all: bool, shapes: bool) -> Py<Vec<Map>> {
        maps(said!(
            self,
            "latest_failures",
            since,
            needs.join("+"),
            all,
            shapes
        ))
    }
    fn passed_over(&self, since: f64, before: f64, _: &BTreeSet<String>) -> Py<Map> {
        map(said!(self, "passed_over", since, before))
    }
    fn reset_hint(&self, thread: &str, turn: &str) -> Py<Map> {
        map(said!(self, "reset_hint", thread, turn))
    }
    fn failure_snapshot(&self, thread: &str, turn: &str) -> Py<Map> {
        map(said!(self, "failure_snapshot", thread, turn))
    }
    fn corroborates(&self) -> bool {
        said!(self, "corroborates") == Ok(Value::Bool(true))
    }
    fn turn_markers(&self, thread: &str, turn: &str, markers: &[String]) -> Py<Vec<String>> {
        let found = array(said!(
            self,
            "turn_markers",
            thread,
            turn,
            markers.join("+")
        )?);
        let found = found.iter().filter_map(car_engine::py::text);
        Ok(found.map(str::to_owned).collect())
    }
    fn turn_progress(&self, thread: &str, turn: &str) -> Py<Option<bool>> {
        Ok(match said!(self, "turn_progress", thread, turn)? {
            Value::Bool(found) => Some(found),
            _ => None,
        })
    }
    fn turn_observation(&self, thread: &str, turn: &str, proof: &str) -> Py<Map> {
        map(said!(self, "turn_observation", thread, turn, proof))
    }
    fn marker_presence(&self, thread: &str, proof: &str) -> Py<Map> {
        map(said!(self, "marker_presence", thread, proof))
    }
    fn projection(&self, thread: &str) -> Py<Map> {
        map(said!(self, "projection", thread))
    }
    fn project_key(&self, thread: &str) -> Py<Option<String>> {
        said!(self, "project_key", thread).map(|_| None)
    }
    fn task_facts(&self, thread: &str, print: bool, tokens: bool) -> Py<Map> {
        map(said!(self, "task_facts", thread, print, tokens))
    }
    fn stalled_turns(&self, _: f64, _: f64, _: f64) -> Py<Vec<Map>> {
        maps(said!(self, "stalled_turns"))
    }
    fn activity(&self, threads: &[String], _: f64, booted: &Value) -> Py<Map> {
        map(said!(self, "activity", threads.join("+"), shown(booted)))
    }
    fn newer_than_engine(&self, thread: &str, _: &BTreeSet<String>, _: &Value) -> Py<bool> {
        yes(said!(self, "newer_than_engine", thread))
    }
    fn taken(&self, thread: &str, _: &BTreeSet<String>, _: &BTreeSet<String>) -> Py<bool> {
        yes(said!(self, "taken", thread))
    }
    fn set_kinds(&mut self, _: &BTreeSet<String>, _: &BTreeSet<String>) {
        self.note("set_kinds".into());
    }
    fn detect(&self, _: &Value) -> Py<Option<Map>> {
        maybe(said!(self, "detect"))
    }
    fn admissible(&self, _: &Value) -> Py<Option<Map>> {
        maybe(said!(self, "admissible"))
    }
    fn needing(&self, _: &Value, kinds: &[&str]) -> Py<Option<Map>> {
        maybe(said!(self, "needing", kinds.join("+")))
    }
}

impl Backend for Script {
    fn app_identity(&self) -> Py<Value> {
        said!(self, "app_identity")
    }
    fn loaded(&self, thread: &str, app: &Value) -> Py<Value> {
        said!(self, "loaded", thread, shown(app))
    }
    fn usage(&self) -> Py<Value> {
        said!(self, "usage")
    }
    fn send(&self, thread: &str, words: &Str, guard: &dyn LaunchGuard) -> Py<Value> {
        let marked = words
            .as_str()
            .unwrap_or("?")
            .lines()
            .last()
            .unwrap_or("")
            .to_owned();
        self.note(format!("SEND({thread},{marked})"));
        let answer = self.answers.lock().unwrap().get("send").cloned();
        guard.enter(&mut |allowed| {
            assert!(allowed);
            self.note("LAUNCH".into());
            answer.clone().unwrap_or(Ok(Null)).unwrap_or(Null)
        })
    }
    fn delete_queue(&self, thread: &str, queue: &str) -> Py<Value> {
        said!(self, "DELETE_QUEUE", thread, queue)
    }
    fn app_look(&self) -> Value {
        said!(self, "app_look").unwrap_or(Null)
    }
    fn app_unmatched_reason(&self) -> Value {
        said!(self, "app_unmatched_reason").unwrap_or(Null)
    }
    fn session_holder(&self) -> Value {
        said!(self, "session_holder").unwrap_or(Null)
    }
    fn holder(&self, thread: &str) -> Option<Py<Value>> {
        Some(said!(self, "holder", thread))
    }
}

impl OnceWords for Script {
    fn words(&self, key: &str) -> Py<Value> {
        said!(self, "words", key)
    }
    fn unchanged(&self, key: &str, seen: &Value) -> Py<Value> {
        said!(self, "unchanged", key, shown(seen))
    }
    fn remove(&self, key: &str, seen: &Value) -> Py<Value> {
        said!(self, "REMOVE_WORDS", key, shown(seen))
    }
    fn restore(&self, key: &str, words: &Value) -> Py<()> {
        said!(self, "RESTORE_WORDS", key, shown(words)).map(|_| ())
    }
    fn prune(&self, _: &mut dyn FnMut(&str) -> Py<bool>) -> Py<()> {
        Ok(())
    }
}

struct Resumed(Script);
impl Resumed {
    fn script(&self) -> &Script {
        &self.0
    }
}
impl car_policy::plug::Route for Resumed {
    fn resume(
        &self,
        thread: &str,
        still: Option<&dyn Fn() -> bool>,
        words: Option<&Str>,
        client: Option<&str>,
    ) -> Value {
        let still = still.map(|look| look());
        let words = words
            .and_then(Str::as_str)
            .and_then(|text| text.lines().last());
        said!(
            self.script(),
            "RESUME",
            thread,
            format!("{still:?} {words:?} {client:?}")
        )
        .unwrap_or(Null)
    }
    fn takes_words(&self) -> Result<bool, HookFailed> {
        Ok(true)
    }
}

impl Script {
    fn answer(&self, hook: &'static str) -> Hook<Alternative> {
        let told = self.plug.lock().unwrap();
        Ok(told
            .as_ref()
            .and_then(|told| told.get(hook))
            .map_or(Answer::Defer, |word| Answer::Is(*word)))
    }
}

impl Plug for Script {
    fn wants(&self, point: Point) -> Result<bool, HookFailed> {
        Ok(!matches!(point, Point::Resident | Point::Records))
    }
    fn gate(&self, name: &str, record: &Value, _: &Value) -> Hook<Alternative> {
        if name != "known_failure" {
            return Ok(Answer::Defer);
        }
        let started = fields(record).get("chain_started_at");
        self.note(format!(
            "plug.gate({name},{})",
            shown(started.unwrap_or(&Null))
        ));
        self.answer("gate")
    }
    fn schedule(&self, _: &Value, due: &Value) -> Hook<Alternative> {
        self.note(format!("plug.schedule({})", shown(due)));
        self.answer("schedule")
    }
    fn admission(&self, failure: &Value) -> Hook<Alternative> {
        self.note(format!("plug.admission({})", shown(failure)));
        self.answer("admission")
    }
    fn moved(&self, _: &Value, state: &str) -> Hook<()> {
        self.note(format!("plug.moved({state})"));
        Ok(Answer::Defer)
    }
    fn outcome(&self, record: &Value, state: &str) -> Hook<Alternative> {
        self.note(format!("plug.outcome({},{state})", shown(record)));
        Ok(Answer::Defer)
    }
    fn delivery(&self, _: &Value) -> Hook<Alternative> {
        self.note("plug.delivery".into());
        self.answer("delivery")
    }
    fn unloaded(&self, record: &Value) -> Hook<Unloaded> {
        let told: Vec<String> = [
            "holder",
            "app",
            "agent_host_version",
            "loaded",
            "queued_since",
        ]
        .iter()
        .filter_map(|name| Some(format!("{name}={}", shown(fields(record).get(*name)?))))
        .collect();
        self.note(format!("plug.unloaded({})", told.join(" ")));
        Ok(match self.answer("unloaded")? {
            Answer::Defer => Answer::Defer,
            Answer::Is(Alternative::Hold) => {
                Answer::Is(Unloaded::Route(Box::new(Resumed(self.clone()))))
            }
            Answer::Is(word) => Answer::Is(Unloaded::Queued(word)),
        })
    }
}
