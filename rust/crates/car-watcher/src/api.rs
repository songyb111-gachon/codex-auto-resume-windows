//! The `Watcher` API car-host's exports drive (S6.2b; P6-DESIGN 1.2, 1.5): start, stop, next_event, post_action,
//! bridge. Nothing here is an export: car-host's `abi.rs` holds the six and their wire (the contracts), and maps each
//! of these calls onto them.
//!
//! * `start(request, factory)`: `{"argv": [...], "home": ..., "image": ...}`. The launcher's logic
//!   (`launcher::guarded`) runs on a thread of its own, every panic caught (D15); its watcher is the watch loop over
//!   [`App`](crate::app::App), in this process; `ended {exit_code}` is queued last, always.
//! * `stop()`: the in-process stop - `StopEvent(state_dir).signal()`, what the icon's Stop item does.
//! * `next_event(timeout)`: the next of the event table's events (`events::Events`).
//! * `post_action(action)`: the closed action table; the actors are the reference's (`toast`, `tray`).
//! * `bridge(line)`: one `bridge serve` request answered in process by car-control, the same bytes.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use car_machine::json::{Map, Value};
use car_policy::plug::Guarded;

use crate::app::{App, EngineMaker, NotJoined, Start};
use crate::events::Events;
use crate::launcher::{Child, LauncherWorld};

/// How an edition's plug is made for a home: `edition.load(paths)` (the standard edition's: [`null`]). The home is
/// handed in because the reference makes a plug per home (`edition.plug(paths)`, `plug.create(paths)`).
pub type Factory = fn(&car_config::Paths) -> Guarded;

/// The standard edition's factory: NULL whatever the home.
pub fn null(_paths: &car_config::Paths) -> Guarded {
    Guarded::null()
}

/// A program's path as v0.6.26 spells the module's path it finds `config.PROJECT_ROOT` from (`Path(__file__).resolve()`,
/// `os.path.realpath` non-strict: long names for 8.3 ones, links followed, the real letter case), for car-host's project
/// root: the host's image is its path as it was started, which can be an 8.3 one or another letter case. An empty text
/// is left as it is.
pub fn resolved(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    car_platform::paths::realpath(path)
}

/// The process's logbook as an edition's code writes to it (`logging.getLogger(LOGGER_NAME).info(line)`): the watcher's
/// one log once its App has made it; in a process with no watcher (the CLI, the bridge, the MCP server) nothing, as
/// the reference's logger has no handler there.
pub type LogLine = Arc<dyn Fn(&str) + Send + Sync>;

fn log_cell() -> &'static Mutex<Option<LogLine>> {
    static SINK: OnceLock<Mutex<Option<LogLine>>> = OnceLock::new();
    SINK.get_or_init(|| Mutex::new(None))
}

/// The watcher's App hands its log here as it is made.
pub fn set_log(sink: LogLine) {
    *log_cell().lock().unwrap_or_else(PoisonError::into_inner) = Some(sink);
}

/// One INFO line in the process's logbook, or nothing where the process has none.
pub fn log(line: &str) {
    let sink = log_cell()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    if let Some(sink) = sink {
        sink(line);
    }
}

/// `edition.plug(paths)`: this process's plug, made the first time a part of the watcher asks for it and the same
/// object every time after - the launcher's P13 questions, App (the engine's, the icon's and the cards' control
/// layer), the icon's actions and the bridge all hold this one, so what a plug keeps is seen by every part.
pub struct SharedPlug {
    factory: Factory,
    made: OnceLock<Arc<Guarded>>,
}

impl SharedPlug {
    pub fn new(factory: Factory) -> SharedPlug {
        SharedPlug {
            factory,
            made: OnceLock::new(),
        }
    }

    /// The one plug, made now for `paths` if no part asked before (one process runs one home: the first home's plug
    /// is every later caller's, as `edition.plug`'s cache keyed by the home answers it).
    pub fn get(&self, paths: &car_config::Paths) -> Arc<Guarded> {
        Arc::clone(self.made.get_or_init(|| Arc::new((self.factory)(paths))))
    }

    /// The plug already made, if a part asked for it.
    pub fn made(&self) -> Option<Arc<Guarded>> {
        self.made.get().cloned()
    }

    /// The plug for a home the launcher names: `edition.plug(Paths(home))`; NULL where no paths can be made of it (no
    /// plug is made then, so a later part with a home still makes the edition's).
    fn for_home(&self, home: &Path, project_root: &str) -> Arc<Guarded> {
        match home_paths(home, project_root) {
            Some(paths) => self.get(&paths),
            None => self.made().unwrap_or_else(|| Arc::new(Guarded::null())),
        }
    }
}

/// What a request could not be started with (car-host answers it in its own words).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    BadRequest,
    AlreadyStarted,
}

/// One watcher process's core.
pub struct Watcher {
    events: Arc<Events>,
    state: Arc<Mutex<Option<String>>>,
    home: Option<String>,
    project_root: String,
    plug: Arc<SharedPlug>,
    popup: crate::surface::Popup,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
}

