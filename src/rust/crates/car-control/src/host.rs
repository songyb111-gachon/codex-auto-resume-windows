//! What the control layer asks of the machine it runs on - the clock, Windows, the registry's policy keys, the Codex
//! home, the compatibility report - as one trait, so that the layer holds no Windows call of its own and a test can
//! stand in for any answer.
//!
//! [`SystemHost`] is the real one. The harness wraps it and pins what its golden installation pins: the watcher's
//! mutex, the Run key, the policy keys and the clock.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use car_machine::json::{Map, Str, Value};
use car_machine::lax::FaultKind;
use car_policy::settings::managed::Managed;
use car_policy::settings::os::Os;
use car_store::open::{AdapterError, Windows};

use crate::error::{ControlError, Failure};

/// A Diagnostics answer, including any refusal from its host.
pub type CheckResult = Result<Value, Raised>;

/// This sign-in and this start of Windows, for [`how_it_ended`](crate::status::how_it_ended).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Boot {
    pub sign_in: Option<String>,
    pub booted_at: Option<f64>,
}

/// What a call of the outside world failed with: the failure's name, what it said, and - where the call met a refusal
/// of this layer - that refusal, whole.
#[derive(Clone, Debug, PartialEq)]
pub struct Raised {
    pub class: String,
    pub message: String,
    refusal: Option<ControlError>,
}

/// A registry that would not take or give a start-up entry.
const STARTUP_ERROR: &str = "StartupError";

impl Raised {
    pub fn new(class: &str, message: impl Into<String>) -> Self {
        Self {
            class: class.to_owned(),
            message: message.into(),
            refusal: None,
        }
    }

    pub fn of(kind: FaultKind, message: impl Into<String>) -> Self {
        Self::new(kind.class(), message)
    }

    /// Start-up entries that could not be read or written, or a program they need that is not there.
    pub fn startup(message: impl Into<String>) -> Self {
        Self::new(STARTUP_ERROR, message)
    }

    pub fn is_startup(&self) -> bool {
        self.class == STARTUP_ERROR
    }

    /// What a host that cannot answer fails with, which every caller meets as it meets any other failure of that call.
    pub fn refused(what: &str) -> Self {
        Self::new(
            "NotImplementedError",
            format!("{what} is not wired into this host"),
        )
    }

    /// A refusal a call through the host let out, carried whole - its code and its sentence - so the bridge answers it
    /// as its own.
    pub fn control(error: &ControlError) -> Self {
        Self {
            refusal: Some(error.clone()),
            ..Self::of(
                FaultKind::Control,
                String::from_utf8_lossy(error.message.as_bytes()),
            )
        }
    }

    /// The refusal [`Self::control`] carried, or None for any other failure.
    pub fn as_control(&self) -> Option<ControlError> {
        self.refusal.clone()
    }

    /// The failure by its name alone. A refusal met here is not the caller's own, so it is none to answer with.
    pub(crate) fn into_failure(self) -> Failure {
        Failure::Other(self.class)
    }
}

/// A command handed on to the host is answered with the host's own refusal where it gave one, which says what to do.
impl From<Raised> for Failure {
    fn from(mut raised: Raised) -> Self {
        match raised.refusal.take() {
            Some(error) => Self::Control(error),
            None => raised.into_failure(),
        }
    }
}

/// The answer of a call this host does not make.
fn unwired<T>(what: &str) -> Result<T, Raised> {
    Err(Raised::refused(what))
}

/// The three named events the control layer signals: Retry now's look-now, Stop watcher's stop,
/// and the demo card of Show me what happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Wake,
    Stop,
    Demo,
}

impl Event {
    pub fn word(self) -> &'static str {
        match self {
            Event::Wake => "wake",
            Event::Stop => "stop",
            Event::Demo => "demo",
        }
    }
}

/// A process the control layer started.
pub trait Launched {
    fn pid(&self) -> u32;
    /// The exit code once it has ended, None while it runs.
    fn poll(&mut self) -> Option<i64>;
}

/// One waiting record judged by the watcher's own rules.
pub trait Judge {
    /// The outcome and its reason, over the record's row and those of every record of its conversation.
    fn judge(&mut self, row: &Map, kin: &[Map]) -> Result<(Value, Value), Raised>;
}

/// Random bytes from std alone: SipHash under std's OS-seeded keys over a counter and the clock. The
/// nonce and the bundle's alias key need only be unguessable to another process.
pub fn std_random(count: usize) -> Vec<u8> {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let mut out = Vec::with_capacity(count + 8);
    while out.len() < count {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u64(COUNTER.fetch_add(1, Ordering::SeqCst));
        if let Ok(since) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            hasher.write_u128(since.as_nanos());
        }
        out.extend_from_slice(&hasher.finish().to_le_bytes());
    }
    out.truncate(count);
    out
}

mod system;
pub use crate::error::os_error_text;
pub use system::{Held, PlatformOs, Probe, SystemHost};

