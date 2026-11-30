//! In a Rust installation the watcher is its host, `app\bin\CodexAutoResume.exe --home <home> run`: the Dashboard's
//! Start watcher (and the MCP tool) and the start with Codex start it, and the Dashboard's Start at sign-in writes the
//! value `setup` writes (seat instfix, review install2 B2 and S2). Where neither the host nor a Python watcher is
//! there, the reference's refusals stand, in its order.
//!
//! A host over a scratch folder: launches are recorded (and end at once, as a watcher that exits does), the sign-in
//! value is written to car-platform's registry stand-in by the real writer, and nothing of this machine's installation,
//! Codex home or registry is asked.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use car_control::Control;
use car_control::host::{Boot, Host, Launched, Probe, Raised, SystemHost};
use car_machine::json::{Map, Value};
use car_platform::registry::FakeRegistry;
use car_policy::plug::Guarded;
use car_policy::settings::managed::Managed;
use car_policy::settings::os::Os;
use car_store::open::{AdapterError, Windows};

struct Scratch {
    inner: SystemHost,
    codex: String,
    launched: Mutex<Vec<(Vec<String>, PathBuf, u32)>>,
    registry: Mutex<FakeRegistry>,
}

struct Ended;

impl Launched for Ended {
    fn pid(&self) -> u32 {
        4242
    }
    fn poll(&mut self) -> Option<i64> {
        Some(0)
    }
}

impl Windows for Scratch {
    fn install_in_progress(&self) -> Option<bool> {
        Some(false)
    }
    fn watcher_mutex(&self, state_dir: &Path) -> Result<Box<dyn std::any::Any>, AdapterError> {
        self.inner.watcher_mutex(state_dir)
    }
    fn links(&self) -> Arc<dyn car_store::session::Links> {
        self.inner.links()
    }
}