fn texts(value: &Value) -> Option<Vec<String>> {
    match value {
        Value::Array(items) => items
            .iter()
            .map(|each| match each {
                Value::Str(text) => text.as_str().map(str::to_owned),
                _ => None,
            })
            .collect(),
        _ => None,
    }
}

/// The real launcher world: this process, its folder, the edition's plug, car-platform's one starter.
struct SystemLauncher {
    here: PathBuf,
    image: PathBuf,
    project_root: String,
    plug: Arc<SharedPlug>,
    events: Arc<Events>,
    state: Arc<Mutex<Option<String>>>,
    maker: Option<Box<dyn FnOnce() -> Box<dyn EngineMaker> + Send>>,
    popup: crate::surface::Popup,
}

struct Process(car_platform::spawn::Detached);

impl Child for Process {
    fn pid(&self) -> u32 {
        self.0.id()
    }
    fn wait(&mut self) -> i32 {
        self.0.wait().unwrap_or(crate::watchloop::EXIT_ERROR)
    }
}

fn home_paths(home: &Path, project_root: &str) -> Option<car_config::Paths> {
    crate::app::paths(Some(&home.to_string_lossy()), project_root).ok()
}

impl LauncherWorld for SystemLauncher {
    fn here(&self) -> PathBuf {
        self.here.clone()
    }
    fn pid(&self) -> u32 {
        std::process::id()
    }
    fn env(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }
    fn take_env(&mut self, name: &str) -> Option<String> {
        // `os.environ.pop(name)`: car-platform's start module removes it, so no child of this process sees it.
        car_platform::spawn::take_from_environment(name)
    }
    /// Ended early by the host's stop (REVRACE F1): the launcher then starts no watcher.
    fn sleep(&mut self, seconds: f64) {
        self.events.sleep_unless_stopped(seconds);
    }
    fn stop_asked(&mut self) -> bool {
        self.events.stop_asked()
    }
    fn monotonic(&mut self) -> f64 {
        crate::clock::monotonic()
    }
    fn stamp(&self) -> String {
        use car_machine::localclock::LocalClock;
        match car_platform::localclock::Crt.localtime(crate::clock::wall().floor()) {
            Ok(tm) => format!(
                "[{:04}-{:02}-{:02} {:02}:{:02}:{:02}] ",
                tm.year, tm.mon, tm.mday, tm.hour, tm.min, tm.sec
            ),
            Err(_) => "[0000-00-00 00:00:00] ".into(),
        }
    }
    /// The alpha's reading of `_usable`: a copy that carries the host (`app\bin\CodexAutoResume.exe`).
    fn usable(&self, root: &Path) -> bool {
        root.join("bin").join("CodexAutoResume.exe").is_file()
    }
    fn codex_home(&self) -> PathBuf {
        // watcher_launcher.codex_home(): `Path(value).expanduser()` raises RuntimeError for a `~` it cannot expand,
        // `os.environ.get("USERPROFILE") or str(Path.home())` where there is no profile.
        match std::env::var("CODEX_HOME")
            .ok()
            .filter(|found| !found.is_empty())
        {
            Some(found) => PathBuf::from(
                car_machine::winpath::expanduser(&found, &|name: &str| std::env::var(name).ok())
                    .unwrap_or_else(|_| car_platform::paths::raise_no_home()),
            ),
            None => PathBuf::from(
                std::env::var("USERPROFILE")
                    .ok()
                    .filter(|found| !found.is_empty())
                    .unwrap_or_else(car_platform::paths::path_home),
            )
            .join(".codex"),
        }
    }
    fn supervise(&mut self, home: &Path, facts: &Value) -> Option<String> {
        match self
            .plug
            .for_home(home, &self.project_root)
            .supervise(facts)
        {
            car_policy::plug::Answer::Is(word) => Some(word.as_str().to_owned()),
            car_policy::plug::Answer::Defer => None,
        }
    }
    fn plug_is_null(&mut self, home: &Path) -> bool {
        self.plug.for_home(home, &self.project_root).is_null()
    }
    fn supervise_held(&mut self, home: &Path) -> Value {
        self.plug
            .for_home(home, &self.project_root)
            .supervise_held()
    }
    fn ended_cleanly(&mut self, home: &Path) -> Option<bool> {
        let paths = home_paths(home, &self.project_root)?;
        let state = Path::new(&paths.state_dir);
        if !state.join("state.sqlite").is_file() {
            return None;
        }
        let mut options = car_store::Options::new(Arc::new(crate::app::Probe));
        options.check = false;
        let mut store = car_store::Store::open_with(state, options).ok()?;
        let status = store.watcher_status().ok().flatten();
        store.close();
        match status.and_then(|row| row.get("end_mark").cloned()) {
            Some(Value::Str(mark)) if matches!(mark.as_str(), Some("clean" | "memory_guard")) => {
                Some(true)
            }
            Some(Value::Str(mark)) if mark.as_str() == Some("running") => Some(false),
            _ => None,
        }
    }
    fn probe_available(&mut self, home: &Path) -> bool {
        home_paths(home, &self.project_root).is_some()
    }
    fn watcher_running(&mut self, home: &Path) -> Option<bool> {
        App::watcher_running(&home_paths(home, &self.project_root)?.state_dir)
    }
    fn run_watcher(&mut self, home: &Path, command: &[String]) -> i32 {
        if command != ["run"] {
            // The host runs the watcher; every other command is the console core's (`codex-auto-resume.exe`).
            return crate::watchloop::EXIT_ERROR;
        }
        let Some(paths) = home_paths(home, &self.project_root) else {
            return crate::watchloop::EXIT_ERROR;
        };
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = Some(paths.state_dir.clone());
        let host = Arc::new(car_control::host::SystemHost::new(&self.project_root));
        let codex_home = car_control::host::Host::codex_home(&*host);
        let maker = self.maker.take().map_or_else(
            || Box::new(NotJoined) as Box<dyn EngineMaker>,
            |make| make(),
        );
        let plug = self.plug.get(&paths);
        let mut app = App::new(Start {
            paths,
            project_root: self.project_root.clone(),
            codex_home,
            plug,
            host,
            events: Arc::clone(&self.events),
            maker,
            popup: Arc::clone(&self.popup),
        });
        let mut state = crate::watchloop::Loop::new();
        crate::watchloop::run(&mut app, &mut state, false, None)
    }
    fn child_program(&self) -> Option<PathBuf> {
        self.image.is_file().then(|| self.image.clone())
    }
    fn start_child(&mut self, arguments: &[String]) -> Result<Box<dyn Child>, String> {
        let spawn = car_platform::spawn::Spawn::new(arguments.iter().cloned()).with_streams(
            car_platform::spawn::Stream::Null,
            car_platform::spawn::Stream::Null,
            car_platform::spawn::Stream::Null,
        );
        car_platform::spawn::SystemStarter
            .start_detached(&spawn, cfg!(test))
            .map(|child| Box::new(Process(child)) as Box<dyn Child>)
            .map_err(|error| python_os_error(&error))
    }
    fn relaunch(&mut self, arguments: &[String]) -> Result<(), String> {
        let mut env: Vec<(std::ffi::OsString, std::ffi::OsString)> = std::env::vars_os().collect();
        env.push((crate::launcher::RELAUNCH_MARK.into(), "1".into()));
        let spawn = car_platform::spawn::Spawn::new(arguments.iter().cloned())
            .with_env(env)
            .with_flags(
                car_platform::spawn::DETACHED_PROCESS
                    | car_platform::spawn::CREATE_NEW_PROCESS_GROUP,
            )
            .with_streams(
                car_platform::spawn::Stream::Null,
                car_platform::spawn::Stream::Null,
                car_platform::spawn::Stream::Null,
            );
        car_platform::spawn::SystemStarter
            .start_detached(&spawn, cfg!(test))
            .map(|_| ())
            .map_err(|error| python_os_error(&error))
    }
}

