//! The seams: every call the surfaces' decisions make outside this crate, as a trait the caller hands in.
//!
//! Two kinds. What draws or raises something on the real desktop - the card's window and its text measure, the
//! wake of the icon's thread, the presence probes, a native toast, explorer.exe - is never done here: the C#
//! watcher host (D1) or car-platform implements it ([`CardHost`], [`Presence`], [`ToastSink`], [`Launch`]). And what
//! the reference's surfaces ask the control layer and the store - the card's buttons, the popup's reads and actions,
//! the icon's snapshot, the stored settings - is a trait car-control and car-watcher implement ([`CardControl`],
//! [`PopupControl`], [`TrayStore`], [`StoredSettings`], [`TraySurface`]). docs/rust/GROUNDWORK.md (seat S6.0) names each
//! with the Python it stands for.

use std::path::Path;

use car_machine::json::{Map, Value};
use car_machine::pyval::Py;
use car_platform::spawn::{Spawn, SpawnError, SystemStarter};
pub use car_platform::toast::ToastSink;

use car_machine::lax::FaultKind;

/// Keep unrecognized external classes verbatim. Common failures need no allocation.
#[derive(Clone, Debug, PartialEq)]
pub enum FailureClass {
    Known(FaultKind),
    External(String),
}
impl FailureClass {
    pub fn as_str(&self) -> &str {
        match self {
            Self::Known(kind) => kind.class(),
            Self::External(name) => name,
        }
    }
}
impl std::ops::Deref for FailureClass {
    type Target = str;
    fn deref(&self) -> &str {
        self.as_str()
    }
}
impl std::fmt::Display for FailureClass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A control refusal can carry a code of any stored kind.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceError {
    pub class: FailureClass,
    pub code: Value,
}
pub use SurfaceError as Raised;

impl SurfaceError {
    pub fn new(class: &str) -> Self {
        Self::coded(class, Value::Null)
    }
    pub fn coded(class: &str, code: Value) -> Self {
        let class = match FaultKind::from_class(class) {
            Some(kind) => FailureClass::Known(kind),
            None => FailureClass::External(class.into()),
        };
        Self { class, code }
    }
}
impl From<FaultKind> for SurfaceError {
    fn from(kind: FaultKind) -> Self {
        Self {
            class: FailureClass::Known(kind),
            code: Value::Null,
        }
    }
}
/// Keep a refusal carried by a panic, including its code.
pub fn caught<T>(body: impl FnOnce() -> Result<T, SurfaceError>) -> Result<T, SurfaceError> {
    car_machine::caught::caught(body, |payload| {
        match payload.downcast_ref::<SurfaceError>() {
            Some(raised) => raised.clone(),
            None => SurfaceError::new(&car_machine::caught::class_of(&*payload)),
        }
    })
}

// ------------------------------------------------------------------ the desktop: C# host and car-platform
/// The card's host on the icon's thread, which the C# watcher host is (D1; PLAN 1.5 "the surface port"): it draws the
/// card `notice_card::layout` lays out, measuring its text with its own renderer, and it is woken to take what the
/// inbox holds. `notice_window.py` and `ui/card/*` are its Python.
pub trait CardHost {
    /// `wake()`: post the one message that makes the host call `Inbox::take` on its own thread. False when it
    /// could not be posted.
    fn wake(&self) -> bool;
    /// The renderer's `measure(role, text, width, wrap)`: (width, height) in device pixels.
    fn measure(&self, role: &str, text: &str, width: i64, wrap: bool) -> (i64, i64);
}

/// What Windows says about showing a card now (`notice_presence`'s probes), which car-platform asks (D3): each answer
/// one of the closed values `notice_presence` lists, or `Value::Null` for "cannot tell".
pub trait Presence {
    /// `snapshot(aumid)`: the six answers `card_allowed` reads, keyed by its argument names.
    fn snapshot(&self, aumid: &str) -> Map;
    /// `battery_saver()`.
    fn battery_saver(&self) -> bool;
    /// `message_duration_ms()`.
    fn message_duration_ms(&self) -> Option<i64>;
}

/// Starting a program without waiting for it (explorer.exe, `open_in_codex`).
pub trait Launch {
    /// `os.path.isfile(path)` (`Path.is_file`).
    fn is_file(&self, path: &Path) -> bool;
    /// `subprocess.Popen(argv, close_fds=True, creationflags=CREATE_NO_WINDOW)`; the error is the class it raises.
    fn start(&self, spawn: &Spawn) -> Py<()>;
}

/// Windows itself.
pub struct SystemLaunch;