/// The outside world, as the control layer asks it.
pub trait Host: Windows + Send + Sync {
    /// Seconds since the epoch.
    fn now(&self) -> f64;
    /// Between a cancel and the read of the record after it (`cancel_interruption`): the product does nothing here; a
    /// test host acts, to make the race in which the record is gone. `state_dir` is the folder of
    /// the state the cancel ran on.
    fn after_cancel(&self, _state_dir: &Path, _key: &str) {}
    /// A clock the stores this layer opens run at, where a caller pins it (the differential harness); None is
    /// the wall clock, as `Store(...)` has it.
    fn store_clock(&self) -> Option<f64> {
        None
    }
    /// The settings' questions about paths, asked of Windows.
    fn os(&self) -> Arc<dyn Os + Send + Sync>;
    /// The plugin manifest's version, as this process read it.
    fn version(&self) -> String;
    /// The Codex home of this process.
    fn codex_home(&self) -> String;
    /// The administrator's policy keys in force: none for a copy that is not installed.
    fn managed(&self) -> Managed;
    /// A variable of this process's environment.
    fn environ(&self, name: &str) -> Option<String>;
    /// The user's preferred UI languages, Windows' own.
    fn windows_languages(&self) -> Vec<String>;
    /// Whether the watcher runs; None where the probe was unavailable.
    fn watcher_running(&self, state_dir: &Path) -> Option<bool>;
    /// The Run value; None for none, and for a registry that could not be read.
    fn startup_value(&self) -> Option<String>;
    fn boot(&self) -> Boot;
    /// The private bytes the running watcher holds now, read from its process by the id and the start its
    /// heartbeat recorded - None where that process is not the watcher the heartbeat describes, or Windows refuses.
    /// A host that does not read the machine says nothing.
    fn watcher_memory(&self, _pid: u32, _started_at: f64) -> Option<u64> {
        None
    }
    /// The Compatibility card's view.
    fn compat_view(&self, state_dir: &Path, settings: &Map) -> Value;
    /// Who can read `path`: owner_only, shared or unknown.
    fn state_access(&self, path: &Path) -> String;
    /// The app a process was started by: its `state`, `family` and `app`.
    fn host_app(&self, pid: Option<u32>, started_by: Option<f64>) -> Value;
    /// The edition of the code this process runs.
    fn edition_name(&self) -> String;
    /// Whether the files this process was started from now say another version than it runs.
    fn superseded(&self) -> bool;
    /// Whether this copy runs from an installation, not a checkout.
    fn installed(&self) -> bool;
    /// The account's `CODEX_HOME` as Windows holds it for the programs it starts.
    fn account_codex_home(&self) -> Option<String>;
    /// Where the Codex app says it has run, as the list writes each (half of a surrogate pair kept).
    fn app_homes(&self) -> Vec<Str>;
    /// The zone a reset time is written in.
    fn local_clock(&self) -> Box<dyn car_policy::classify::clock::LocalClock>;
    /// Whether `path` is a link, the way the store and the settings ask it.
    fn is_symlink(&self, path: &Path) -> bool;
    /// The file's identity, which a replaced file does not keep. None where Windows will not say.
    fn file_id(&self, path: &Path) -> Option<u128>;
    /// The whole file, shared for reading and writing, never for delete: a file this holds cannot be deleted or renamed
    /// while it is read.
    fn read_file(&self, path: &Path) -> std::io::Result<Vec<u8>>;
    /// A file to read in pieces, shared as `read_file` shares it.
    fn open_file(&self, path: &Path) -> std::io::Result<File>;
    /// A new file, made exclusively: a name taken is refused.
    fn create_file(&self, path: &Path) -> std::io::Result<File>;
    /// `from` over `to`. A target another handle holds open, or a folder or a junction, is refused, whatever std's own
    /// rename would do.
    fn replace(&self, from: &Path, to: &Path) -> std::io::Result<()>;
    /// `from` to a name nothing has: an existing one, a dangling link included, is refused.
    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()>;
    /// A named mutex entered: a guard that holds it until dropped, or why it could not be had.
    fn lock(&self, name: &str, timeout: f64) -> Result<Box<dyn std::any::Any>, AdapterError>;

    // What acts, or asks more. Each has a default that refuses ([`unwired`]) or answers nothing, so a host that answers
    // only the quiet commands still builds; `SystemHost` answers each for real where the crate graph allows it.

