//! What the command line asks of the engine (seat coreport): `App.backend()` of the App a command builds
//! (`commands/base._app`), `compatio.engine_word(app.paths, version)` and the doctor's
//! `compatio.live_view(app.paths, app.codex_home, backend=backend, discovery={}, source=app.source())`, for car-bin's
//! `SystemOutside` (`status`, `doctor`).
//!
//! A command's App is fresh: it has seen no app serving from elsewhere, so discovery asks the app which engine it runs
//! only where none passes (`ask_app=False`, `ask_app_if_none=True`), as [`crate::join::maker`]'s `discover` asks it
//! for a watcher that has seen nothing yet. The backend found is kept for the rest of the process (`self._backend`),
//! and the doctor's live check reads its checks from that very backend, as the reference hands it on. The real-engine
//! guard is car-config's discovery's and car-codex's own (`CAR_NO_REAL_ENGINE`): this module adds no way around it.

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use car_codex::system::System;
use car_codex::transport::Backend as Codex;
use car_machine::json::Value;

/// `ENGINE_LOG_WORDS.get(word, ENGINE_LOG_CHECKS_ONLY)` (runtime/loop.py), the words App.backend() logs.
pub fn engine_log_words(word: Option<&str>) -> &'static str {
    match word {
        Some("verified") => {
            "is verified: its local checks pass, and the registry data in force verifies this build"
        }
        Some("structurally_compatible") => {
            "is compatible: its local checks pass (`codex queue` still offers --thread/--message), and the registry data in force does not verify this build"
        }
        Some("incompatible") => {
            "passes its local checks, but the registry data in force marks it incompatible; nothing is sent while that data is in force"
        }
        Some("checked") => {
            "is checked: its local checks pass, and the registry data in force records the maintainer's checks passing on this build; no real recovery has verified it yet"
        }
        _ => "passes its local checks (`codex queue` still offers --thread/--message)",
    }
}

/// The line App.backend() logs once discovery asked the app which server it runs.
pub const ASKED_THE_APP: &str = "the ChatGPT app was asked which Codex server it runs; where more than one official Codex engine passes the engine checks, the one it runs is the one driven";

/// The engine a command found: `backend.codex_exe` and `backend.engine_version` as `"%s"` writes them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub codex_exe: String,
    pub engine_version: String,
}

/// What `app.backend()` raised: the class and `str(exc)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub class: String,
    pub message: String,
}

/// The backend this process found (`self._backend` of its one App), for the doctor's live check.
static KEPT: Mutex<Option<Codex>> = Mutex::new(None);

fn kept() -> std::sync::MutexGuard<'static, Option<Codex>> {
    KEPT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `data/<file>` beside the package of the copy at `project_root` (`compat/files.BUNDLED`, `compat/reported.BUNDLED`).
fn data_file(project_root: &str, file: &str) -> String {
    Path::new(project_root)
        .join("src")
        .join("codex_auto_resume")
        .join("data")
        .join(file)
        .to_string_lossy()
        .into_owned()
}

fn product_version(project_root: &str) -> String {
    car_config::codex::version(project_root, &mut |_| {})
}

/// `compatio.engine_word(paths, version)`: None where it raised (`_engine_words`' `except Exception`).
pub fn engine_word(project_root: &str, state_dir: &Path, version: &str) -> Option<String> {
    let cache = state_dir.join("compat-cache.json");
    let word = car_codex::compat::cache::engine_word(
        &data_file(project_root, "codex_compat.json"),
        &cache.to_string_lossy(),
        &Value::from(version),
        &product_version(project_root),
        crate::clock::wall(),
    );
    Some(word.to_owned())
}

