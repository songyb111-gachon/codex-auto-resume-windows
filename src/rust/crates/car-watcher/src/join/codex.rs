//! car-engine's adapters over car-codex (B17, seat a1b17): the engine reaches Codex only through the traits of its
//! seam (`car_engine::seam`'s `Source` and `Backend`), and they are implemented here, where the watcher wires the engine,
//! over car-codex's reader ([`CodexSource`] over `LocalSource`) and its `codex queue` backend ([`Transport`] over
//! `transport::Backend`). They were car-engine's `seam::Codex` and `transport::Transport` until seat a1b17 moved them
//! unchanged: car-engine depends on no crate that reads Codex.
//!
//! The backend: the engine reads it as the reference does - a method for each call, and `getattr(backend, name,
//! default)` for the attributes a later version added. car-codex's `Backend` has every one, so each answer is its own:
//! a value where Python reads a value, `None` where its attribute is still unset. Its calls take `&mut self` (they keep
//! what they last saw: the rows, the app's look, the session holder), the engine's `&self`; the backend is held behind a
//! lock - held for one call, and for a send only while it is checked and its start made ready, before the launch guard
//! (car-codex `send_shared`): never inside the guard, which is the state database's write lock, and never while its
//! receipt is waited for (REVRACE F2: a worker that waited there for the tick's App Server call held a Pause past
//! SQLite's busy time).
//!
//! P12 (AUDIT-v0628 :224): the reference's pool sends through core's own backend from a worker (`_pooled`: `sender is
//! self.backend`), so this backend hands a send that leaves the tick thread ([`Backend::worker_send`]): the same send, on
//! the shared lock, and its receipt waited for beside the others'.
//!
//! The launch guard: the reference's `send(..., launch_guard=store.submission_guard(key))` enters the guard around the
//! one `Popen` (`with launch_guard as permitted:`). The engine's [`LaunchGuard`] runs a body inside the store's write
//! lock, so the send is car-codex's `send_within`, whose scope is that guard: the process is started inside the body.

use std::collections::BTreeSet;
use std::convert::identity;
use std::sync::{Arc, Mutex, MutexGuard};

use car_codex::source::LocalSource;
use car_codex::transport::{Backend as Codex, Raised};
use car_engine::seam::{
    Activity, Backend, FailureHistory, FailureSnapshot, GuardReply, History, LaunchGuard,
    MarkerPresence, PassedOver, Progress, Projection, Readings, ResetHint, Source, TaskFacts,
    TryWorkerSend, TurnObservation, WorkerSend,
};
use car_machine::domain::usage::UsageReply;
use car_machine::json::{Map, Str, Value};
use car_machine::lax::Fault;
use car_machine::pyval::Py;
use car_scheduler::{MarkerRow, QueueRow, Row, TurnRow};

fn diagnostic(error: car_codex::errors::Error) -> Fault {
    let class = error.class();
    match error {
        car_codex::errors::Error::Source(source) => Fault::of(class, source.0),
        other => Fault::of(class, other.message()),
    }
}

// Keep the two surfaces on one native call, including each read's argument order.
macro_rules! reads {
    ($(fn $old:ident,$typed:ident($($arg:ident:$ty:ty),*) -> $raw:ty, $out:ty =
        |$db:ident| $call:expr, $wrap:expr, $unwrap:expr;)+) => {$(
        fn $old(&self,$($arg:$ty),*) -> Py<$raw>{
            self.$typed($($arg),*).map($unwrap).map_err(|e|e.class())
        }
        fn $typed(&self, $($arg:$ty),*) -> Result<$out, Fault>{
            let $db=&self.0;
            $call.map($wrap).map_err(diagnostic)
        }
    )+};
}

fn set(words: &[&str]) -> BTreeSet<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

/// car-codex's reader as the engine holds it (a type of this crate, so both traits may be implemented for it).
pub struct CodexSource(pub LocalSource);