/// `"%s" % exc` of the OSError `subprocess.Popen` raises (the launcher's "could not start ...: %s", REVIEW-std N3):
/// `[WinError N] <Windows' message>`, never the Display of [`car_platform::spawn::SpawnError`].
fn python_os_error(error: &car_platform::spawn::SpawnError) -> String {
    match error {
        car_platform::spawn::SpawnError::Os(error) => car_control::host::os_error_text(error),
        other => other.to_string(),
    }
}

impl Watcher {
    /// `car_start`'s request read: `argv` a list of texts (required), `home` a text or absent, `image` the host's own
    /// path. The launcher runs on its own thread; this returns once it is started.
    pub fn start(
        request: &Value,
        factory: Factory,
        project_root: &str,
    ) -> Result<Watcher, Refused> {
        Watcher::start_with(request, factory, project_root, None)
    }

    /// The same, with the engine maker the integration joins (S6.2b).
    pub fn start_with(
        request: &Value,
        factory: Factory,
        project_root: &str,
        maker: Option<Box<dyn FnOnce() -> Box<dyn EngineMaker> + Send>>,
    ) -> Result<Watcher, Refused> {
        let Value::Object(map) = request else {
            return Err(Refused::BadRequest);
        };
        let argv = map.get("argv").and_then(texts).ok_or(Refused::BadRequest)?;
        let image = match map.get("image") {
            Some(Value::Str(text)) => PathBuf::from(text.as_str().unwrap_or_default()),
            _ => std::env::current_exe().unwrap_or_default(),
        };
        let home = match map.get("home") {
            Some(Value::Str(text)) => text.as_str().map(str::to_owned),
            _ => None,
        };
        // `--home <home> run` (car-legacy's form) names the home; the launcher's folder is that home, as the Python
        // launcher's folder is the installation root it was copied to.
        let (argv, home) = match argv.as_slice() {
            [flag, named, rest @ ..] if flag == "--home" => (rest.to_vec(), Some(named.clone())),
            _ => (argv, home),
        };
        let here = match &home {
            Some(home) => PathBuf::from(home),
            None => image
                .parent()
                .and_then(Path::parent)
                .and_then(Path::parent)
                .map(Path::to_path_buf)
                .unwrap_or_default(),
        };
        let events = Arc::new(Events::new());
        let state = Arc::new(Mutex::new(None));
        let plug = Arc::new(SharedPlug::new(factory));
        let popup = crate::surface::new_popup();
        let mut world = SystemLauncher {
            here,
            image,
            project_root: project_root.to_owned(),
            plug: Arc::clone(&plug),
            events: Arc::clone(&events),
            state: Arc::clone(&state),
            maker,
            popup: Arc::clone(&popup),
        };
        let ended = Arc::clone(&events);
        // The watcher reads the state, the settings and Codex's lines: a deep stack (car-machine `stack`).
        let thread = car_machine::stack::try_spawn_deep("watcher", move || {
            let code = car_machine::caught::catch(std::panic::AssertUnwindSafe(|| {
                crate::launcher::guarded(&mut world, &argv)
            }))
            .unwrap_or(crate::watchloop::EXIT_ERROR);
            ended.end(code);
        })
        .map_err(|_| Refused::BadRequest)?;
        Ok(Watcher {
            events,
            state,
            home,
            project_root: project_root.to_owned(),
            plug,
            popup,
            thread: Mutex::new(Some(thread)),
        })
    }

