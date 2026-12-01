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

/// The backend this process found (`self._backend` of its one App), for the doctor's live check and the app's
/// pairing, with its file's stamp (`self._backend_stamp`).
static KEPT: Mutex<Option<(Codex, Stamp)>> = Mutex::new(None);

fn kept() -> std::sync::MutexGuard<'static, Option<(Codex, Stamp)>> {
    KEPT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `_file_stamp(path)`: (size, write time in ns), or None when nothing stands there.
type Stamp = Option<(u64, u128)>;

fn file_stamp(path: &str) -> Stamp {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some((meta.len(), modified))
}

/// `os.path.normcase`.
fn normcase(path: &str) -> String {
    path.replace('/', "\\").to_lowercase()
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
    plug: &car_policy::plug::Guarded,
) -> (Result<Found, Refusal>, Vec<String>) {
    let mut logged = Vec::new();
    let found = discover(
        project_root,
        state_dir,
        codex_exe,
        codex_home,
        plug,
        false,
        &mut logged,
    );
    (found, logged)
}

/// `App.backend()` with `ask_app=bool(self._elsewhere_seen)`: the lines it logs pushed onto `logged`.
fn discover(
    project_root: &str,
    state_dir: &Path,
    codex_exe: Option<&str>,
    codex_home: &str,
    plug: &car_policy::plug::Guarded,
    ask_app: bool,
    logged: &mut Vec<String>,
) -> Result<Found, Refusal> {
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
        ask_app,
        true,
        &env,
        &config,
    );
    let exe = match chosen {
        Ok(exe) => exe,
        Err(car_config::codex::DiscoverError::Config(error)) => {
            return Err(refusal("ConfigError", error.0));
        }
        Err(car_config::codex::DiscoverError::Check(message)) => {
            return Err(refusal("AdapterError", message));
        }
    };
    if asked.get() {
        logged.push(ASKED_THE_APP.to_owned());
    }
    let mut found = Codex::new(Arc::clone(&system), codex_home, &exe, false, &version);
    found.named_engine = codex_exe.is_some_and(|named| !named.is_empty())
        || env(car_config::paths::ENV_CODEX_EXE).is_some_and(|named| !named.is_empty());
    if let Err(error) = found.compatible() {
        return Err(refusal(error.class(), error.message()));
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
    // v0.6.11: the edition's plug is told the Codex found here; NULL is told nothing.
    plug.codex(&found.codex_exe, &found.codex_home);
    let stamp = file_stamp(&found.codex_exe);
    *kept() = Some((found, stamp));
    Ok(answer)
}

/// What `_app_paired(app, backend)` answers (`commands/status.py`): the app's identity as the pairing found it (None
/// where none), the backend whose look that was, and that backend's `app_look` ("matched", "unmatched", "closed", or
/// None where the look was never taken).
#[derive(Clone, Debug, PartialEq)]
pub struct Pairing {
    pub identity: Option<Value>,
    pub looked: Found,
    pub app_look: Option<&'static str>,
}

/// The three things `_app_paired` asks, each stood in for by a test.
pub trait PairingSteps {
    /// `backend.app_identity()` of the backend kept now: (identity, the backend, its `app_look`).
    fn identity(&mut self) -> (Option<Value>, Found, Option<&'static str>);
    /// `app.engine_moved()`.
    fn moved(&mut self) -> bool;
    /// `app.backend()` again: Err where it raised ConfigError or AdapterError.
    fn again(&mut self) -> Result<(), Refusal>;
}

/// `_app_paired(app, backend)` (v0.6.24 final): the pairing of the backend found; where the app runs no server of it
/// and the engine moved (the file replaced, or the app serving from another official engine), the same look again on
/// the engine discovery finds now.
pub fn pairing_of(steps: &mut dyn PairingSteps) -> Pairing {
    let (identity, looked, app_look) = steps.identity();
    let identity = identity.filter(car_machine::pyval::truthy);
    if identity.is_some() || !steps.moved() {
        return Pairing {
            identity,
            looked,
            app_look,
        };
    }
    if steps.again().is_err() {
        return Pairing {
            identity: None,
            looked,
            app_look,
        };
    }
    let (identity, looked, app_look) = steps.identity();
    Pairing {
        identity: identity.filter(car_machine::pyval::truthy),
        looked,
        app_look,
    }
}

/// A command's App as `_app_paired` asks it: the backend [`backend`] kept, and discovery again.
struct CommandApp<'a> {
    project_root: &'a str,
    state_dir: &'a Path,
    codex_exe: Option<&'a str>,
    codex_home: &'a str,
    plug: &'a car_policy::plug::Guarded,
    /// The backend asked first (`backend`), answered where none is kept.
    given: Found,
    /// `bool(self._elsewhere_seen)`: a fresh App has seen none until `engine_moved` sees one.
    elsewhere_seen: bool,
    logged: Vec<String>,
}