impl Host for Scratch {
    fn now(&self) -> f64 {
        1_790_000_000.0
    }
    fn os(&self) -> Arc<dyn Os + Send + Sync> {
        self.inner.os()
    }
    fn version(&self) -> String {
        "0.6.27-alpha".into()
    }
    fn codex_home(&self) -> String {
        self.codex.clone()
    }
    fn local_clock(&self) -> Box<dyn car_policy::classify::clock::LocalClock> {
        Box::new(car_control::localclock::UtcClock)
    }
    fn managed(&self) -> Managed {
        Managed::default()
    }
    fn environ(&self, _name: &str) -> Option<String> {
        None
    }
    fn windows_languages(&self) -> Vec<String> {
        Vec::new()
    }
    fn watcher_running(&self, _state_dir: &Path) -> Option<bool> {
        Some(false)
    }
    fn startup_value(&self) -> Option<String> {
        self.startup_read().ok().flatten()
    }
    fn boot(&self) -> Boot {
        Boot::default()
    }
    fn compat_view(&self, _state_dir: &Path, _settings: &Map) -> Value {
        Value::Null
    }
    fn state_access(&self, _path: &Path) -> String {
        "owner_only".into()
    }
    fn host_app(&self, _pid: Option<u32>, _started_by: Option<f64>) -> Value {
        Value::Null
    }
    fn edition_name(&self) -> String {
        "standard".into()
    }
    fn superseded(&self) -> bool {
        false
    }
    fn installed(&self) -> bool {
        true
    }
    fn account_codex_home(&self) -> Option<String> {
        None
    }
    fn app_homes(&self) -> Vec<String> {
        Vec::new()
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
    fn startup_read(&self) -> Result<Option<String>, Raised> {
        car_platform::startup::current_value(&*self.registry.lock().unwrap())
            .map_err(|error| Raised::new("StartupError", error.0))
    }
    fn startup_install(&self, command: &str) -> Result<bool, Raised> {
        car_platform::startup::install(&*self.registry.lock().unwrap(), command)
            .map_err(|error| Raised::new("StartupError", error.0))
    }
    fn startup_uninstall(&self) -> Result<bool, Raised> {
        car_platform::startup::uninstall(&*self.registry.lock().unwrap())
            .map_err(|error| Raised::new("StartupError", error.0))
    }
    fn python_launcher(&self) -> Result<PathBuf, Raised> {
        // The core's own answer: no pythonw.exe beside it.
        self.inner.python_launcher()
    }
    fn launch(&self, argv: &[String], cwd: &Path, flags: u32) -> Result<Box<dyn Launched>, Raised> {
        self.launched
            .lock()
            .unwrap()
            .push((argv.to_vec(), cwd.to_path_buf(), flags));
        Ok(Box::new(Ended))
    }
}

struct Made {
    folder: PathBuf,
    home: PathBuf,
    host: Arc<Scratch>,
    control: Control,
}

impl Drop for Made {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// A scratch installation: `rust` lays the host at app\bin; `launcher` leaves a Python version's watcher-launcher.py.
fn made(name: &str, rust: bool, launcher: bool) -> Made {
    let folder =
        std::env::temp_dir().join(format!("car-v0627-instfix-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let home = folder.join("home");
    std::fs::create_dir_all(home.join("config")).unwrap();
    std::fs::create_dir_all(folder.join("codex")).unwrap();
    if rust {
        std::fs::create_dir_all(home.join("app").join("bin")).unwrap();
        std::fs::write(
            home.join("app").join("bin").join("CodexAutoResume.exe"),
            b"host",
        )
        .unwrap();
    }
    if launcher {
        std::fs::write(home.join("watcher-launcher.py"), b"# left by v0.6.26\n").unwrap();
    }
    let text = home.to_string_lossy().into_owned();
    let no_env = |_: &str| None;
    let os = car_config::Os::here(false, Arc::new(Probe));
    let paths = car_config::Paths::new(Some(&text), &text, &no_env, os).expect("scratch paths");
    let host = Arc::new(Scratch {
        inner: SystemHost::new(&text),
        codex: folder.join("codex").to_string_lossy().into_owned(),
        launched: Mutex::new(Vec::new()),
        registry: Mutex::new(FakeRegistry::new()),
    });
    let control = Control::new(paths, host.clone(), Arc::new(Guarded::null()));
    Made {
        folder,
        home,
        host,
        control,
    }
}

/// The host's start as v0.6.26 makes its watcher's: from the resolved home (`Path(home).resolve()`, the control's
/// paths), not the folder as the test spelled it - a runner's TEMP is an 8.3 name (`RUNNER~1`).
fn the_host_start(made: &Made) -> Vec<String> {
    let home = made.control.paths.home.clone();
    vec![
        Path::new(&home)
            .join("app")
            .join("bin")
            .join("CodexAutoResume.exe")
            .to_string_lossy()
            .into_owned(),
        "--home".into(),
        home,
        "run".into(),
    ]
}

fn json(value: &Value) -> String {
    car_machine::json::to_string(value, &car_machine::json::Options::wire()).unwrap()
}

#[test]
fn start_watcher_starts_the_host_of_a_rust_installation() {
    for launcher in [false, true] {
        let made = made(&format!("start-{launcher}"), true, launcher);
        let answer = made.control.start_watcher().expect("started");
        // What v0.6.26 answers for a watcher that ended before it took the mutex.
        assert_eq!(
            json(&answer),
            "{\"confirmed\": false, \"state\": \"exited\", \"reason\": \"exited\", \"started\": true}"
        );
        let launched = made.host.launched.lock().unwrap().clone();
        assert_eq!(launched.len(), 1, "one start");
        assert_eq!(launched[0].0, the_host_start(&made));
        // v0.6.26's Popen(cwd=str(self.paths.home)): the resolved home.
        assert_eq!(launched[0].1, PathBuf::from(&made.control.paths.home));
        assert_eq!(launched[0].2, car_control::lifecycle::DETACHED);
    }
}

#[test]
fn the_start_with_codex_starts_the_host_of_a_rust_installation() {
    let made = made("codex", true, false);
    let started = made
        .control
        .launch_watcher(car_platform::spawn::CREATE_BREAKAWAY_FROM_JOB, true)
        .expect("not refused")
        .expect("started");
    assert_eq!(started.pid(), 4242);
    let launched = made.host.launched.lock().unwrap().clone();
    assert_eq!(launched[0].0, the_host_start(&made));
    assert_eq!(
        launched[0].2,
        car_control::lifecycle::DETACHED | car_platform::spawn::CREATE_BREAKAWAY_FROM_JOB
    );
}

#[test]
fn start_at_sign_in_writes_the_value_setup_writes() {
    for launcher in [false, true] {
        let made = made(&format!("sign-in-{launcher}"), true, launcher);
        assert!(!made.control.startup_enabled());
        assert!(made.control.set_startup_enabled(true).expect("written"));
        let home = made.control.paths.home.clone();
        let value = car_platform::startup::current_value(&*made.host.registry.lock().unwrap())
            .unwrap()
            .expect("a Run value");
        // startup.command_line's `Path(...).resolve()`: the resolved home's host, as the --home after it.
        let host = Path::new(&home)
            .join("app")
            .join("bin")
            .join("CodexAutoResume.exe");
        assert_eq!(
            value,
            format!("\"{}\" \"--home\" \"{home}\" \"run\"", host.display())
        );
        assert_eq!(value, car_platform::startup::host_command(&home));
        // Off removes this installation's own value, as the reference does.
        assert!(!made.control.set_startup_enabled(false).expect("removed"));
        assert_eq!(
            car_platform::startup::current_value(&*made.host.registry.lock().unwrap()).unwrap(),
            None
        );
    }
}

#[test]
fn with_no_watcher_at_all_the_refusals_are_the_references() {
    let made = made("none", false, false);
    let refused = made.control.start_watcher().unwrap_err();
    assert_eq!(
        refused,
        car_control::error::Failure::Control(car_control::error::ControlError::new(
            "the watcher is not installed here",
            "not_installed"
        ))
    );
    assert!(made.control.launch_watcher(0, true).is_err());
    assert!(made.host.launched.lock().unwrap().is_empty());
    // A Python version's launcher with no host and no pythonw.exe beside the core: python_launcher's sentence.
    let made = self::made("launcher-only", false, true);
    let refused = format!("{:?}", made.control.start_watcher().unwrap_err());
    assert!(refused.contains("no pythonw.exe beside"), "{refused}");
    assert!(refused.contains("not_installed"), "{refused}");
    assert!(made.host.launched.lock().unwrap().is_empty());
}