    /// `car_stop`: the stop event signalled, as the icon's Stop item does; 0 when nothing ran to be stopped. The stop
    /// is kept whatever the answer (REVRACE F1): one asked while the launcher waits ends its wait and starts no
    /// watcher, and one asked before the watcher's stop event exists, or before its reset, is signalled by the watcher
    /// itself right after (`App::enter_stop`). Kept first, then signalled: a watcher that did not see it kept has made
    /// its event by then, so the signal here reaches it.
    pub fn stop(&self) -> i32 {
        self.events.ask_stop();
        let state = self
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        match state {
            Some(state_dir) => match car_platform::sync::StopEvent::new(&state_dir) {
                Ok(stop) => i32::from(stop.signal()),
                Err(_) => 0,
            },
            None => 0,
        }
    }

    /// `car_next_event(timeout)`.
    pub fn next_event(&self, timeout: Duration) -> Option<Value> {
        self.events.next(timeout)
    }

    /// The host's answers to the two waits and the card stack's attachment (`tray_started`, `closed`,
    /// `cards_attached`, `cards_detached`); `toggle`, `stop` and `disarm_power` through the control layer with the
    /// reference's actors; `popup {call, args}` done as `perform` does it (`surface::Shared::act`) and
    /// `failure_seen`/`mark_seen` as the icon's `_failure_seen` (`acknowledge_failure()`), each followed at once by a
    /// snapshot drawn from the outcome; `open_dashboard` and `open_chat` as `ui/tray/dashboard.py` opens the window,
    /// `notice_action` as `App._notice_action` (`notifier.activate`, actor "toast"); `cards_attached`/`cards_detached`
    /// attach and detach the card stack's inbox, and `notice_complete {id, shown}` ends a card's notice
    /// (`notifier.complete`).
    pub fn post_action(&self, action: &str, fields: &Map) -> Value {
        let answer = |ok: bool| {
            let mut map = Map::new();
            map.insert("ok".into(), Value::Bool(ok));
            Value::Object(map)
        };
        match action {
            "tray_started" => {
                self.events.tray_started(true);
                answer(true)
            }
            "closed" => {
                self.events.closed();
                answer(true)
            }
            "cards_attached" => {
                self.events.attach_cards();
                answer(true)
            }
            "cards_detached" => {
                // The stack's `stop`: what it never took ends as the toast, off this thread (`_complete(notice, False)`).
                let waiting = self.events.detach_cards();
                if !waiting.is_empty() {
                    let paths = self.paths();
                    car_machine::stack::spawn_deep(move || {
                        complete_untaken(
                            waiting,
                            |notice| crate::notices::complete(notice, &Value::Bool(false)),
                            |line| {
                                if let Some(paths) = &paths {
                                    log_line(paths, line);
                                }
                            },
                        );
                    });
                }
                answer(true)
            }
            "notice_complete" => {
                // `notifier.complete(notice, shown is True)`; the host posts it on a worker thread (PowerShell runs).
                let id = fields.get("id").cloned().unwrap_or(Value::Null);
                match self.events.take_posted(&id) {
                    Some(notice) => {
                        let shown =
                            Value::Bool(matches!(fields.get("shown"), Some(Value::Bool(true))));
                        answer(crate::notices::complete(&notice, &shown))
                    }
                    None => answer(false),
                }
            }
            "stop" => answer(
                self.stop() != 0
                    || self
                        .state
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .is_some(),
            ),
            "toggle" | "disarm_power" => match self.control() {
                Some(control) => {
                    let done = if action == "toggle" {
                        let paused = fields.get("paused").is_some_and(car_machine::pyval::truthy);
                        control.set_enabled(paused).is_ok()
                    } else {
                        control.disarm_power_action("tray").is_ok()
                    };
                    answer(done)
                }
                None => answer(false),
            },
            "popup" => match self.control() {
                Some(control) => {
                    let call = match fields.get("call") {
                        Some(Value::Str(call)) => call.as_str().unwrap_or_default().to_owned(),
                        _ => String::new(),
                    };
                    let args = fields.get("args").cloned().unwrap_or(Value::Null);
                    let source = self.names();
                    let popup = crate::surface::ControlPopup {
                        control: &control,
                        source,
                    };
                    let said = crate::surface::held(&self.popup).act(
                        &popup,
                        &call,
                        &args,
                        crate::clock::wall(),
                    );
                    self.snapshot_now(&control);
                    said
                }
                None => answer(false),
            },
            "failure_seen" | "mark_seen" => match self.control() {
                Some(control) => match control.acknowledge_failure(None, false) {
                    Ok(_) => {
                        self.snapshot_now(&control);
                        answer(true)
                    }
                    Err(failure) => {
                        let failed = crate::fail::Failed::from(failure);
                        self.log(&format!(
                            "tray failure acknowledgement failed ({})",
                            failed.class
                        ));
                        answer(false)
                    }
                },
                None => answer(false),
            },
            "open_dashboard" | "open_chat" => {
                let Some(paths) = self.paths() else {
                    return answer(false);
                };
                let home = Path::new(&paths.home);
                let opened = if action == "open_dashboard" {
                    let page = match fields.get("page") {
                        Some(Value::Str(page)) => page.as_str(),
                        _ => None,
                    };
                    let row = fields.get("row").filter(|row| !matches!(row, Value::Null));
                    crate::dashboard::open_dashboard(home, page, row)
                } else {
                    crate::dashboard::open_chat(home, fields.get("thread").unwrap_or(&Value::Null))
                };
                match opened {
                    Ok(done) => answer(done),
                    Err(refused) => {
                        let mut map = Map::new();
                        map.insert("ok".into(), Value::Bool(false));
                        // The exception's class, whatever raised it: a value refused (ValueError) or a start Windows
                        // refused (the OSError's class) - the reference's perform answers ("failed",
                        // type(exc).__name__), never the message.
                        map.insert("error".into(), Value::from(refused.class()));
                        Value::Object(map)
                    }
                }
            }
            "log" => {
                // The surfaces' `log=self.logger.info` (runtime/app.py:644): one line of the watcher's log. A line
                // the log cannot encode (a lone surrogate) is dropped, as the reference's handler drops a record it
                // cannot write; with no home yet the host notes the line in launcher.log instead.
                if self.paths().is_none() {
                    return answer(false);
                }
                if let Some(Value::Str(line)) = fields.get("line")
                    && let Some(line) = line.as_str()
                {
                    self.info(line);
                }
                answer(true)
            }
            "notice_action" => match (self.control(), self.paths()) {
                (Some(control), Some(paths)) => {
                    let uri = fields.get("uri").cloned().unwrap_or(Value::Null);
                    let word = crate::surface::activate(self, &control, &paths, &uri);
                    let mut map = Map::new();
                    map.insert("ok".into(), Value::Bool(true));
                    map.insert("result".into(), Value::from(word));
                    Value::Object(map)
                }
                _ => answer(false),
            },
            _ => {
                let mut map = Map::new();
                map.insert("ok".into(), Value::Bool(false));
                map.insert("error".into(), Value::from("not_ported"));
                Value::Object(map)
            }
        }
    }