/// `app.backend()` of a fresh App: the engine, with the lines it logged (in order) - or what it raised. `codex_exe` is
/// the App's override (the argument, else the `codex_exe` setting); a named engine is never second-guessed.
pub fn backend(
    project_root: &str,
    state_dir: &Path,
    codex_exe: Option<&str>,
    codex_home: &str,
) -> (Result<Found, Refusal>, Vec<String>) {
    let mut logged = Vec::new();
    let system: Arc<dyn System> = Arc::new(car_codex::system::Platform::new());
    let version = product_version(project_root);
    let compatible = |path: &str| -> Result<(), String> {
        let mut probe = Codex::new(Arc::clone(&system), codex_home, path, false, &version);
        probe.compatible().map_err(|error| error.message())
    };
    let asked = std::cell::Cell::new(false);
    let running = || {
        asked.set(true);
        car_codex::pairing::app_engines(system.as_ref()).ok()
    };
    let env = |name: &str| std::env::var(name).ok();
    let config = car_config::Os::here(false, Arc::new(crate::app::Probe));
    let chosen = car_config::codex::discover_codex_exe(
        codex_exe,
        &compatible,
        Some(&running),
        false,
        true,
        &env,
        &config,
    );
    let exe = match chosen {
        Ok(exe) => exe,
        Err(car_config::codex::DiscoverError::Config(error)) => {
            return (Err(refusal("ConfigError", error.0)), logged);
        }
        Err(car_config::codex::DiscoverError::Check(message)) => {
            return (Err(refusal("AdapterError", message)), logged);
        }
    };
    if asked.get() {
        logged.push(ASKED_THE_APP.to_owned());
    }
    let mut found = Codex::new(Arc::clone(&system), codex_home, &exe, false, &version);
    found.named_engine = codex_exe.is_some_and(|named| !named.is_empty())
        || env(car_config::paths::ENV_CODEX_EXE).is_some_and(|named| !named.is_empty());
    if let Err(error) = found.compatible() {
        return (Err(refusal(error.class(), error.message())), logged);
    }
    let engine_version = found
        .engine_version
        .clone()
        .unwrap_or_else(|| "None".to_owned());
    let word = engine_word(project_root, state_dir, &engine_version);
    logged.push(format!(
        "engine {engine_version} {}. Delivery is still proven per interruption before anything is marked resumed.",
        engine_log_words(word.as_deref())
    ));
    let answer = Found {
        codex_exe: found.codex_exe.clone(),
        engine_version,
    };
    *kept() = Some(found);
    (Ok(answer), logged)
}

fn refusal(class: &str, message: impl Into<String>) -> Refusal {
    Refusal {
        class: class.to_owned(),
        message: message.into(),
    }
}

/// The doctor's `compatio.live_view(app.paths, app.codex_home, backend=backend, discovery={}, source=app.source())`
/// over the backend [`backend`] kept: the view, or the class of what it raised.
pub fn doctor_live_view(
    project_root: &str,
    state_dir: &Path,
    codex_home: &str,
    codex_exe: &str,
) -> Result<Value, String> {
    let mut held = kept();
    let backend = held
        .as_mut()
        .filter(|found| found.codex_exe == codex_exe)
        .ok_or_else(|| "AttributeError".to_owned())?;
    let system = Arc::clone(&backend.system);
    car_codex::compat::views::live_view(
        &registry(project_root, state_dir, system),
        codex_home,
        Some(backend),
        Some(Vec::new()),
        None,
        crate::clock::wall(),
    )
    .map_err(|error| error.class().to_owned())
}

fn registry(
    project_root: &str,
    state_dir: &Path,
    system: Arc<dyn System>,
) -> car_codex::compat::views::Registry {
    car_codex::compat::views::Registry {
        system,
        config: car_config::Os::here(false, Arc::new(crate::app::Probe)),
        bundled: data_file(project_root, "codex_compat.json"),
        reported: data_file(project_root, "reported.json"),
        cache_file: state_dir
            .join("compat-cache.json")
            .to_string_lossy()
            .into_owned(),
        report_file: state_dir
            .join("compatibility.json")
            .to_string_lossy()
            .into_owned(),
        version: product_version(project_root),
    }
}

/// `app.run(once=..., poll=...)` of the App `run` builds (`commands/watcher.cmd_run`): the watch loop in this process,
/// in the foreground, over the engine joined as the host joins it ([`crate::join::Joined`]), with the edition's plug
/// of the home and the command line's `--codex-exe` and `--codex-home`. No icon: nothing draws one here.
#[allow(clippy::too_many_arguments)]
pub fn run(
    paths: car_config::Paths,
    project_root: &str,
    codex_home: &str,
    codex_exe: Option<&str>,
    plug: Arc<car_policy::plug::Guarded>,
    host: Arc<dyn car_control::host::Host>,
    once: bool,
    poll: Option<i64>,
) -> i32 {
    let mut app = crate::app::App::with_codex_exe(
        crate::app::Start {
            paths,
            project_root: project_root.to_owned(),
            codex_home: codex_home.to_owned(),
            plug,
            host,
            events: Arc::new(crate::events::Events::new()),
            maker: Box::new(crate::join::Joined::new()),
            popup: crate::surface::new_popup(),
        },
        codex_exe.map(str::to_owned),
    );
    let mut state = crate::watchloop::Loop::new();
    crate::watchloop::run(&mut app, &mut state, once, poll)
}