impl car_scheduler::Source for CodexSource {
    fn queue_fingerprints(&self) -> bool {
        true
    }
    reads! {
        fn marker_rows, try_marker_rows(thread: &str, marker: &str) -> Vec<Row>, Vec<MarkerRow> =
            |db| db.marker_rows(thread, marker),
                |rows| rows.into_iter().map(MarkerRow::from_row).collect(),
                |rows| rows.into_iter().map(MarkerRow::into_row).collect();
        fn queued_rows, try_queued_rows(thread: &str, marker: &str) -> Vec<Row>, Vec<QueueRow> =
            |db| db.queued_fingerprints(thread, marker),
                |rows| rows.into_iter().map(QueueRow::from_row).collect(),
                |rows| rows.into_iter().map(QueueRow::into_row).collect();
        fn queue_row, try_queue_row(thread: &str, id: &str, marker: &str) -> Row, QueueRow =
            |db| db.queue_row(thread, id, marker), QueueRow::from_row, QueueRow::into_row;
        fn later_turns, try_later_turns(thread: &str, after: &Value, marker: &str) -> Vec<Row>, Vec<TurnRow> =
            |db| db.later_turns(thread, after, marker), turns, columns;
        fn foreign_queued, try_foreign_queued(thread: &str, marker: &str) -> i64, i64 =
            |db| db.foreign_queued(thread, marker), identity, identity;
    }
}
fn turns(rows: Vec<Row>) -> Vec<TurnRow> {
    rows.into_iter().map(TurnRow::from_row).collect()
}
fn columns(rows: Vec<TurnRow>) -> Vec<Row> {
    rows.into_iter().map(TurnRow::into_row).collect()
}

impl Source for CodexSource {
    reads! {
        fn projection, try_projection(thread: &str) -> Row, Projection =
            |db| db.projection(thread), Projection::from_row, Projection::into_row;
        fn latest, try_latest(thread: &str) -> Option<Row>, Option<TurnRow> =
            |db| db.latest(thread), |row| row.map(TurnRow::from_row), |row| row.map(TurnRow::into_row);
        fn progress, try_progress(thread: &str, after: &Value) -> Row, Progress =
            |db| db.progress(thread, after), Progress::from_row, Progress::into_row;
        fn passed_over, try_passed_over(since: f64, before: f64, known: &BTreeSet<String>) -> Row, PassedOver =
            |db| db.passed_over(&Value::Float(since), &Value::Float(before), false, known, None, None),
                PassedOver::from_row, PassedOver::into_row;
        fn passed_over_remembered, try_passed_over_remembered(since: f64, before: f64, known: &BTreeSet<String>) -> Row, PassedOver =
            |db| db.watch_skips(&Value::Float(since), &Value::Float(before), known), PassedOver::from_row, PassedOver::into_row;
        fn reset_hint, try_reset_hint(thread: &str, turn: &str) -> Row, ResetHint =
            |db| db.reset_hint(thread, turn), ResetHint::from_row, ResetHint::into_row;
        fn failure_snapshot, try_failure_snapshot(thread: &str, turn: &str) -> Row, FailureSnapshot =
            |db| db.failure_snapshot(thread, turn), FailureSnapshot::from_row, FailureSnapshot::into_row;
        fn turn_markers, try_turn_markers(thread: &str, turn: &str, markers: &[String]) -> Vec<String>, Vec<String> =
            |db| db.turn_markers(thread, turn, markers), identity, identity;
        fn turn_progress, try_turn_progress(thread: &str, turn: &str) -> Option<bool>, Option<bool> =
            |db| db.turn_progress(thread, turn), identity, identity;
        fn turn_observation, try_turn_observation(thread: &str, turn: &str, marker: &str) -> Row, TurnObservation =
            |db| db.turn_observation(thread, turn, marker), TurnObservation::from_row, TurnObservation::into_row;
        fn marker_presence, try_marker_presence(thread: &str, marker: &str) -> Row, MarkerPresence =
            |db| db.marker_presence(thread, marker), MarkerPresence::from_row, MarkerPresence::into_row;
        fn project_key, try_project_key(thread: &str) -> Option<String>, Option<String> =
            |db| db.project_key(thread), identity, identity;
        fn task_facts, try_task_facts(thread: &str, fingerprint: bool, tokens: bool) -> Row, TaskFacts =
            |db| db.task_facts(thread, fingerprint, tokens), TaskFacts::from_row, TaskFacts::into_row;
        fn stalled_turns, try_stalled_turns(since: f64, quiet: f64, now: f64) -> Vec<Row>, Vec<TurnRow> =
            |db| db.stalled_turns(&Value::Float(since), &Value::Float(quiet), &Value::Float(now)), turns, columns;
        fn activity, try_activity(threads: &[String], now: f64, booted: &Value) -> Row, Activity =
            |db| db.activity(threads, &Value::Float(now), &Value::Float(3600.0), booted), Activity::from_row, Activity::into_row;
        fn newer_than_engine, try_newer_than_engine(thread: &str, kinds: &BTreeSet<String>, version: &Value) -> bool, bool =
            |db| db.newer_than_engine(thread, kinds, version), identity, identity;
        fn taken, try_taken(thread: &str, kinds: &BTreeSet<String>, widened: &BTreeSet<String>) -> bool, bool =
            |db| db.taken(thread, kinds, Some(widened)), identity, identity;
    }