impl CommandApp<'_> {
    /// The named engine, never second-guessed: the override or `CODEX_AUTO_RESUME_CODEX_EXE`.
    fn named(&self) -> bool {
        self.codex_exe.is_some_and(|named| !named.is_empty())
            || std::env::var(car_config::paths::ENV_CODEX_EXE).is_ok_and(|found| !found.is_empty())
    }

    /// `_served_elsewhere()`: the official engines the app main ran instead, each with its file's stamp.
    fn served_elsewhere(
        &self,
        backend: &Codex,
    ) -> std::collections::BTreeSet<(String, (u64, u128))> {
        let mut served = backend.served_elsewhere.clone();
        if served.is_empty() {
            served = self.plug.served_elsewhere();
        }
        if served.is_empty() || self.named() {
            return std::collections::BTreeSet::new();
        }
        let mut stamps: std::collections::BTreeMap<String, Stamp> =
            std::collections::BTreeMap::new();
        for path in served {
            if car_codex::pairing::official_engine(backend.system.as_ref(), &path).0 {
                stamps.insert(normcase(&path), file_stamp(&path));
            }
        }
        stamps
            .into_iter()
            .filter_map(|(key, stamp)| stamp.map(|stamp| (key, stamp)))
            .collect()
    }
}

impl PairingSteps for CommandApp<'_> {
    fn identity(&mut self) -> (Option<Value>, Found, Option<&'static str>) {
        let mut held = kept();
        let Some((backend, _)) = held.as_mut() else {
            return (None, self.given.clone(), None);
        };
        // `app_identity` answers None for what it catches; anything else it raised ends the reference's command, and
        // reads here as no identity.
        let identity = backend.app_identity().ok().flatten();
        let looked = Found {
            codex_exe: backend.codex_exe.clone(),
            engine_version: backend
                .engine_version
                .clone()
                .unwrap_or_else(|| "None".to_owned()),
        };
        (identity, looked, backend.app_look)
    }

    fn moved(&mut self) -> bool {
        let mut held = kept();
        let line = {
            let Some((backend, stamp)) = held.as_ref() else {
                return false;
            };
            if file_stamp(&backend.codex_exe) != *stamp {
                "the Codex engine found earlier is gone or was replaced; looking for it again"
            } else if self.served_elsewhere(backend).is_empty() {
                return false;
            } else {
                // A fresh App has seen nothing yet, so any change is new: at once.
                self.elsewhere_seen = true;
                "the ChatGPT app runs its Codex server from another official Codex engine than the one found earlier; looking for it again"
            }
        };
        self.logged.push(line.to_owned());
        *held = None;
        true
    }

    fn again(&mut self) -> Result<(), Refusal> {
        let mut logged = Vec::new();
        let found = discover(
            self.project_root,
            self.state_dir,
            self.codex_exe,
            self.codex_home,
            self.plug,
            self.elsewhere_seen,
            &mut logged,
        );
        self.logged.extend(logged);
        found.map(|_| ())
    }
}

/// `_app_paired(app, backend)` of the App a command builds, over the backend [`backend`] kept: the pairing, with the
/// lines the App logged meanwhile (`engine_moved`'s, and a second `App.backend()`'s), in order.
pub fn app_paired(
    project_root: &str,
    state_dir: &Path,
    codex_exe: Option<&str>,
    codex_home: &str,
    plug: &car_policy::plug::Guarded,
    backend: &Found,
) -> (Pairing, Vec<String>) {
    let mut app = CommandApp {
        project_root,
        state_dir,
        codex_exe,
        codex_home,
        plug,
        given: backend.clone(),
        elsewhere_seen: false,
        logged: Vec::new(),
    };
    let pairing = pairing_of(&mut app);
    (pairing, app.logged)
}

/// `codex.pairing.app_running_now()`: whether any process of the Codex app's package runs now; None where the process
/// list could not be read. This PC's real app is left out where the real-engine guard is on (car-codex `Platform`).
pub fn app_running_now() -> Option<bool> {
    car_codex::pairing::app_running_now(&car_codex::system::Platform::new())
}

/// The doctor's `app.source().latest_failures(now - 60)`: Ok where the history was read, else the class of what it
/// raised (`HistoryNotYet` where Codex has made no history yet).
pub fn history(split_chains_file: &str, codex_home: &str, since: f64) -> Result<(), String> {
    let chains = car_codex::chains::memory(Some(Path::new(split_chains_file)), true);
    let source = car_codex::source::LocalSource::new(
        Arc::new(car_control::host::PlatformOs),
        codex_home,
        Some(chains),
    )
    .map_err(|error| error.class().to_owned())?;
    source
        .latest_failures(
            &Value::Float(since),
            &std::collections::BTreeSet::new(),
            false,
            false,
        )
        .map(|_| ())
        .map_err(|error| error.class().to_owned())
}