    /// Seconds of a clock that never goes back.
    fn monotonic(&self) -> f64 {
        0.0
    }
    fn sleep(&self, seconds: f64) {
        let _ = seconds;
    }
    /// One of the watcher's events signalled: whether a watcher holds it.
    fn signal(&self, event: Event, state_dir: &Path) -> Result<bool, Raised> {
        let _ = (event, state_dir);
        unwired("signal")
    }
    /// The Run value, None for none, or [`Raised::startup`].
    fn startup_read(&self) -> Result<Option<String>, Raised> {
        Ok(self.startup_value())
    }
    /// Whether the Run value was written.
    fn startup_install(&self, command: &str) -> Result<bool, Raised> {
        let _ = command;
        unwired("startup.install")
    }
    /// Whether a Run value was removed.
    fn startup_uninstall(&self) -> Result<bool, Raised> {
        unwired("startup.uninstall")
    }
    /// The toast button's URL protocol command, or None.
    fn protocol_value(&self) -> Result<Option<String>, Raised> {
        unwired("startup.protocol_value")
    }
    /// Whether the notification identity is `home`'s; None where none is registered.
    fn notification_identity_owner(&self, home: &str) -> Result<Option<bool>, Raised> {
        let _ = home;
        unwired("startup.notification_identity_owner")
    }
    /// The windowless interpreter beside the one running, or [`Raised::startup`].
    fn python_launcher(&self) -> Result<PathBuf, Raised> {
        unwired("startup.python_launcher")
    }
    /// A program started with no stream and no handle of this process.
    fn launch(&self, argv: &[String], cwd: &Path, flags: u32) -> Result<Box<dyn Launched>, Raised> {
        let _ = (argv, cwd, flags);
        Err(Raised::of(
            FaultKind::Io,
            "no process is started by this host",
        ))
    }
    /// [`Host::launch`] with one variable of this process's environment left out - setup's start of the watcher,
    /// which never hands on the setup window's request for progress lines A host
    /// with no environment of its own launches as `launch` does.
    fn launch_without(
        &self,
        argv: &[String],
        cwd: &Path,
        flags: u32,
        removed: &str,
    ) -> Result<Box<dyn Launched>, Raised> {
        let _ = removed;
        self.launch(argv, cwd, flags)
    }
    /// Whether Windows lets this account do it here, and why not.
    fn power_available(&self, action: &str) -> Result<(bool, Option<String>), Raised> {
        let _ = action;
        unwired("powerdown.available")
    }
    /// Whether there is a network; None where Windows would not say.
    fn internet(&self) -> Result<Option<bool>, Raised> {
        unwired("network.internet")
    }
    /// Unguessable: `2 * count` lowercase hex digits.
    fn token_hex(&self, count: usize) -> String {
        car_machine::hash::hex(&std_random(count))
    }
    /// Unguessable bytes.
    fn token_bytes(&self, count: usize) -> Vec<u8> {
        std_random(count)
    }
    /// What Windows wrapped this process in.
    fn process_context(&self) -> Result<Value, Raised> {
        unwired("windows.process_context")
    }
    /// This process's id.
    fn pid(&self) -> u32 {
        std::process::id()
    }
    /// Whether `pid` still runs.
    fn process_there(&self, pid: u32) -> bool {
        let _ = pid;
        false
    }
    /// `10.0.<build>` as Windows reports it to this process, or None.
    fn windows_version(&self) -> Option<String> {
        None
    }
    /// The `windows`, `python` and `machine` a diagnostics bundle names.
    fn system(&self) -> Value {
        Value::Null
    }
    /// A fresh compatibility check.
    fn compat_live_view(
        &self,
        state_dir: &Path,
        codex_home: &str,
        explicit: &Value,
    ) -> Result<Value, Raised> {
        let _ = (state_dir, codex_home, explicit);
        unwired("compatio.live_view")
    }
    /// A compatibility document taken from a file: the import's codes.
    fn compat_import(
        &self,
        state_dir: &Path,
        target: &Str,
        origin: &Value,
    ) -> Result<Value, Raised> {
        let _ = (state_dir, target, origin);
        unwired("compatio.import_document")
    }
    /// The bootstrap's refresh of the compatibility data.
    fn compat_refresh(&self, home: &Path) -> Result<Value, Raised> {
        let _ = home;
        unwired("compatio.run_refresh")
    }
    /// Diagnostics' check, in the Interface language.
    fn checkup(&self, home: &Path) -> CheckResult {
        let _ = home;
        unwired("checkup.run")
    }
    /// The interactive check alone can return a target for a confirmation.
    fn window_checkup(&self, home: &Path) -> CheckResult {
        self.checkup(home)
    }
    /// The check as the diagnostics bundle runs it, under the bundle's alias
    /// key.
    fn checkup_for_bundle(&self, home: &Path, key: &[u8]) -> Result<Value, Raised> {
        let _ = (home, key);
        unwired("checkup.for_bundle")
    }
    /// The watcher's own rules for Rescan.
    fn rescan_judge(&self, home: &Path) -> Result<Box<dyn Judge>, Raised> {
        let _ = home;
        unwired("rescan.judge_for")
    }
    /// This writer's turn at codex-start.log - one byte locked past any end the
    /// file can have, within two seconds. A byte-range lock is a Windows call car-platform does not have yet, so the
    /// default (and `SystemHost`) answers no turn: the line is appended and the file is not cut.
    fn note_turn(&self, file: &File) -> bool {
        let _ = file;
        false
    }
    /// Windows' text size, a factor from 1 to 2.25.
    fn text_size(&self) -> Value {
        Value::Float(1.0)
    }
    /// The face of Windows' message font, or None where Windows cannot be asked.
    fn ui_face(&self) -> Option<String> {
        None
    }
    /// The characters of `text` the face has no glyph of its own for.
    fn face_lacks(&self, face: &str, text: &str) -> String {
        let _ = (face, text);
        String::new()
    }
}

/// A path as the control layer holds it.
pub fn path_of(text: &str) -> PathBuf {
    PathBuf::from(text)
}