    fn gone(&self, thread_id: &str) -> Option<bool> {
        self.0.gone(thread_id).ok()
    }
    fn corroborates(&self) -> bool {
        true
    }

    fn latest_failures(
        &self,
        since: f64,
        needs: &[&str],
        admissible: bool,
        shapes: bool,
    ) -> Py<Vec<Row>> {
        match self
            .try_latest_failures(since, needs, admissible, shapes)
            .map_err(|e| e.class())?
        {
            History::Present(rows) => Ok(columns(rows)),
            History::NotYetCreated => Err("HistoryNotYet"),
        }
    }
    fn try_latest_failures(
        &self,
        since: f64,
        needs: &[&str],
        admissible: bool,
        shapes: bool,
    ) -> Result<FailureHistory, Fault> {
        FailureHistory::from_read(
            self.0
                .latest_failures(&Value::Float(since), &set(needs), admissible, shapes)
                .map_err(diagnostic),
        )
    }
    fn projections<'a>(&'a self, ids: &'a [String]) -> car_engine::Projections<'a> {
        Box::new(
            self.try_projections(ids)
                .map(|r| r.map(Projection::into_row).map_err(|e| e.class())),
        )
    }
    fn try_projections<'a>(&'a self, ids: &'a [String]) -> Readings<'a> {
        Box::new(
            self.0
                .projections(ids)
                .map(|r| r.map(Projection::from_row).map_err(diagnostic)),
        )
    }
    fn set_kinds(&mut self, kinds: &BTreeSet<String>, widened: &BTreeSet<String>) {
        self.0.session_kinds = kinds.clone();
        self.0.widened = widened.clone();
    }
    fn detect(&self, row: &Value) -> Py<Option<Map>> {
        car_codex::payload::detect(row)
    }
    fn admissible(&self, row: &Value) -> Py<Option<Map>> {
        car_codex::payload::admissible(row)
    }
    fn needing(&self, row: &Value, kinds: &[&str]) -> Py<Option<Map>> {
        car_codex::payload::needing(row, kinds)
    }
}

/// car-codex's backend as the engine holds it: shared with the sends its P12 workers make.
pub struct Transport(pub Arc<Mutex<Codex>>);

impl Transport {
    pub fn new(backend: Codex) -> Transport {
        Transport(Arc::new(Mutex::new(backend)))
    }

    /// The backend again, as it was left; None while a worker's send still holds it.
    pub fn into_inner(self) -> Option<Codex> {
        Arc::try_unwrap(self.0).ok().map(|held| {
            held.into_inner()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        })
    }