/// `codex.pairing.official_engine(path)`: (official, why). The file's signature is read; nothing is started.
pub fn official_engine(path: &str) -> (bool, String) {
    car_codex::pairing::official_engine(&car_codex::system::Platform::new(), path)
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
        .map(|(found, _)| found)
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
/// of the home and the command line's `--codex-exe` and `--codex-home`. No icon: nothing draws one here. `console`
/// (not `--quiet`): the watcher's log mirrored on stderr.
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
    console: bool,
) -> i32 {
    let mut app = crate::app::App::for_command_line(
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
        console,
    );
    let mut state = crate::watchloop::Loop::new();
    crate::watchloop::run(&mut app, &mut state, once, poll)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(exe: &str) -> Found {
        Found {
            codex_exe: exe.to_owned(),
            engine_version: "0.155.0".to_owned(),
        }
    }

    fn identity() -> Value {
        let mut server = car_machine::json::Map::new();
        server.insert("pid".into(), Value::from(20));
        let mut found = car_machine::json::Map::new();
        found.insert("pid".into(), Value::from(10));
        found.insert("server".into(), Value::Object(server));
        Value::Object(found)
    }

    /// `_app_paired`'s three questions, answered from a script; what was asked, in order.
    struct Script {
        looks: Vec<(Option<Value>, Found, Option<&'static str>)>,
        moved: bool,
        again: Result<(), Refusal>,
        asked: Vec<&'static str>,
    }

    impl PairingSteps for Script {
        fn identity(&mut self) -> (Option<Value>, Found, Option<&'static str>) {
            self.asked.push("identity");
            self.looks.remove(0)
        }
        fn moved(&mut self) -> bool {
            self.asked.push("moved");
            self.moved
        }
        fn again(&mut self) -> Result<(), Refusal> {
            self.asked.push("again");
            self.again.clone()
        }
    }

    fn script(looks: Vec<(Option<Value>, Found, Option<&'static str>)>, moved: bool) -> Script {
        Script {
            looks,
            moved,
            again: Ok(()),
            asked: Vec::new(),
        }
    }

    #[test]
    fn a_paired_app_is_answered_at_once_and_the_engine_never_asked_again() {
        let mut steps = script(vec![(Some(identity()), found("A"), Some("matched"))], true);
        let paired = pairing_of(&mut steps);
        assert_eq!(paired.identity, Some(identity()));
        assert_eq!(paired.looked, found("A"));
        assert_eq!(steps.asked, ["identity"]);
    }

    #[test]
    fn an_unmatched_app_with_the_engine_where_it_was_is_the_first_look() {
        for look in [Some("unmatched"), Some("closed"), None] {
            let mut steps = script(vec![(None, found("A"), look)], false);
            let paired = pairing_of(&mut steps);
            assert_eq!((paired.identity, paired.app_look), (None, look));
            assert_eq!(steps.asked, ["identity", "moved"]);
        }
        // An empty identity is no identity (`if identity`).
        let empty = Value::Object(car_machine::json::Map::new());
        let mut steps = script(vec![(Some(empty), found("A"), Some("matched"))], false);
        assert_eq!(pairing_of(&mut steps).identity, None);
        assert_eq!(steps.asked, ["identity", "moved"]);
    }

    #[test]
    fn a_moved_engine_is_looked_for_again_and_paired_with_the_one_found_now() {
        let mut steps = script(
            vec![
                (None, found("A"), Some("unmatched")),
                (Some(identity()), found("B"), Some("matched")),
            ],
            true,
        );
        let paired = pairing_of(&mut steps);
        assert_eq!(paired.identity, Some(identity()));
        assert_eq!(paired.looked, found("B"));
        assert_eq!(paired.app_look, Some("matched"));
        assert_eq!(steps.asked, ["identity", "moved", "again", "identity"]);
        // The second look's own answer, whatever it is.
        let mut steps = script(
            vec![
                (None, found("A"), Some("unmatched")),
                (None, found("B"), Some("closed")),
            ],
            true,
        );
        let paired = pairing_of(&mut steps);
        assert_eq!(
            (paired.looked, paired.app_look),
            (found("B"), Some("closed"))
        );
    }

    #[test]
    fn discovery_failing_again_answers_the_first_backend_unpaired() {
        let mut steps = script(vec![(None, found("A"), Some("unmatched"))], true);
        steps.again = Err(refusal("AdapterError", "codex_binary_unavailable"));
        let paired = pairing_of(&mut steps);
        assert_eq!(paired.identity, None);
        assert_eq!(paired.looked, found("A"));
        assert_eq!(paired.app_look, Some("unmatched"));
        assert_eq!(steps.asked, ["identity", "moved", "again"]);
    }
}