    /// The event queue and the card stack's inbox.
    pub fn events(&self) -> &Events {
        &self.events
    }

    /// One line of the watcher's log, from the host's side (`self.logger.info`).
    pub fn info(&self, line: &str) {
        self.log(line);
    }

    /// The popup's names, as App reads them (`App.source()`).
    fn names(&self) -> Option<car_codex::source::LocalSource> {
        let paths = self.paths()?;
        let host = car_control::host::SystemHost::new(&self.project_root);
        crate::surface::names(&host, &paths.split_chains_file)
    }

    /// The last snapshot again, at once, with the icon's answers asked again and the popup's view drawn from what the
    /// click changed - where a tray snapshot was sent before.
    fn snapshot_now(&self, control: &car_control::Control) {
        let mut popup = crate::surface::held(&self.popup);
        let Some(mut last) = popup.snapshot.clone() else {
            return;
        };
        crate::surface::icon_answers(control, &mut last);
        popup.snapshot = Some(last.clone());
        let field = popup.field(crate::clock::wall());
        drop(popup);
        self.events.queue_snapshot(Value::Object(last), field);
    }

    /// The watcher's paths, once it runs.
    fn paths(&self) -> Option<car_config::Paths> {
        let state = self
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()?;
        let home = Path::new(&state).parent()?.to_string_lossy().into_owned();
        crate::app::paths(Some(&home), &self.project_root).ok()
    }

    /// One line in the watcher's log, where it runs.
    fn log(&self, line: &str) {
        if let Some(paths) = self.paths() {
            log_line(&paths, line);
        }
    }