    fn held(&self) -> MutexGuard<'_, Codex> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

fn word(found: Option<&str>) -> Value {
    found.map_or(Value::Null, Value::from)
}

/// `{method: (code, sequence)}`, as `_note` keeps it on the backend; None before the helper met anything (the
/// attribute is set by the first note).
fn results(kept: &[(String, (String, u64))]) -> Value {
    if kept.is_empty() {
        return Value::Null;
    }
    let mut map = Map::with_capacity(kept.len());
    for (method, (code, sequence)) in kept {
        map.insert(
            Str::from(method.as_str()),
            Value::Array(vec![Value::from(code.as_str()), Value::from(*sequence)]),
        );
    }
    Value::Object(map)
}

macro_rules! transport_calls {
    ($($old:ident,$typed:ident($($arg:ident:$ty:ty),*) = |$db:ident| $call:expr;)+) => {$(
        fn $old(&self,$($arg:$ty),*) -> Py<Value>{
            self.$typed($($arg),*).map_err(|e|e.class())
        }
        fn $typed(&self,$($arg:$ty),*) -> GuardReply{
            let mut $db=self.held();
            $call.map_err(diagnostic)
        }
    )+};
}

impl Backend for Transport {
    fn queue_ready(&self) -> bool {
        self.held().queue_ready()
    }

    transport_calls! {
        app_identity, try_app_identity() = |db| db.recovery_identity(None);
        app_for_thread, try_app_for_thread(id: &str) = |db| db.recovery_identity(Some(id));
        loaded, try_loaded(id: &str, app: &Value) = |db| db.loaded(id, app).map(Value::from);
        delete_queue, try_delete_queue(thread: &str, queue: &str) = |db| db.delete_queue(thread, queue).map(Value::Bool);
    }
    fn usage(&self) -> Py<Value> {
        self.try_usage().map(|r| r.0).map_err(|e| e.class())
    }
    fn try_usage(&self) -> Result<UsageReply, Fault> {
        self.held()
            .usage()
            .map(|r| UsageReply(Value::Object(r)))
            .map_err(diagnostic)
    }
    fn send(&self, id: &str, prompt: &Str, guard: &dyn LaunchGuard) -> Py<Value> {
        shared_send(&self.0, id, prompt, guard).map_err(|e| e.class())
    }

    fn app_look(&self) -> Value {
        word(self.held().app_look)
    }

    fn app_unmatched_reason(&self) -> Value {
        Value::from(self.held().app_unmatched_reason())
    }

    fn protocol_results(&self) -> Value {
        results(&self.held().protocol_results)
    }

    fn session_holder(&self) -> Value {
        let backend = self.held();
        let Some((pid, created)) = &backend.session_holder else {
            return Value::Null;
        };
        let mut identity = vec![pid.clone(), created.clone()];
        // The very inventory checked by session_kind. Keep the SDK version
        // beside the identity through the second check under the lock.
        if let Some(version) = backend.rows().into_iter().flatten().find_map(|row| {
            let Value::Object(row) = row else { return None };
            if row.get("pid")? != pid {
                return None;
            }
            let Value::Str(path) = row.get("path")? else {
                return None;
            };
            car_codex::pairing::agent_host_version(backend.system.as_ref(), path.as_str()?)
        }) {
            identity.push(Value::from(version));
        }
        Value::Array(identity)
    }

    fn engine_version(&self) -> Value {
        word(self.held().engine_version.as_deref())
    }

