//! Seat ui5: car-watcher's own `App` over a test's scratch home (`app.new`, `app.refresh`, `app.engine`, `app.announce`,
//! `app.inbox`, `app.close`), for tests/rustdiff/appproxy.py: the reference's `codex_auto_resume.app.App` under
//! `CODEX_AR_CORE=rust` asks these instead of deciding itself.
//!
//! What is the watcher's here is car-watcher's, unchanged: `App::new` (the first read, the clamp, the stamp), the World
//! steps `refresh_settings` and `engine` (the settings gate, the adoption, what an engine is handed), the announce App
//! binds into its engine maker (`_notifier(source)`'s), and the card inbox of its events. What is the test's comes in
//! with each request: the administrator's keys in force (the test's `_read_managed()`, which the reference asks every
//! tick; this host answers it), and whether an engine was handed. The harness's own engine maker builds a recorder (a
//! `TickEngine` that records `apply_policy`), so nothing of Codex is asked; the proxy then builds the test's engine as
//! the reference does. Nothing here opens a window, starts a program or raises a toast (the proxy's harness runs with a
//! `SystemRoot` that holds no PowerShell).
//!
//! Seat watchfix: `app.new {homes: N, store: true}` gives App's reloads N other homes (car-watcher's `Homes`, each
//! run's engine a recorder) and opens the state at the home's state folder once (`engine.store`, where Observe only and
//! the administrator's pause are written), and `app.refresh {engine, store, homes, refuse}` hands a reload that state,
//! those homes, and which of their
//! engines refuse (a panic in `apply_policy`, as a reference engine raises); the reply says `refused` and what each
//! home's engine was handed (`homes_applied`). Without those fields a refresh is ui5's, unchanged: no state, no homes.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use car_control::host::{Boot, Host, SystemHost};
use car_machine::json::{Map, Value};
use car_policy::settings::managed::Managed;
use car_policy::settings::os::Os;
use car_store::Store;
use car_store::open::{AdapterError, Windows};
use car_watcher::app::{App, EngineMaker, Start};
use car_watcher::events::Events;
use car_watcher::fail::{Failed, Res};
use car_watcher::homes::{HeldLock, HomeBackend, HomeRun, Homes};
use car_watcher::join::{Announce, Bound};
use car_watcher::watchloop::{Reload, TickEngine, World};

use crate::object;

/// This PC's host, but for the administrator's keys: those are the test's, handed in with every request.
struct AppHost {
    inner: SystemHost,
    managed: Mutex<Managed>,
}

impl Windows for AppHost {
    fn install_in_progress(&self) -> Option<bool> {
        self.inner.install_in_progress()
    }
    fn watcher_mutex(&self, state_dir: &Path) -> Result<Box<dyn std::any::Any>, AdapterError> {
        self.inner.watcher_mutex(state_dir)
    }
    fn links(&self) -> Arc<dyn car_store::session::Links> {
        self.inner.links()
    }
}

impl Host for AppHost {
    fn now(&self) -> f64 {
        self.inner.now()
    }
    fn os(&self) -> Arc<dyn Os + Send + Sync> {
        self.inner.os()
    }
    fn version(&self) -> String {
        self.inner.version()
    }
    fn codex_home(&self) -> String {
        self.inner.codex_home()
    }
    fn managed(&self) -> Managed {
        self.managed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
    fn environ(&self, name: &str) -> Option<String> {
        self.inner.environ(name)
    }
    fn windows_languages(&self) -> Vec<String> {
        self.inner.windows_languages()
    }
    fn watcher_running(&self, state_dir: &Path) -> Option<bool> {
        self.inner.watcher_running(state_dir)
    }
    fn startup_value(&self) -> Option<String> {
        None
    }
    fn boot(&self) -> Boot {
        self.inner.boot()
    }
    fn compat_view(&self, state_dir: &Path, settings: &Map) -> Value {
        self.inner.compat_view(state_dir, settings)
    }
    fn state_access(&self, path: &Path) -> String {
        self.inner.state_access(path)
    }
    fn host_app(&self, pid: Option<u32>, started_by: Option<f64>) -> Value {
        self.inner.host_app(pid, started_by)
    }
    fn edition_name(&self) -> String {
        self.inner.edition_name()
    }
    fn superseded(&self) -> bool {
        self.inner.superseded()
    }
    fn installed(&self) -> bool {
        false
    }
    fn account_codex_home(&self) -> Option<String> {
        None
    }
    fn app_homes(&self) -> Vec<String> {
        Vec::new()
    }
    fn local_clock(&self) -> Box<dyn car_policy::classify::clock::LocalClock> {
        self.inner.local_clock()
    }
    fn is_symlink(&self, path: &Path) -> bool {
        self.inner.is_symlink(path)
    }
    fn file_id(&self, path: &Path) -> Option<u128> {
        self.inner.file_id(path)
    }
    fn read_file(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        self.inner.read_file(path)
    }
    fn open_file(&self, path: &Path) -> std::io::Result<std::fs::File> {
        self.inner.open_file(path)
    }
    fn create_file(&self, path: &Path) -> std::io::Result<std::fs::File> {
        self.inner.create_file(path)
    }
    fn replace(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        self.inner.replace(from, to)
    }
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        self.inner.rename(from, to)
    }
    fn lock(&self, name: &str, timeout: f64) -> Result<Box<dyn std::any::Any>, AdapterError> {
        self.inner.lock(name, timeout)
    }
}

