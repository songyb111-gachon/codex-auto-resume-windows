//! The launcher's live world: the watcher's child started detached, waited on and stopped, as the host asks.

use super::*;

/// The real launcher world: this process, its folder, the edition's plug, car-platform's one starter.
pub(super) struct SystemLauncher {
    pub(super) child: Option<(u32, f64)>,
    pub(super) here: PathBuf,
    pub(super) image: PathBuf,
    pub(super) project_root: String,
    pub(super) plug: Arc<SharedPlug>,
    pub(super) events: Arc<Events>,
    pub(super) state: Arc<Mutex<Option<String>>>,
    pub(super) maker: Option<Box<dyn FnOnce() -> Box<dyn EngineMaker> + Send>>,
    pub(super) popup: crate::surface::Popup,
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

pub(super) fn home_paths(home: &Path, project_root: &str) -> Option<car_config::Paths> {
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
    /// Ended early by the host's stop: the launcher then starts no watcher.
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
            .supervision_question(facts.into())
        {
            car_policy::plug::Answer::Is(word) => Some(
                car_policy::plug::Alternative::from(word)
                    .as_str()
                    .to_owned(),
            ),
            car_policy::plug::Answer::Defer => None,
        }
    }
    fn plug_is_null(&mut self, home: &Path) -> bool {
        self.plug.for_home(home, &self.project_root).is_null()
    }
    fn supervise_held(&mut self, home: &Path) -> Option<Str> {
        self.plug
            .for_home(home, &self.project_root)
            .read_supervise_held()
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
        end_mark(status, self.child.take())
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
    fn prepare_stop(&mut self, home: &Path) -> Option<car_platform::sync::StopEvent> {
        let paths = home_paths(home, &self.project_root)?;
        if App::watcher_running(&paths.state_dir) != Some(false) {
            return None;
        }
        let mut stop = car_platform::sync::StopEvent::new(&paths.state_dir).ok()?;
        stop.enter().ok()?;
        // Publish before spawning. A concurrent stop either sees this slot or
        // prevents the spawn at the launcher's following stop check.
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = Some(paths.state_dir);
        Some(stop)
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
        let before = crate::clock::wall();
        car_platform::spawn::SystemStarter
            .start_detached(&spawn, cfg!(test))
            .map(|child| {
                self.child = Some((child.id(), before));
                Box::new(Process(child)) as Box<dyn Child>
            })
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

/// `"%s" % exc` of the OSError `subprocess.Popen` raises (the launcher's "could not start ...: %s"):
/// `[WinError N] <Windows' message>`, never the Display of [`car_platform::spawn::SpawnError`].
fn python_os_error(error: &car_platform::spawn::SpawnError) -> String {
    match error {
        car_platform::spawn::SpawnError::Os(error) => car_control::host::os_error_text(error),
        other => other.to_string(),
    }
}

/// One line in the log of the watcher at `paths`.
pub(super) fn log_line(paths: &car_config::Paths, line: &str) {
    if paths.ensure().is_err() {
        return;
    }
    let log = car_config::logbook::Logbook::open(&paths.log_file, "", &[])
        .with_rename(car_platform::files::rename);
    log.info(line, &crate::clock::LogClock::here());
}

/// The card stack's `_complete(notice, False)` for each notice it never took, each through its `_quietly`
/// (`ui/card/stack.py:259`): a panic costs that notice alone and is the line the reference wrote for it.
pub(super) fn complete_untaken<T>(
    waiting: Vec<T>,
    complete: impl Fn(&T) -> bool,
    log: impl Fn(&str),
) {
    for notice in waiting {
        if let Err(failed) = crate::fail::guarded(|| Ok(complete(&notice))) {
            crate::fail::quietly(|| {
                log(&format!(
                    "notification card callback failed ({})",
                    failed.class()
                ))
            });
        }
    }
}

fn end_mark(status: Option<car_store::Row>, child: Option<(u32, f64)>) -> Option<bool> {
    let row = car_machine::domain::record::Record::from_row(status?);
    let ours = child.is_none_or(|(pid, before)| {
        let started = matches!(row.field("started_at"), Value::Float(at)
            if at.is_finite() && *at >= before && *at <= crate::clock::wall());
        started && crate::join::int(row.field("pid")) == Some(i64::from(pid))
    });
    if !ours {
        return None;
    }
    match crate::join::text(row.field("end_mark")) {
        Some("clean" | "memory_guard") => Some(true),
        Some("running") => Some(false),
        _ => None,
    }
}

#[test]
fn end_marks_belong_to_one_start() {
    for mark in ["clean", "memory_guard", "running"] {
        let mut row = car_machine::json::Map::new();
        row.insert("pid".into(), 42.into());
        row.insert("started_at".into(), Value::Float(100.));
        row.insert("end_mark".into(), mark.into());
        let judge = |pid, at| end_mark(Some(row.clone()), Some((pid, at)));
        assert_eq!(judge(42, 99.), Some(mark != "running"));
        assert_eq!(judge(43, 99.), None);
        assert_eq!(judge(42, 101.), None);
    }
}