    fn holder(&self, id: &str) -> Option<Py<Value>> {
        self.try_holder(id).map(|r| r.map_err(|e| e.class()))
    }
    fn try_holder(&self, id: &str) -> Option<GuardReply> {
        Some(self.held().holder(id).map(Value::from).map_err(diagnostic))
    }
    fn worker_send(&self) -> Option<WorkerSend> {
        let backend = Arc::clone(&self.0);
        Some(Arc::new(move |id, prompt, guard| {
            shared_send(&backend, id, prompt, guard).map_err(|e| e.class())
        }))
    }
    fn try_worker_send(&self) -> Option<TryWorkerSend> {
        let backend = Arc::clone(&self.0);
        Some(Arc::new(move |id, prompt, guard| {
            shared_send(&backend, id, prompt, guard)
        }))
    }
}

/// `backend.send(thread_id, prompt, launch_guard=...)`: the process started inside the guard's body, the backend held
/// for the checks and the start's making ready only, before the guard.
fn shared_send(
    backend: &Mutex<Codex>,
    thread_id: &str,
    prompt: &Str,
    launch_guard: &dyn LaunchGuard,
) -> GuardReply {
    let mut scope = |body: &mut dyn FnMut(bool)| -> Result<(), Raised> {
        // send_shared has dropped the transport mutex, so the guard can safely ask it again.
        car_codex::pairing::forget_inventory();
        if !launch_guard.prepared() {
            body(false);
            return Ok(());
        }
        launch_guard
            .try_enter(&mut |permitted| {
                body(permitted);
                Value::Bool(permitted)
            })
            .map(|_| ())
            .map_err(|_| Raised)
    };
    let answer = Codex::send_shared(backend, thread_id, &Value::Str(prompt.clone()), &mut scope);
    Ok(Value::Object(answer))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use car_codex::errors::Result;
    use car_codex::system::System;

    use super::*;

    /// A machine with nothing on it: no process, no engine. Nothing here starts a process.
    #[derive(Debug)]
    struct Empty;

    impl System for Empty {
        fn env(&self, _name: &str) -> Option<String> {
            None
        }
        fn processes_named(&self, _names: &[&str], _families: &[&str]) -> Result<Vec<Value>> {
            Ok(Vec::new())
        }
        fn resource_users(&self, _paths: &[String]) -> Result<Vec<Value>> {
            Ok(Vec::new())
        }
        fn process_identity(&self, _pid: &Value) -> Result<Value> {
            Ok(Value::Null)
        }
        fn signer(&self, _path: &str) -> std::result::Result<String, Option<&'static str>> {
            Err(None)
        }
        fn own_pid(&self) -> i64 {
            1
        }
        fn monotonic(&self) -> f64 {
            0.0
        }
        fn resolve(&self, text: &str) -> Option<String> {
            Some(text.to_owned())
        }
        fn restart_manager_available(&self) -> bool {
            false
        }

        fn package_roots(&self, _family: &str) -> car_codex::errors::Result<Vec<String>> {
            Ok(Vec::new())
        }
    }

    #[test]
    fn read_only_and_refused_backends_do_not_grant_a_launch() {
        let guard = Counted(std::cell::Cell::new(0));
        let backend = crate::reading::NoBackend;
        let absent = Fault::from_class("AttributeError");
        assert_eq!(backend.try_usage(), Err(absent.clone()));
        assert_eq!(backend.try_holder("id"), None);
        assert!(backend.try_worker_send().is_none());
        assert_eq!(
            backend.try_send("id", &Str::lit("text"), &guard),
            Err(absent)
        );
        let backend = transport();
        let expected = backend
            .send("not-a-uuid", &Str::lit("words"), &guard)
            .map_err(Fault::from_class);
        let worker = backend.try_worker_send().unwrap();
        assert_eq!(worker("not-a-uuid", &Str::lit("words"), &guard), expected);
        assert_eq!(
            backend.try_send("not-a-uuid", &Str::lit("words"), &guard),
            expected
        );
        assert_eq!(guard.0.get(), 0);
        let loaded = backend.loaded("not-a-uuid", &Value::Null);
        assert_eq!(loaded, Ok(Value::lit("unknown")));
        assert_eq!(
            backend.try_loaded("not-a-uuid", &Value::Null),
            loaded.map_err(Fault::from_class)
        );
        assert_eq!(
            backend.try_delete_queue("bad", "bad"),
            Ok(Value::Bool(false))
        );
        assert_eq!(backend.try_holder("bad"), Some(Ok(Value::lit("unknown"))));
    }

    struct Counted(std::cell::Cell<u32>);

    impl LaunchGuard for Counted {
        fn enter(&self, body: &mut dyn FnMut(bool) -> Value) -> Py<Value> {
            self.0.set(self.0.get() + 1);
            Ok(body(true))
        }
    }

    fn transport() -> Transport {
        Transport::new(Codex::new(
            Arc::new(Empty),
            r"C:\nowhere\codex-home",
            r"C:\nowhere\codex.exe",
            false,
            "0.0.0",
        ))
    }