type Calls = Rc<RefCell<Vec<Value>>>;
/// Each other home's engine: what it was handed, and whether it refuses.
type HomeCalls = Vec<(Calls, Rc<Cell<bool>>)>;

fn managed_value(managed: &Managed) -> Value {
    Value::Array(managed.codes().into_iter().map(Value::from).collect())
}

/// The engine App was handed: it records what `apply_policy` was given and does nothing else; one whose refusal is
/// set panics there instead, recording nothing.
struct Recorder(Calls, Rc<Cell<bool>>);

impl Recorder {
    fn new(calls: &Calls) -> Recorder {
        Recorder(Rc::clone(calls), Rc::default())
    }
}

/// Another home's lock and backend, which a reload never asks.
struct NoLock;

impl HeldLock for NoLock {
    fn identity(&self) -> Option<String> {
        None
    }
    fn held(&self) -> bool {
        true
    }
    fn exit(&mut self) {}
}

struct NoBackend;

impl HomeBackend for NoBackend {
    fn app_identity(&mut self) -> Res<Value> {
        Ok(Value::Null)
    }
}

impl car_watcher::waking::Sleeper for Recorder {
    fn after_sleep(&mut self, _since: f64, _slept: f64) -> Res<()> {
        Ok(())
    }
}

impl car_watcher::afterwork::Activity for Recorder {
    fn activity(&mut self, _threads: &[String]) -> Res<Value> {
        Ok(Value::Null)
    }
    fn follow_option(&self) -> Option<Value> {
        None
    }
}

impl TickEngine for Recorder {
    fn tick(&mut self) -> Res<()> {
        Ok(())
    }
    fn watch_needed(&mut self) -> Res<bool> {
        Ok(false)
    }
    fn watch(&mut self) -> Res<()> {
        Ok(())
    }
    fn last_usage(&mut self) -> Res<Option<(Value, Value)>> {
        Ok(None)
    }
    fn detection_failed(&self) -> Option<bool> {
        None
    }
    fn handed_waits(&self) -> Map {
        Map::new()
    }
    fn apply_policy(&mut self, values: &Value, managed: &Managed) {
        if self.1.get() {
            std::panic::panic_any("this home's engine refuses the policy");
        }
        self.0
            .borrow_mut()
            .push(Value::Array(vec![values.clone(), managed_value(managed)]));
    }
    fn set_retiring(&mut self, _retiring: bool) {}
    fn latest_failures(&mut self, _since: f64) -> Res<Vec<Value>> {
        Ok(Vec::new())
    }
}

/// The maker App builds its engine with: each build recorded (the values and keys it was handed), a recorder made.
struct Maker {
    made: Calls,
    applied: Calls,
    announce: Rc<RefCell<Option<Announce>>>,
}

impl EngineMaker for Maker {
    fn bind(&mut self, bound: Bound) {
        *self.announce.borrow_mut() = Some(bound.announce);
    }
    fn engine(
        &mut self,
        _store: &Rc<Store>,
        values: &Map,
        managed: &Managed,
        _plug: Arc<car_policy::plug::Guarded>,
    ) -> Res<Box<dyn TickEngine>> {
        self.made.borrow_mut().push(Value::Array(vec![
            Value::Object(values.clone()),
            managed_value(managed),
        ]));
        Ok(Box::new(Recorder::new(&self.applied)))
    }
}

struct Held {
    app: App,
    host: Arc<AppHost>,
    events: Arc<Events>,
    made: Calls,
    applied: Calls,
    announce: Rc<RefCell<Option<Announce>>>,
    woken: Arc<AtomicUsize>,
    /// The other homes a reload hands the policy to, and each one's engine's calls and refusal.
    homes: Homes,
    home_calls: HomeCalls,
    store: Option<Store>,
}

thread_local! {
    static APPS: RefCell<HashMap<i64, Held>> = RefCell::new(HashMap::new());
}

fn text(request: &Map, name: &str) -> Option<String> {
    match request.get(name) {
        Some(Value::Str(found)) => found.as_str().map(str::to_owned),
        _ => None,
    }
}

fn raised(class: &str) -> Value {
    object([("raised", Value::from(class))])
}