    /// `App._record_failure(label)` for a failure the host's boundary caught (D15): the class alone in the main log,
    /// the detail in the rotating `errors.log` - once the watcher has a home; nothing before.
    pub fn record_failure(&self, label: &str, class: &str, detail: &str) {
        let Some(paths) = self.paths() else {
            return;
        };
        self.log(&format!("{label} failed ({class}); no submission was made"));
        let path = std::path::PathBuf::from(&paths.error_log);
        let _ = (|| -> std::io::Result<()> {
            use std::io::Write;
            let mut stream = car_machine::pyfile::options()
                .create(true)
                .append(true)
                .open(&path)?;
            let when = crate::app::stamp_now();
            let text = format!("{when}{label}\n{class}: {detail}\n");
            stream.write_all(text.replace('\n', "\r\n").as_bytes())?;
            drop(stream);
            if std::fs::metadata(&path)?.len() > 2_000_000 {
                car_platform::files::replace(&path, &path.with_extension("log.1"))?;
            }
            Ok(())
        })();
    }

    /// The control layer bound to the watcher's home, once the watcher runs.
    fn control(&self) -> Option<car_control::Control> {
        let paths = self.paths()?;
        let plug = self.plug.get(&paths);
        Some(car_control::Control::new(
            paths,
            Arc::new(car_control::host::SystemHost::new(&self.project_root)),
            plug,
        ))
    }

    /// `car_bridge`: one `bridge serve` request, its reply bytes as `bridge serve` writes them.
    pub fn bridge(&self, line: &[u8]) -> Vec<u8> {
        let home = self.home.clone().or_else(|| {
            let state = self
                .state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()?;
            Some(Path::new(&state).parent()?.to_string_lossy().into_owned())
        });
        let Ok(paths) = crate::app::paths(home.as_deref(), &self.project_root) else {
            return Vec::new();
        };
        // S6.2b4: the bridge's host answers Diagnostics' check and Rescan's judge by the watcher's own rules.
        let plug = self.plug.get(&paths);
        let host = crate::checkhost::WatcherHost::system(
            Arc::new(car_control::host::SystemHost::new(&self.project_root)),
            Arc::clone(&plug),
            &self.project_root,
        );
        let control = car_control::Control::new(paths, Arc::new(host), plug);
        let mut input: &[u8] = line;
        let mut output = Vec::new();
        car_control::bridge::serve(&control, &mut input, &mut output);
        output
    }

    /// Whether `ended` has been queued.
    pub fn ended(&self) -> bool {
        self.events.is_ended()
    }

    /// Wait for the launcher's thread (after `ended`).
    pub fn join(&self) {
        if let Some(thread) = self
            .thread
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            let _ = thread.join();
        }
    }
}

/// One line in the log of the watcher at `paths`.
fn log_line(paths: &car_config::Paths, line: &str) {
    let log = car_config::logbook::Logbook::open(&paths.log_file, "", &[])
        .with_rename(car_platform::files::rename);
    log.info(line, &crate::clock::LogClock::here());
}