    /// The attributes `getattr` reads are None before anything set them, and the reason word is the property's.
    #[test]
    fn the_attributes_read_as_getattr_reads_them() {
        let backend = transport();
        assert_eq!(backend.app_look(), Value::Null);
        assert_eq!(backend.session_holder(), Value::Null);
        assert_eq!(backend.protocol_results(), Value::Null);
        assert_eq!(backend.engine_version(), Value::Null);
        assert_eq!(
            backend.app_unmatched_reason(),
            Value::from("app_server_unmatched")
        );
        backend.held().app_look = Some("unmatched");
        backend.held().session_holder = Some((Value::from(7), Value::from(1.5)));
        backend.held().protocol_results = vec![("initialize".into(), ("ok".into(), 3))];
        assert_eq!(backend.app_look(), Value::from("unmatched"));
        assert_eq!(
            backend.session_holder(),
            Value::Array(vec![Value::from(7), Value::from(1.5)])
        );
        let Value::Object(kept) = &backend.protocol_results() else {
            panic!("a dict of the helper's answers");
        };
        assert_eq!(
            kept.get("initialize"),
            Some(&Value::Array(vec![Value::from("ok"), Value::from(3)]))
        );
    }

    /// P12 (AUDIT-v0628 :224): the real transport hands a send that leaves the tick thread, as the reference's pool
    /// sends through core's own backend; it answers as `send` does, on another thread, and a refused one there never
    /// enters its guard either. While a worker's send is held the backend cannot be taken back.
    #[test]
    fn the_transport_hands_its_send_to_a_worker() {
        let backend = transport();
        let send = backend.worker_send().expect("a send a worker can make");
        let answer = std::thread::spawn(move || {
            let guard = Counted(std::cell::Cell::new(0));
            let answer = send("not-a-uuid", &Str::from("go on"), &guard).unwrap();
            (answer, guard.0.get())
        })
        .join()
        .unwrap();
        let Value::Object(map) = &answer.0 else {
            panic!("a dict");
        };
        assert_eq!(
            map.get("error_code"),
            Some(&Value::from("queue_preflight_failed"))
        );
        assert_eq!(answer.1, 0);
        let held = backend.worker_send();
        assert!(
            backend.into_inner().is_none(),
            "a worker's send still holds it"
        );
        drop(held);
        assert!(transport().into_inner().is_some());
    }

    /// A send its checks refuse never enters the launch guard, as the reference's preflight returns before `with`.
    #[test]
    fn a_refused_send_never_enters_the_guard() {
        let backend = transport();
        let guard = Counted(std::cell::Cell::new(0));
        let answer = backend
            .send("not-a-uuid", &Str::from("go on"), &guard)
            .unwrap();
        let Value::Object(answer) = &answer else {
            panic!("a dict");
        };
        assert_eq!(answer.get("outcome"), Some(&Value::from("not_started")));
        assert_eq!(
            answer.get("error_code"),
            Some(&Value::from("queue_preflight_failed"))
        );
        assert_eq!(guard.0.get(), 0);
    }
}

#[cfg(test)]
mod projection_tests {
    use super::*;
    use car_codex::system::PolicyOs;
    use car_store::session::connect;
    use std::{fs, path::PathBuf};