fn drain(calls: &Calls) -> Value {
    Value::Array(std::mem::take(&mut *calls.borrow_mut()))
}

/// What the proxy reads back after every call: the settings in force and stored, whether a good read was had, the
/// events App queued for its host (oldest first), and how often the card inbox's wake was called.
fn state(held: &Held) -> Map {
    let (settings, stored) = held.app.harness_settings();
    let mut events = Vec::new();
    while let Some(event) = held.events.next(Duration::ZERO) {
        events.push(event);
    }
    let mut map = Map::new();
    map.insert("settings".into(), Value::Object(settings.clone()));
    map.insert("stored".into(), Value::Object(stored.clone()));
    map.insert("good".into(), Value::Bool(World::settings_good(&held.app)));
    map.insert("managed".into(), managed_value(&World::managed(&held.app)));
    map.insert("events".into(), Value::Array(events));
    map.insert(
        "woken".into(),
        Value::from(held.woken.swap(0, Ordering::SeqCst) as i64),
    );
    map.insert("made".into(), drain(&held.made));
    map.insert("applied".into(), drain(&held.applied));
    if !held.home_calls.is_empty() {
        let each = held.home_calls.iter().map(|(calls, _)| drain(calls));
        map.insert("homes_applied".into(), Value::Array(each.collect()));
    }
    map
}

/// `app.new {homes: N}`: N other homes (at most three), each run's engine a recorder.
fn other_homes(request: &Map) -> (Homes, HomeCalls) {
    let count = match request.get("homes") {
        Some(Value::Int(number)) => number.as_i64().unwrap_or(0).clamp(0, 3),
        _ => 0,
    };
    let mut homes = Homes::default();
    let mut calls = Vec::new();
    for index in 0..count {
        let recorder = Recorder(Rc::default(), Rc::default());
        calls.push((Rc::clone(&recorder.0), Rc::clone(&recorder.1)));
        homes.runs.push(HomeRun {
            key: format!("home-{index}"),
            path: format!("home-{index}"),
            alias: Value::Null,
            lock: Rc::new(RefCell::new(Box::new(NoLock))),
            backend: Box::new(NoBackend),
            engine: Box::new(recorder),
            retiring: false,
            other_home: false,
            asked_at: f64::NEG_INFINITY,
        });
    }
    (homes, calls)
}

fn open(request: &Map) -> Result<Held, String> {
    let home = text(request, "home").ok_or("home is required")?;
    let root = text(request, "project_root").unwrap_or_default();
    let mut paths = car_watcher::app::paths(Some(&home), &root).map_err(str::to_owned)?;
    // The reference's App with enable_logging=False writes no log: App's own is kept out of the test's home.
    if let Some(log) = text(request, "log_file") {
        paths.log_file = log;
    }
    let host = Arc::new(AppHost {
        inner: SystemHost::new(&root),
        managed: Mutex::new(crate::bridge::managed_of(request.get("managed"))),
    });
    let events = Arc::new(Events::new());
    let made: Calls = Rc::default();
    let applied: Calls = Rc::default();
    let announce = Rc::new(RefCell::new(None));
    let (homes, home_calls) = other_homes(request);
    let app = App::new(Start {
        paths,
        project_root: root,
        codex_home: text(request, "codex_home").unwrap_or_default(),
        plug: Arc::new(car_policy::plug::Guarded::null()),
        host: Arc::clone(&host) as Arc<dyn Host>,
        events: Arc::clone(&events),
        maker: Box::new(Maker {
            made: Rc::clone(&made),
            applied: Rc::clone(&applied),
            announce: Rc::clone(&announce),
        }),
        popup: car_watcher::surface::new_popup(),
    });
    // `engine.store` (`app.new {store: true}`): opened once, as the engine the reference builds holds its own.
    let store = if matches!(request.get("store"), Some(Value::Bool(true))) {
        let options = car_store::Options::new(Arc::new(car_watcher::app::Probe));
        let opened = Store::open_with(Path::new(&app.paths.state_dir), options);
        Some(opened.map_err(|error| Failed::from(error).class)?)
    } else {
        None
    };
    Ok(Held {
        app,
        host,
        events,
        made,
        applied,
        announce,
        woken: Arc::new(AtomicUsize::new(0)),
        homes,
        home_calls,
        store,
    })
}

fn failed(failure: &Failed) -> Value {
    raised(&failure.class)
}