/// The card stack's `_complete(notice, False)` for each notice it never took, each through its `_quietly`
/// (`ui/card/stack.py:259`, D15): a panic costs that notice alone and is the line the reference wrote for it.
fn complete_untaken<T>(waiting: Vec<T>, complete: impl Fn(&T) -> bool, log: impl Fn(&str)) {
    for notice in waiting {
        if let Err(failed) = crate::fail::guarded(|| Ok(complete(&notice))) {
            crate::fail::quietly(|| {
                log(&format!(
                    "notification card callback failed ({})",
                    failed.class
                ))
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use car_policy::plug::{HookFailed, Plug};

    /// D15: a notice the card stack never took whose completion panics costs that notice alone - said as the stack's
    /// `_quietly` said it - and the notices after it are still completed.
    #[test]
    fn a_panic_completing_one_untaken_notice_costs_that_notice_alone() {
        let completed: Mutex<Vec<&str>> = Mutex::new(Vec::new());
        let lines: Mutex<Vec<String>> = Mutex::new(Vec::new());
        complete_untaken(
            vec!["first", "second", "third"],
            |notice| {
                if *notice == "first" {
                    panic!("KeyError: 'id'");
                }
                completed.lock().unwrap().push(notice);
                true
            },
            |line| lines.lock().unwrap().push(line.to_owned()),
        );
        assert_eq!(*completed.lock().unwrap(), ["second", "third"]);
        assert_eq!(
            *lines.lock().unwrap(),
            ["notification card callback failed (KeyError)"]
        );
    }
    use std::sync::atomic::{AtomicI64, Ordering};

    /// A plug with state of its own: each `supervise_held` answers how many times this one plug object was asked.
    struct Counting(AtomicI64);

    impl Plug for Counting {
        fn supervise_held(&self) -> Result<Value, HookFailed> {
            Ok(Value::Int(
                (self.0.fetch_add(1, Ordering::SeqCst) + 1).into(),
            ))
        }
    }

    fn counting(_paths: &car_config::Paths) -> Guarded {
        Guarded::new(Box::new(Counting(AtomicI64::new(0))))
    }

    fn count(asked: i64) -> Value {
        Value::Int(asked.into())
    }

    /// REVIEW-std N3: a supervised start or the relaunch that Windows refuses says what the reference's `"%s" % exc`
    /// says of subprocess.Popen's OSError - `[WinError N] <Windows' message>`, its trailing full stop off - never
    /// SpawnError's Display ("the program could not be started: ... (os error N)"). The program is a text file named
    /// .exe in a scratch folder: Windows refuses it (216, as v0.6.26's Popen is refused for the same bytes), nothing runs.
    #[test]
    fn a_refused_start_says_what_pythons_oserror_says() {
        let base = std::env::temp_dir().join(format!("car-watcher-refused-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("scratch");
        let fake = base.join("fake.exe");
        std::fs::write(&fake, b"not a program\n").expect("fake");
        let mut launcher = SystemLauncher {
            here: base.clone(),
            image: fake.clone(),
            project_root: base.to_string_lossy().into_owned(),
            plug: Arc::new(SharedPlug::new(counting)),
            events: Arc::new(Events::new()),
            state: Arc::new(Mutex::new(None)),
            maker: None,
            popup: crate::surface::new_popup(),
        };
        let program = fake.to_string_lossy().into_owned();
        let expected = car_control::host::os_error_text(&std::io::Error::from_raw_os_error(216));
        assert!(expected.starts_with("[WinError 216] "), "{expected}");
        assert!(!expected.ends_with('.'), "{expected}");
        let relaunched = launcher.relaunch(&[program.clone(), "run".to_owned()]);
        assert_eq!(relaunched, Err(expected.clone()));
        let started = launcher.start_child(&[program, "run".to_owned()]).err();
        assert_eq!(started, Some(expected));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// `edition.plug(paths)` is the same object every time after the first: the launcher's P13 question, each of
    /// App's Controls (`Control(self.paths, plug=self.plug)`) and the icon's control layer ask one plug, so a plug's
    /// state is seen by every Control. A fresh plug per Control would answer 1 each time.
    #[test]
    fn every_control_of_one_watcher_sees_the_one_plugs_state() {
        // REVIEW-std F3: App hands the real power port; refused before it is made (car-platform's cfg!(test) is its own).
        car_platform::powerdown::refuse_power_actions();
        let base =
            std::env::temp_dir().join(format!("car-watcher-sharedplug-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let home = base.join("home");
        std::fs::create_dir_all(&home).expect("scratch home");
        let home_text = home.to_string_lossy().into_owned();
        let project_root = base.join("app").to_string_lossy().into_owned();
        let paths = crate::app::paths(Some(&home_text), &project_root).expect("paths");
        let plug = Arc::new(SharedPlug::new(counting));
        let events = Arc::new(Events::new());
        let state = Arc::new(Mutex::new(Some(paths.state_dir.clone())));
        let mut launcher = SystemLauncher {
            here: home.clone(),
            image: PathBuf::new(),
            project_root: project_root.clone(),
            plug: Arc::clone(&plug),
            events: Arc::clone(&events),
            state: Arc::clone(&state),
            maker: None,
            popup: crate::surface::new_popup(),
        };
        let watcher = Watcher {
            events: Arc::clone(&events),
            state,
            home: Some(home_text.clone()),
            project_root: project_root.clone(),
            plug: Arc::clone(&plug),
            popup: crate::surface::new_popup(),
            thread: Mutex::new(None),
        };
        let made = plug.get(&paths);
        let app = App::new(Start {
            paths,
            project_root: project_root.clone(),
            codex_home: base.join("codex").to_string_lossy().into_owned(),
            plug: made,
            host: Arc::new(car_control::host::SystemHost::new(&project_root)),
            events,
            maker: Box::new(NotJoined),
            popup: crate::surface::new_popup(),
        });
        assert_eq!(launcher.supervise_held(&home), count(1));
        assert_eq!(app.control().plug().supervise_held(), count(2));
        assert_eq!(app.control().plug().supervise_held(), count(3));
        let icon = watcher.control().expect("the watcher's home");
        assert_eq!(icon.plug().supervise_held(), count(4));
        assert_eq!(launcher.supervise_held(&home), count(5));
        drop(app);
        let _ = std::fs::remove_dir_all(&base);
    }
    /// portfixc: with no profile (USERPROFILE and HOMEPATH unset) the launcher's `codex_home()` (watcher_launcher.py:
    /// `Path(value).expanduser()` / `os.environ.get("USERPROFILE") or str(Path.home())`) and the App's lock folder
    /// (`Path(os.environ.get("LOCALAPPDATA") or Path.home())`, read in `App.__init__`) raise RuntimeError as the reference
    /// does - not the empty profile's `.codex` and a lock folder named from nothing. Run in a child of this test binary whose
    /// environment is made here (no other test of the process sees a variable missing).
    #[test]
    fn without_a_profile_the_launchers_codex_home_and_the_apps_lock_folder_raise_runtime_error() {
        const CHILD: &str = "CAR_WATCHER_NO_HOME_CHILD";
        const THIS: &str = "api::tests::without_a_profile_the_launchers_codex_home_and_the_apps_lock_folder_raise_runtime_error";
        let runtime_error = |body: &mut dyn FnMut()| {
            let caught = car_machine::caught::catch(std::panic::AssertUnwindSafe(body));
            match caught {
                Ok(()) => false,
                Err(payload) => {
                    let found = car_machine::caught::raised(&*payload).expect("a Raised");
                    assert_eq!(
                        (found.class, found.message.as_str()),
                        ("RuntimeError", "Could not determine home directory.")
                    );
                    true
                }
            }
        };
        if let Ok(mode) = std::env::var(CHILD) {
            car_platform::powerdown::refuse_power_actions();
            let base =
                std::env::temp_dir().join(format!("car-watcher-nohome-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&base);
            let home = base.join("home");
            std::fs::create_dir_all(&home).expect("scratch home");
            let home_text = home.to_string_lossy().into_owned();
            let project_root = base.join("app").to_string_lossy().into_owned();
            let launcher = SystemLauncher {
                here: home.clone(),
                image: PathBuf::new(),
                project_root: project_root.clone(),
                plug: Arc::new(SharedPlug::new(counting)),
                events: Arc::new(Events::new()),
                state: Arc::new(Mutex::new(None)),
                maker: None,
                popup: crate::surface::new_popup(),
            };
            let raising = mode == "none";
            // The launcher's codex home: CODEX_HOME unset, set, and set to a `~` nobody can expand.
            assert_eq!(
                runtime_error(&mut || {
                    let _ = launcher.codex_home();
                }),
                raising,
                "no CODEX_HOME"
            );
            unsafe { std::env::set_var("CODEX_HOME", base.join("codex")) };
            assert!(
                !runtime_error(&mut || {
                    let _ = launcher.codex_home();
                }),
                "CODEX_HOME named"
            );
            unsafe { std::env::set_var("CODEX_HOME", "~nobody") };
            assert!(
                runtime_error(&mut || {
                    let _ = launcher.codex_home();
                }),
                "an unexpandable ~"
            );
            if !raising {
                unsafe { std::env::set_var("CODEX_HOME", base.join("codex")) };
                assert_eq!(launcher.codex_home(), base.join("codex"));
            }
            // The App's lock folder, with and without LOCALAPPDATA.
            let paths = crate::app::paths(Some(&home_text), &project_root).expect("paths");
            let plug = Arc::new(SharedPlug::new(counting));
            let make = || {
                let made = plug.get(&paths);
                let _app = App::new(Start {
                    paths: paths.clone(),
                    project_root: project_root.clone(),
                    codex_home: base.join("codex").to_string_lossy().into_owned(),
                    plug: made,
                    host: Arc::new(car_control::host::SystemHost::new(&project_root)),
                    events: Arc::new(Events::new()),
                    maker: Box::new(NotJoined),
                    popup: crate::surface::new_popup(),
                });
            };
            assert_eq!(
                runtime_error(&mut || make()),
                raising,
                "App::new with no LOCALAPPDATA"
            );
            unsafe { std::env::set_var("LOCALAPPDATA", base.join("local")) };
            assert!(!runtime_error(&mut || make()), "App::new with LOCALAPPDATA");
            let _ = std::fs::remove_dir_all(&base);
            return;
        }
        for (mode, strip) in [("none", true), ("profile", false)] {
            // This binary again, through car-platform's one starter (no `Command::new` outside spawn.rs), in an
            // environment made here: the profile variables gone, or only USERPROFILE given.
            let removed = [
                "USERPROFILE",
                "HOMEPATH",
                "HOMEDRIVE",
                "LOCALAPPDATA",
                "CODEX_HOME",
            ];
            let mut env: Vec<(std::ffi::OsString, std::ffi::OsString)> = std::env::vars_os()
                .filter(|(name, _)| !removed.iter().any(|gone| name.eq_ignore_ascii_case(gone)))
                .collect();
            env.push((CHILD.into(), mode.into()));
            env.push((car_platform::powerdown::NO_POWER_ACTION.into(), "1".into()));
            if !strip {
                env.push(("USERPROFILE".into(), std::env::temp_dir().into_os_string()));
            }
            let exe = std::env::current_exe().expect("this test binary");
            let spawn = car_platform::spawn::Spawn::new([
                exe.to_string_lossy().into_owned(),
                "--exact".to_owned(),
                THIS.to_owned(),
                "--test-threads=1".to_owned(),
                "--quiet".to_owned(),
            ])
            .with_env(env)
            .with_streams(
                car_platform::spawn::Stream::Null,
                car_platform::spawn::Stream::Piped,
                car_platform::spawn::Stream::Piped,
            );
            let done = car_platform::spawn::SystemStarter
                .start_listed(&spawn)
                .expect("the child starts")
                .wait_with_output()
                .expect("the child runs");
            assert!(
                done.status.success(),
                "{mode}: {} {}",
                String::from_utf8_lossy(&done.stdout),
                String::from_utf8_lossy(&done.stderr)
            );
        }
    }
}