    struct Home(PathBuf);
    impl Drop for Home {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn absent_tables_keep_unknown_readings_and_invalid_time_keeps_its_diagnostic() {
        let path = std::env::temp_dir().join(format!("car-source-check-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let home = Home(path);
        let source = CodexSource(
            LocalSource::new(Arc::new(PolicyOs), home.0.to_str().unwrap(), None).unwrap(),
        );
        let id = "0a1b2c3d-0001-7000-8000-000000000001";
        let expected = source.projection(id).unwrap();
        assert_eq!(source.try_projection(id).unwrap().into_row(), expected);
        assert_eq!(
            source
                .try_projections(&[id.into()])
                .map(|r| r.unwrap().into_row())
                .collect::<Vec<_>>(),
            vec![expected]
        );
        let error = source
            .0
            .latest_failures(&Value::Float(1.), &BTreeSet::new(), false, false)
            .unwrap_err();
        assert_eq!(
            source.latest_failures(1., &[], false, false),
            Err(error.class())
        );
        assert_eq!(
            source.try_latest_failures(1., &[], false, false),
            Err(car_machine::lax::Fault::of(error.class(), error.message()))
        );
    }

    #[test]
    fn ordered_readings_match_individual_checks_across_chunks() {
        let path =
            std::env::temp_dir().join(format!("car-v0629-r6-projections-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let home = Home(path);
        let sessions = home.0.join("sessions");
        fs::create_dir(&sessions).unwrap();
        let state = connect(&home.0.join("state_5.sqlite")).unwrap();
        let history = connect(&home.0.join("thread_history_1.sqlite")).unwrap();
        state.execute_batch("CREATE TABLE threads(id TEXT PRIMARY KEY,rollout_path TEXT,source TEXT,thread_source TEXT,archived INTEGER,history_mode TEXT); BEGIN").unwrap();
        history.execute_batch("CREATE TABLE thread_turns(thread_id TEXT,turn_id TEXT,status TEXT,error_json TEXT,started_at INTEGER,completed_at INTEGER,rollout_ordinal INTEGER,first_user_item_id TEXT);
            CREATE TABLE thread_items(thread_id,turn_id,item_id,item_type,item_json);
            CREATE TABLE thread_history_projection_state(thread_id TEXT PRIMARY KEY,next_rollout_byte_offset); BEGIN").unwrap();
        let mut ids = Vec::new();
        for i in 1..=130 {
            let id = format!("0a1b2c3d-0001-7000-8000-{i:012x}");
            let file = sessions.join(format!("rollout-{id}.jsonl"));
            let line = format!(
                "{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"{id}\",\"originator\":\"Codex Desktop\",\"source\":\"vscode\",\"thread_source\":\"user\"}}}}\n"
            );
            fs::write(&file, &line).unwrap();
            state
                .execute(
                    "INSERT INTO threads VALUES(?,?,'vscode','user',?,'paginated')",
                    (&id, file.to_str().unwrap(), i % 13 == 0),
                )
                .unwrap();
            let offset = if i % 7 == 0 { 0 } else { line.len() as i64 };
            history
                .execute(
                    "INSERT INTO thread_history_projection_state VALUES(?,?)",
                    (&id, offset),
                )
                .unwrap();
            ids.push(id);
        }
        state.execute_batch("COMMIT").unwrap();
        history.execute_batch("COMMIT").unwrap();
        let reader = CodexSource(
            LocalSource::new(Arc::new(PolicyOs), home.0.to_str().unwrap(), None).unwrap(),
        );
        ids[62] = "invalid".into();
        ids[64] = ids[0].clone();
        for n in [0, 1, 2, 65, 130] {
            let scalar: Vec<_> = ids[..n].iter().map(|id| reader.projection(id)).collect();
            assert_eq!(reader.projections(&ids[..n]).collect::<Vec<_>>(), scalar);
            let typed = reader
                .try_projections(&ids[..n])
                .map(|r| r.map(|p| p.into_row()).map_err(|e| e.class()))
                .collect::<Vec<_>>();
            assert_eq!(typed, scalar);
        }
        assert_eq!(
            reader.projection(&ids[0]).unwrap().get("fresh"),
            Some(&Value::Bool(true))
        );
        assert_eq!(
            reader.projection(&ids[6]).unwrap().get("fresh"),
            Some(&Value::Bool(false))
        );

        // A change after taking the first answer must be visible in the next.
        let mut batch = reader.projections(&ids[..2]);
        assert_eq!(batch.next(), Some(reader.projection(&ids[0])));
        let file = sessions.join(format!("rollout-{}.jsonl", ids[1]));
        fs::write(file, "x".repeat(1024)).unwrap();
        let changed = reader.projection(&ids[1]).unwrap();
        assert_eq!(changed.get("fresh"), Some(&Value::Bool(false)));
        assert_eq!(batch.next(), Some(Ok(changed)));
    }
}

impl Transport {
    /// The last inventory only. A stale unpaired look cannot by itself
    /// keep the empty-queue warning alive after the app is closed.
    pub(super) fn recent_unmatched(&self) -> Option<&'static str> {
        let backend = self.held();
        let age = backend.system.monotonic() - backend.app_looked_at?;
        (backend.app_look == Some("unmatched")
            && (0.0..=2. * car_engine::impossible::LOOK_EVERY_SECONDS).contains(&age))
        .then(|| backend.app_unmatched_reason())
    }
}