/// One call on an App already made.
fn step(call: &str, held: &mut Held, request: &Map) -> Value {
    if request.contains_key("managed") {
        *held
            .host
            .managed
            .lock()
            .unwrap_or_else(PoisonError::into_inner) =
            crate::bridge::managed_of(request.get("managed"));
    }
    let mut answer = Map::new();
    match call {
        "app.refresh" => {
            if matches!(request.get("engine"), Some(Value::Bool(true))) {
                let refused: Vec<i64> = match request.get("refuse") {
                    Some(Value::Array(items)) => items
                        .iter()
                        .filter_map(|item| match item {
                            Value::Int(number) => number.as_i64(),
                            _ => None,
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                for (index, (_, refuse)) in held.home_calls.iter().enumerate() {
                    refuse.set(refused.contains(&(index as i64)));
                }
                let store = held
                    .store
                    .as_ref()
                    .filter(|_| matches!(request.get("store"), Some(Value::Bool(true))));
                let with_homes = matches!(request.get("homes"), Some(Value::Bool(true)));
                let mut engine: Box<dyn TickEngine> = Box::new(Recorder::new(&held.applied));
                let (app, homes) = (&mut held.app, &mut held.homes);
                let reload = Reload {
                    engine: &mut *engine,
                    store,
                    homes: with_homes.then_some(homes),
                };
                // A refusal ends the reload as the reference's raise ends `refresh_settings` (the loop records it).
                let ended = catch_unwind(AssertUnwindSafe(|| {
                    World::refresh_settings(app, Some(reload));
                }));
                answer.insert("refused".into(), Value::Bool(ended.is_err()));
            } else {
                World::refresh_settings(&mut held.app, None);
            }
        }
        "app.engine" => {
            let state_dir = held.app.paths.state_dir.clone();
            let options = car_store::Options::new(Arc::new(car_watcher::app::Probe));
            match Store::open_with(Path::new(&state_dir), options) {
                Ok(store) => {
                    let store = Rc::new(store);
                    match World::engine(&mut held.app, &store) {
                        Ok(_engine) => {
                            answer.insert("built".into(), Value::Bool(true));
                        }
                        Err(failure) => {
                            answer.insert("built".into(), Value::Bool(false));
                            answer.insert("raised".into(), Value::from(failure.class.as_str()));
                        }
                    }
                }
                Err(error) => {
                    answer.insert("built".into(), Value::Bool(false));
                    answer.insert(
                        "raised".into(),
                        Value::from(Failed::from(error).class.as_str()),
                    );
                }
            }
        }
        "app.announce" => {
            let Some(announce) = held.announce.borrow().clone() else {
                return raised("no_announce");
            };
            let event = text(request, "event").unwrap_or_default();
            let detail = match request.get("detail") {
                Some(Value::Object(map)) => map.clone(),
                _ => Map::new(),
            };
            let identity = request.get("identity").cloned().unwrap_or(Value::Null);
            match announce(&event, &detail, &|| identity.clone()) {
                Ok(shown) => {
                    answer.insert("shown".into(), Value::Bool(shown));
                }
                Err(failure) => return failed(&failure),
            }
        }
        "app.inbox" => {
            let inbox = held.events.inbox();
            match text(request, "op").as_deref() {
                Some("attach") => {
                    let woken = Arc::clone(&held.woken);
                    inbox.attach(Arc::new(move || {
                        woken.fetch_add(1, Ordering::SeqCst);
                        true
                    }));
                }
                Some("take") => {
                    let taken = inbox
                        .take()
                        .iter()
                        .map(|notice| notice.to_value())
                        .collect();
                    answer.insert("notices".into(), Value::Array(taken));
                }
                Some("detach") => {
                    let left = inbox
                        .detach()
                        .iter()
                        .map(|notice| notice.to_value())
                        .collect();
                    answer.insert("notices".into(), Value::Array(left));
                }
                _ => {}
            }
            answer.insert("attached".into(), Value::Bool(inbox.attached()));
        }
        _ => return raised("not_ported"),
    }
    let mut map = state(held);
    for (key, value) in answer {
        map.insert(key, value);
    }
    Value::Object(map)
}

/// `app.new`, `app.close` and the steps between: the reply's value.
pub fn answer(call: &str, request: &Map) -> Value {
    let id = match request.get("session") {
        Some(Value::Int(number)) => number.as_i64().unwrap_or(0),
        _ => 0,
    };
    match call {
        "app.new" => match catch_unwind(AssertUnwindSafe(|| open(request))) {
            Ok(Ok(held)) => {
                let reply = Value::Object(state(&held));
                APPS.with(|apps| apps.borrow_mut().insert(id, held));
                reply
            }
            Ok(Err(why)) => raised(&why),
            Err(_) => raised("panic"),
        },
        "app.close" => {
            APPS.with(|apps| apps.borrow_mut().remove(&id));
            Value::Null
        }
        _ => APPS.with(|apps| {
            let mut apps = apps.borrow_mut();
            let Some(held) = apps.get_mut(&id) else {
                return raised("no_session");
            };
            // D15: a panic is caught at the boundary, and said.
            catch_unwind(AssertUnwindSafe(|| step(call, held, request)))
                .unwrap_or_else(|_| raised("panic"))
        }),
    }
}