impl Launch for SystemLaunch {
    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn start(&self, spawn: &Spawn) -> Py<()> {
        // `launch`: a program a person sees, refused and recorded under the Rust lane's CAR_NO_REAL_LAUNCH.
        SystemStarter
            .launch(spawn)
            .map(|_| ())
            .map_err(|error| launch_error(&error))
    }
}

/// The class of the exception `subprocess.Popen` raises for what car-platform's starter answered.
pub fn launch_error(error: &SpawnError) -> &'static str {
    match error {
        SpawnError::Os(_) => FaultKind::Io.class(),
        SpawnError::Timeout => "TimeoutExpired",
    }
}

// ------------------------------------------------------------------ the control layer and the store
/// What a card's button asks the control layer (`notifier.activate`): car-control's `Control`.
pub trait CardControl {
    /// `control.cancel_interruption(interruption_id, actor="toast")`.
    fn cancel_interruption(
        &self,
        interruption_id: &str,
        actor: &str,
    ) -> Result<Value, SurfaceError>;
    /// `control.stop_power_countdown(nonce, actor="toast")`.
    fn stop_power_countdown(&self, nonce: &str, actor: &str) -> Result<Value, SurfaceError>;
}

/// The control calls the popup may make (`model.CONTROL_CALLS`): car-control's `Control`, in process.
pub trait PopupControl {
    fn list_pending(&self, source: Option<&Value>) -> Result<Value, SurfaceError>;
    fn get_status(&self) -> Result<Value, SurfaceError>;
    fn set_enabled(&self, enabled: bool) -> Result<Value, SurfaceError>;
    fn set_interruption_recovery(
        &self,
        interruption_id: &Value,
        thread_id: &Value,
        enabled: bool,
    ) -> Result<Value, SurfaceError>;
    fn postpone(
        &self,
        interruption_id: &Value,
        thread_id: &Value,
        preset: &Value,
    ) -> Result<Value, SurfaceError>;
    fn unpostpone(&self, interruption_id: &Value, thread_id: &Value)
    -> Result<Value, SurfaceError>;
    fn release_hold(
        &self,
        interruption_id: &Value,
        thread_id: &Value,
    ) -> Result<Value, SurfaceError>;
    fn set_thread_tier(
        &self,
        thread_id: &Value,
        tier: &Value,
        interruption_id: &Value,
    ) -> Result<Value, SurfaceError>;
    fn set_project_rule(
        &self,
        interruption_id: &Value,
        thread_id: &Value,
        always: bool,
        source: Option<&Value>,
    ) -> Result<Value, SurfaceError>;
    fn set_once_words(
        &self,
        interruption_id: &Value,
        thread_id: &Value,
        words: &Value,
    ) -> Result<Value, SurfaceError>;
}

/// The store the icon's snapshot is read from (`tray.snapshot_from`): car-store's `Store`.
pub trait TrayStore {
    fn pending(&self) -> Py<Vec<Value>>;
    fn disabled_threads(&self) -> Py<Vec<Value>>;
    fn settings(&self) -> Py<Value>;
    fn failure_marks(&self) -> Py<Value>;
}

/// The stored settings the icon reads for itself (`StoredMixin`): the control layer's `get_settings` and
/// `settings_path`, either of which a control layer may lack, and the file's stamp.
pub trait StoredSettings {
    /// Whether the control layer has `get_settings` (`getattr(control, "get_settings", None) is not None`).
    fn has_get_settings(&self) -> bool;
    /// `control.get_settings()`, called only where it has one.
    fn get_settings(&self) -> Result<Value, SurfaceError>;
    /// `control.settings_path()`, None where it has no such call.
    fn settings_path(&self) -> Option<Result<Value, SurfaceError>>;
    /// `os.stat(path)`: (st_mtime_ns, st_size), or Err for an OSError.
    fn stat(&self, path: &Value) -> Result<(i128, u64), SurfaceError>;
}

/// What the icon does with what it read (`StoredMixin`'s other half): the C# host's popup and menu take the words,
/// the theme and Reduce motion; the watcher's log takes the line.
pub trait TraySurface {
    /// `tray_popup.adopt_settings(values)`.
    fn adopt_settings(&self, values: &Map) -> Result<(), SurfaceError>;
    /// `self.strings`.
    fn strings(&self) -> Map;
    /// `self.set_strings(strings)`.
    fn set_strings(&self, strings: Map);
    /// `tray_popup.set_reduce_motion(value)`.
    fn set_reduce_motion(&self, value: &Value);
    /// `self.log(line)`.
    fn log(&self, line: &str);
}
