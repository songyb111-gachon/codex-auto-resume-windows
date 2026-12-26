//! The same call log for all of the engine's seams, including its clock.
//! Sending exercises the real launch guard with an in-memory receipt.
use car_engine::py::{row, s};
use car_engine::seam::{Claimed, Correlate, Withdrawn, WorkerSend};
use car_engine::{
    Backend, Claim, Engine, Given, LaunchGuard, OnceWords, Register, Row, Source, Store,
};
use car_machine::vocab_gen::domain_states::{OBSERVING, WAITING, WATCHED};
use car_machine::{
    json::{Map, Str, Value},
    pyval::Py,
};
use car_policy::{
    classify::{
        clock::{LocalClock, Tm},
        gates::Vector,
    },
    plug::Guarded,
    settings::os::Os,
};
use std::{cell::RefCell, collections::BTreeSet, path::Path, rc::Rc, sync::Arc};

pub fn record() -> Row {
    for_thread(Value::from("fixture-thread"))
}

pub fn for_thread(id: Value) -> Row {
    row(vec![
        (
            "interruption_id",
            Value::from("00000000000000000000000000000000000000000000000000000000000000a1"),
        ),
        ("thread_id", id),
        ("state", Value::from("waiting_retry")),
        ("category", Value::from("server_5xx")),
        ("marker", Value::from("[codex-auto-resume:00000000a1]")),
    ])
}
struct Clock;
impl LocalClock for Clock {
    fn localtime(&self, _seconds: f64) -> Py<Tm> {
        panic!("unexpected localtime")
    }
    fn mktime(
        &self,
        _year: i64,
        _mon: i64,
        _mday: i64,
        _hour: i64,
        _min: i64,
        _sec: i64,
    ) -> Py<f64> {
        panic!("unexpected mktime")
    }
}
struct Paths;
impl Os for Paths {
    fn is_symlink(&self, _path: &Path) -> bool {
        false
    }
    fn is_junction(&self, _path: &Path) -> bool {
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

pub const NOW: f64 = 1_790_000_000.0;

#[derive(Clone, Default)]
pub struct World {
    pub calls: Rc<RefCell<Vec<String>>>,
    pub current: Rc<RefCell<Option<Row>>>,
    pub extra_first: Vec<Row>,
    pub usage_reset: Option<f64>,
    pub explode: bool,
    pub paused: bool,
    pub stored_queue: Option<String>,
    pub channel: bool,
    pub odd_settings: bool,
    pub failed: bool,
    pub markers_error: bool,
    pub parent: Option<Row>,
    pub progress: Option<bool>,
    pub marker_error: bool,
    pub once: Rc<RefCell<Option<Value>>>,
    pub sent: Rc<RefCell<Option<Str>>>,
    pub missing: bool,
    pub lagging: Rc<std::cell::Cell<bool>>,
    pub listed: bool,
    pub settings_error: bool,
    pub agent: bool,
    pub panic_in_listing: bool,
}

impl World {
    fn note(&self, name: &str) {
        self.calls.borrow_mut().push(name.to_owned());
        assert!(!self.explode, "{name}");
    }

    #[allow(dead_code)]
    pub fn engine(&self) -> Engine {
        let clock = self.clone();
        let log = self.clone();
        let notify = self.clone();
        let lock = self.clone();
        let state = self.clone();
        let network = self.clone();
        Engine::new(
            Box::new(self.clone()),
            Box::new(self.clone()),
            Box::new(self.clone()),
            Given {
                dispatch_lock: None,
                clock: Box::new(move || {
                    clock.note("clock");
                    NOW
                }),
                log: Some(Box::new(move |_, event, _| {
                    log.note(&format!("log.{event}"))
                })),
                options: Map::new(),
                notify: Some(Box::new(move |event, _| {
                    notify.note(&format!("notice.{event}"));
                    Ok(())
                })),
                language: Some("en".into()),
                home_lock: Some(Box::new(move || {
                    lock.note("home_lock");
                    Ok(true)
                })),
                engine_state: Some(Box::new(move || {
                    state.note("engine_state");
                    Ok(Value::from("verified"))
                })),
                plug: Arc::new(Guarded::null()),
                connectivity: Some(Box::new(move || {
                    network.note("connectivity");
                    Ok(Value::Null)
                })),
                home_key: String::new(),
                open_store: false,
                once_words: Some(Box::new(self.clone())),
                draw: Box::new(|| 0.0),
                local: Box::new(Clock),
                environ: Box::new(|_| None),
                windows_languages: Box::new(Vec::new),
                os: Arc::new(Paths),
            },
        )
    }
}

impl car_scheduler::Store for World {
    fn get(&self, key: &str) -> Py<Option<Row>> {
        if key == "other" {
            self.note("get.other");
            return Ok(None);
        }
        self.note("get");
        Ok(self.current.borrow().clone())
    }
    fn update(&self, _: &str, changes: &Row, _: Option<f64>, _: Option<&str>, _: i64) -> Py<()> {
        self.note("update");
        if let Some(row) = self.current.borrow_mut().as_mut() {
            row.extend(changes.clone());
        }
        Ok(())
    }
    fn thread_enabled(&self, _: &str) -> Py<bool> {
        self.note("thread_enabled");
        Ok(true)
    }
    fn settings(&self) -> Py<Row> {
        self.note("settings");
        if self.odd_settings && !self.settings_error {
            return Ok(row(vec![
                ("enabled", Value::from(0_i64)),
                ("observe_only", Value::from(1_i64)),
                ("poll_seconds", Value::from("odd")),
            ]));
        }
        if self.settings_error {
            return Err("StoreError");
        }
        Ok(row(vec![
            ("enabled", Value::Bool(!self.paused)),
            ("armed_at", Value::Float(NOW - 60.0)),
        ]))
    }
    fn correlate(&self, _: &str, _: &str, _: f64, _: &Correlate) -> Py<bool> {
        self.note("correlate");
        Ok(Default::default())
    }
    fn release_withdrawn(&self, _: &str, _: f64, _: &Withdrawn) -> Py<bool> {
        self.note("release_withdrawn");
        Ok(Default::default())
    }
    fn records_where(
        &self,
        states: &[&str],
        home_key: Option<&str>,
        wanted: &mut dyn FnMut(&Row) -> bool,
    ) -> Py<Vec<Row>> {
        self.note(if states == WAITING {
            "records.due"
        } else if states == WATCHED {
            "records.watch"
        } else if states == OBSERVING {
            "records.observe"
        } else if states == [WAITING, WATCHED].concat() {
            "records.first"
        } else {
            "records_where"
        });
        assert_eq!(home_key, Some(""));
        let extra = if states == [WAITING, WATCHED].concat() {
            self.extra_first.as_slice()
        } else {
            &[]
        };
        Ok(self
            .current
            .borrow()
            .iter()
            .chain(extra)
            .filter(|row| states.contains(&s(row, "state").as_str()) && wanted(row))
            .cloned()
            .collect())
    }
}

impl Store for World {
    fn errand_guard(
        &self,
        _: &mut dyn FnMut() -> Py<bool>,
        _: &mut dyn FnMut(bool) -> Value,
    ) -> Py<Value> {
        self.note("errand_guard");
        Ok(Value::Null)
    }
    fn record_gates(&self, _: &str, _: &Vector, _: f64) -> Py<()> {
        self.note("record_gates");
        Ok(())
    }
    fn record_would_send(&self, _: &str, _: &Vector, _: f64, _: f64) -> Py<bool> {
        self.note("record_would_send");
        Ok(Default::default())
    }
    fn submission_guard(&self, _: &str, body: &mut dyn FnMut(bool) -> Value) -> Py<Value> {
        self.note("submission_guard");
        Ok(body(true))
    }
    fn recent_claims(&self, _: &str, _: f64) -> Py<Vec<Value>> {
        self.note("recent_claims");
        Ok(Default::default())
    }
    fn recent_claim_count(&self, _: &str, _: f64) -> Py<i64> {
        self.note("recent_claim_count");
        Ok(Default::default())
    }
    fn others_in_flight(&self, _: &str, _: &str) -> Py<i64> {
        self.note("others_in_flight");
        Ok(Default::default())
    }
    fn reserve_detailed(&self, _: &str, _: f64, _: &Claim) -> Py<Claimed> {
        self.note("reserve_detailed");
        Err("AttributeError")
    }
    fn reserve_ledgered(&self, _: &str, _: f64, _: &Claim, _: &Guarded) -> Py<Claimed> {
        self.note("reserve_ledgered");
        let mut current = self.current.borrow_mut();
        current
            .as_mut()
            .unwrap()
            .insert(Str::from("state"), Value::from("submitting"));
        Ok((true, None, None))
    }
    fn reserve_record(&self, _: &Map, _: f64, _: &Guarded, _: Option<f64>) -> Py<Claimed> {
        self.note("reserve_record");
        if self.channel {
            return Ok((true, None, None));
        }
        Err("AttributeError")
    }
    fn record_guard(
        &self,
        record: &Map,
        _: &Guarded,
        _: f64,
        body: &mut dyn FnMut(bool) -> Value,
    ) -> Py<Value> {
        self.note("record_guard");
        if self.channel {
            match record.get("turn_idle") {
                Some(Value::Bool(true)) => self.note("idle"),
                Some(Value::Bool(false)) => self.note("busy"),
                _ => {}
            }
            if record.get("opening") == Some(&Value::Bool(true)) {
                self.note("opening");
            } else {
                self.note("stamp");
            }
            return Ok(body(true));
        }
        Ok(Value::Null)
    }
    fn release_claim(&self, _: &str, _: &str, _: &str, _: f64, _: Option<f64>) -> Py<bool> {
        self.note("release_claim");
        Ok(Default::default())
    }
    fn claimed_on_thread(&self, _: &str) -> Py<Vec<Row>> {
        self.note("claimed_on_thread");
        Ok(self.parent.iter().cloned().collect())
    }
    fn chain_parent(&self, _: &str, _: &str, _: Option<&str>) -> Py<Option<Row>> {
        self.note("chain_parent");
        Ok(self.parent.clone())
    }
    fn register(&self, _: &Row, _: f64, _: &Register) -> Py<bool> {
        self.note("register");
        Ok(Default::default())
    }
    fn thread_tier(&self, _: &str) -> Py<Value> {
        self.note("thread_tier");
        Ok(Value::Null)
    }
    fn enrol_conversation(&self, _: &str, _: &str, _: f64) -> Py<bool> {
        self.note("enrol_conversation");
        Ok(Default::default())
    }
    fn hold_changed(&self, _: &str, _: &Value, _: f64) -> Py<bool> {
        self.note("hold_changed");
        Ok(Default::default())
    }
    fn hold_waiting(&self, _: &[String], _: &str, _: f64) -> Py<i64> {
        self.note("hold_waiting");
        Ok(Default::default())
    }
    fn cancel_waiting(&self, _: &[String], _: f64, _: &str) -> Py<Vec<Value>> {
        self.note("cancel_waiting");
        Ok(Default::default())
    }
    fn open_objection_window(&self, _: &str, _: f64, _: f64) -> Py<bool> {
        self.note("open_objection_window");
        Ok(Default::default())
    }
    fn raise_notice(&self, _: &str, _: &str, _: &str, _: f64) -> Py<bool> {
        self.note("raise_notice");
        Ok(Default::default())
    }
    fn watcher_status(&self) -> Py<Option<Row>> {
        self.note("watcher_status");
        Ok(Default::default())
    }
    fn usage_checks_asked(&self, _: f64) -> Py<Row> {
        self.note("usage_checks_asked");
        if self.usage_reset.is_some() {
            let key = s(&record(), "interruption_id");
            return Ok(row(vec![(&key, Value::Float(NOW))]));
        }
        Ok(row(vec![("other", Value::Float(NOW))]))
    }
    fn usage_not_checked(&self, _: &str, _: f64, _: &str) -> Py<()> {
        self.note("usage_not_checked");
        Ok(())
    }
    fn usage_check_taken(&self, _: &str) -> Py<Value> {
        self.note("usage_check_taken");
        Ok(Value::Null)
    }
    fn usage_answered(&self, _: &str, _: f64, _: f64, _: &str) -> Py<Option<Row>> {
        self.note("usage_answered");
        if let Some(reset) = self.usage_reset {
            let mut current = self.current.borrow_mut();
            let row = current.as_mut().unwrap();
            row.insert("reset_at".into(), Value::Float(reset));
            return Ok(Some(row.clone()));
        }
        Ok(None)
    }
    fn usage_check_done(&self, _: &str, _: f64, _: f64) -> bool {
        self.note("usage_check_done");
        false
    }
    fn retried_at(&self, _: &str, _: f64) -> bool {
        self.note("retried_at");
        false
    }
    fn early_check_asked(&self, _: f64) -> Py<bool> {
        self.note("early_check_asked");
        Ok(Default::default())
    }
    fn early_check_taken(&self) -> Py<()> {
        self.note("early_check_taken");
        Ok(())
    }
}

impl car_scheduler::Source for World {
    fn marker_rows(&self, _: &str, _: &str) -> Py<Vec<Map>> {
        self.note("marker_rows");
        Ok(Default::default())
    }
    fn queued_rows(&self, _: &str, _: &str) -> Py<Vec<Map>> {
        self.note("queued_rows");
        Ok(Default::default())
    }
    fn queue_row(&self, _: &str, queue: &str, _: &str) -> Py<Map> {
        self.note("queue_row");
        if self.stored_queue.as_deref() == Some(queue) {
            return Ok(row(vec![
                ("exists", Value::Bool(true)),
                ("has_marker", Value::Bool(true)),
            ]));
        }
        Ok(Default::default())
    }
    fn later_turns(&self, _: &str, _: &Value, _: &str) -> Py<Vec<Map>> {
        self.note("later_turns");
        Ok(Default::default())
    }
    fn foreign_queued(&self, _: &str, _: &str) -> Py<i64> {
        self.note("foreign_queued");
        Ok(Default::default())
    }
}

impl Source for World {
    fn latest(&self, _: &str) -> Py<Option<Map>> {
        self.note("latest");
        if self.missing {
            return Ok(None);
        }
        let mut row = record();
        if self.channel {
            let opened = self.calls.borrow().iter().any(|s| s == "opening");
            row.insert(
                "status".into(),
                Value::from(if opened { "inProgress" } else { "completed" }),
            );
        }
        Ok(Some(row))
    }
    fn progress(&self, _: &str, _: &Value) -> Py<Map> {
        self.note("progress");
        Ok(Default::default())
    }
    fn latest_failures(&self, _: f64, _: &[&str], _: bool, _: bool) -> Py<Vec<Map>> {
        self.note("latest_failures");
        if self.failed {
            Err("OSError")
        } else if self.listed {
            Ok(vec![record()])
        } else {
            Ok(Vec::new())
        }
    }
    fn passed_over(&self, _: f64, _: f64, _: &BTreeSet<String>) -> Py<Map> {
        self.note("passed_over");
        Ok(Default::default())
    }
    fn passed_over_remembered(&self, _: f64, _: f64, _: &BTreeSet<String>) -> Py<Map> {
        self.note("passed_over_remembered");
        Ok(Default::default())
    }
    fn reset_hint(&self, _: &str, _: &str) -> Py<Map> {
        self.note("reset_hint");
        Ok(Default::default())
    }
    fn failure_snapshot(&self, _: &str, _: &str) -> Py<Map> {
        self.note("failure_snapshot");
        Ok(Default::default())
    }
    fn corroborates(&self) -> bool {
        self.note("corroborates");
        assert!(!self.panic_in_listing, "listing");
        false
    }
    fn turn_markers(&self, _: &str, _: &str, _: &[String]) -> Py<Vec<String>> {
        self.note("turn_markers");
        if self.markers_error {
            return Err("SourceError");
        }
        Ok(self.parent.iter().map(|row| s(row, "marker")).collect())
    }
    fn turn_progress(&self, _: &str, _: &str) -> Py<Option<bool>> {
        self.note("turn_progress");
        Ok(self.progress)
    }
    fn turn_observation(&self, _: &str, _: &str, _: &str) -> Py<Map> {
        self.note("turn_observation");
        Ok(Default::default())
    }
    fn marker_presence(&self, _: &str, _: &str) -> Py<Map> {
        self.note("marker_presence");
        if self.marker_error {
            return Err("SourceError");
        }
        Ok(Default::default())
    }
    fn projection(&self, thread_id: &str) -> Py<Map> {
        self.note("projection");
        Ok(row(vec![
            ("fresh", Value::Bool(!self.lagging.get())),
            ("id", Value::from(thread_id)),
        ]))
    }
    fn project_key(&self, _: &str) -> Py<Option<String>> {
        self.note("project_key");
        Ok(Default::default())
    }
    fn task_facts(&self, _: &str, _: bool, _: bool) -> Py<Map> {
        self.note("task_facts");
        Ok(Default::default())
    }
    fn stalled_turns(&self, _: f64, _: f64, _: f64) -> Py<Vec<Map>> {
        self.note("stalled_turns");
        Ok(Default::default())
    }
    fn activity(&self, _: &[String], _: f64, _: &Value) -> Py<Map> {
        self.note("activity");
        Ok(Default::default())
    }
    fn newer_than_engine(&self, _: &str, _: &BTreeSet<String>, _: &Value) -> Py<bool> {
        self.note("newer_than_engine");
        Ok(Default::default())
    }
    fn taken(&self, _: &str, _: &BTreeSet<String>, _: &BTreeSet<String>) -> Py<bool> {
        self.note("taken");
        Ok(Default::default())
    }
    fn set_kinds(&mut self, _: &BTreeSet<String>, _: &BTreeSet<String>) {
        self.note("set_kinds");
    }
    fn detect(&self, _: &Value) -> Py<Option<Map>> {
        self.note("detect");
        let mut row = record();
        if self.parent.is_some() {
            row.insert("turn_id".into(), "child".into());
            row.insert("completed_at".into(), Value::Float(NOW - 1.0));
        }
        Ok(Some(row))
    }
    fn admissible(&self, _: &Value) -> Py<Option<Map>> {
        self.note("admissible");
        Ok(Some(record()))
    }
    fn needing(&self, _: &Value, _: &[&str]) -> Py<Option<Map>> {
        self.note("needing");
        Ok(Default::default())
    }
}

impl Backend for World {
    fn app_identity(&self) -> Py<Value> {
        self.note("app_identity");
        Ok(Value::from("fixture-app"))
    }
    fn worker_send(&self) -> Option<WorkerSend> {
        self.note("worker_send");
        Some(Arc::new(|_, _, _| panic!("worker send")))
    }
    fn loaded(&self, _: &str, _: &Value) -> Py<Value> {
        self.note("loaded");
        Ok(Value::from("loaded"))
    }
    fn usage(&self) -> Py<Value> {
        self.note("usage");
        Ok(Value::Object(row(vec![("available", Value::Bool(true))])))
    }
    fn send(&self, _: &str, words: &Str, launch_guard: &dyn LaunchGuard) -> Py<Value> {
        self.note("send");
        self.sent.replace(Some(words.clone()));
        launch_guard.enter(&mut |allowed| {
            assert!(allowed);
            self.note("launch");
            Value::Object(row(vec![
                ("outcome", Value::from("accepted")),
                ("queue_id", Value::from("fixture")),
            ]))
        })
    }
    fn delete_queue(&self, _: &str, queue: &str) -> Py<Value> {
        self.note("delete_queue");
        if self.stored_queue.as_deref() == Some(queue) {
            return Ok(Value::Bool(true));
        }
        Ok(Value::Null)
    }
    fn app_look(&self) -> Value {
        self.note("app_look");
        Value::Null
    }
    fn app_unmatched_reason(&self) -> Value {
        self.note("app_unmatched_reason");
        Value::Null
    }
    fn protocol_results(&self) -> Value {
        self.note("protocol_results");
        Value::Null
    }
    fn session_holder(&self) -> Value {
        self.note("session_holder");
        if self.agent {
            return Value::Array(vec![7.into(), Value::Float(17.5), "1.2.3".into()]);
        }
        Value::Null
    }
    fn engine_version(&self) -> Value {
        self.note("engine_version");
        Value::Null
    }
    fn holder(&self, _: &str) -> Option<Py<Value>> {
        self.note("holder");
        None
    }
}

impl OnceWords for World {
    fn words(&self, _: &str) -> Py<Value> {
        self.note("words");
        Ok(self.once.borrow().clone().unwrap_or(Value::Null))
    }
    fn unchanged(&self, _: &str, seen: &Value) -> Py<Value> {
        self.note("unchanged");
        // The menu takes the words away just after the comparison.
        let current = self.once.borrow_mut().take().unwrap_or(Value::Null);
        Ok(Value::Bool(current == *seen))
    }
    fn remove(&self, _: &str, words: &Value) -> Py<Value> {
        self.note("remove");
        let mut held = self.once.borrow_mut();
        if held.as_ref() != Some(words) {
            return Ok(Value::Bool(false));
        }
        held.take();
        Ok(Value::Bool(true))
    }
    fn forget(&self, _: &str) -> Py<()> {
        self.note("forget");
        Ok(())
    }
    fn restore(&self, _: &str, _: &Value) -> Py<()> {
        self.note("restore");
        Ok(())
    }
    fn prune(&self, _: &mut dyn FnMut(&str) -> Py<bool>) -> Py<()> {
        self.note("prune");
        Ok(())
    }
}
