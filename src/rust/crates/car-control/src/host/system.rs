//! The real host: this machine, over car-platform and car-config.

use super::*;

use crate::error::os_error_text;

/// A held named mutex, released when dropped.
pub struct Held(car_platform::sync::Mutex);

impl Drop for Held {
    fn drop(&mut self) {
        self.0.exit();
    }
}

/// The real host: this machine.
pub struct SystemHost {
    pub project_root: String,
    pub links: Arc<dyn car_store::session::Links>,
    os: Arc<dyn Os + Send + Sync>,
}

/// The settings' questions about paths, asked of this Windows.
pub struct PlatformOs;

impl Os for PlatformOs {
    fn is_symlink(&self, path: &Path) -> bool {
        car_platform::links::is_symlink(path)
    }

    fn is_junction(&self, path: &Path) -> bool {
        car_platform::links::reparse_tag(path) == Some(car_platform::links::MOUNT_POINT_TAG)
    }

    fn normcase(&self, text: &[u16]) -> Vec<u16> {
        car_platform::widepath::normcase(text)
    }

    fn abspath(&self, text: &[u16]) -> Vec<u16> {
        let normal = car_policy::settings::os::normpath(text);
        car_platform::widepath::full_path(&normal).unwrap_or(normal)
    }

    fn resolve(&self, text: &[u16]) -> Result<Vec<u16>, &'static str> {
        car_platform::paths::resolve_wide(text)
    }

    fn replace(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        car_platform::files::replace(from, to)
    }

    fn changed(&self, file: &std::fs::File) -> Option<i64> {
        car_platform::files::change_time(file)
    }
}

/// The link probe for the store.
#[derive(Debug)]
pub struct Probe;

impl car_store::session::Links for Probe {
    fn is_symlink(&self, path: &Path) -> bool {
        car_platform::links::is_symlink(path)
    }
    fn is_name_surrogate(&self, path: &Path) -> bool {
        car_platform::links::is_name_surrogate(path)
    }
    fn file_identity(&self, path: &Path) -> Option<(u32, u64)> {
        car_platform::files::file_identity(path)
    }
}

impl SystemHost {
    pub fn new(project_root: &str) -> SystemHost {
        SystemHost {
            project_root: project_root.to_owned(),
            links: Arc::new(Probe),
            os: Arc::new(PlatformOs),
        }
    }

    /// The compatibility data: what is bundled beside the package, and the report and the cache in the state folder.
    fn compat_registry(&self, state_dir: &Path) -> car_codex::compat::views::Registry {
        let text = |path: PathBuf| path.to_string_lossy().into_owned();
        let data = Path::new(&self.project_root)
            .join("src")
            .join("codex_auto_resume")
            .join("data");
        car_codex::compat::views::Registry {
            system: Arc::new(car_codex::system::Platform::new()),
            config: car_config::Os::here(false, Arc::new(Probe)),
            bundled: text(data.join("codex_compat.json")),
            reported: text(data.join("reported.json")),
            cache_file: text(state_dir.join("compat-cache.json")),
            report_file: text(state_dir.join("compatibility.json")),
            version: self.version(),
        }
    }
}

impl Windows for SystemHost {
    fn install_in_progress(&self) -> Option<bool> {
        Some(car_platform::homelock::install_in_progress())
    }

    fn watcher_mutex(
        &self,
        state_dir: &Path,
    ) -> std::result::Result<Box<dyn std::any::Any>, AdapterError> {
        let mut mutex = car_platform::sync::Mutex::new(&state_dir.to_string_lossy(), 0.0)
            .map_err(|error| AdapterError(error.0.to_owned()))?;
        mutex
            .enter()
            .map_err(|error| AdapterError(error.0.to_owned()))?;
        Ok(Box::new(Held(mutex)))
    }

    fn links(&self) -> Arc<dyn car_store::session::Links> {
        Arc::clone(&self.links)
    }
}

impl Host for SystemHost {
    fn now(&self) -> f64 {
        car_store::session::wall_clock()
    }
    fn text_size(&self) -> Value {
        Value::Float(car_platform::registry_reads::text_size(
            &car_platform::registry::WinRegistry::current_user(),
        ))
    }
    fn ui_face(&self) -> Option<String> {
        car_platform::typeface::ui_face()
    }
    fn face_lacks(&self, face: &str, text: &str) -> String {
        car_platform::typeface::lacks(face, text)
    }

    fn os(&self) -> Arc<dyn Os + Send + Sync> {
        Arc::clone(&self.os)
    }

    fn version(&self) -> String {
        car_config::codex::version(&self.project_root, &mut |_| {})
    }

    fn codex_home(&self) -> String {
        let env = |name: &str| std::env::var(name).ok();
        car_config::codex::codex_home(&env, &car_config::Os::here(false, Arc::new(Probe)))
            .unwrap_or_default()
    }

    fn managed(&self) -> Managed {
        // Only an installed copy asks Windows; one run from a checkout is managed by nothing.
        if !self.installed() {
            return Managed::default();
        }
        let registry = car_platform::registry::WinRegistry::current_user();
        car_policy::settings::managed::parse(&Value::Array(
            car_platform::registry_reads::policy_places(&registry),
        ))
    }

    fn environ(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }

    fn windows_languages(&self) -> Vec<String> {
        car_platform::languages::preferred_ui_languages()
    }

    fn watcher_running(&self, state_dir: &Path) -> Option<bool> {
        // Asked off this thread: the watcher reads its own status on the thread that holds its mutex.
        car_platform::sync::held_elsewhere(&state_dir.to_string_lossy())
    }

    fn startup_value(&self) -> Option<String> {
        self.startup_read().ok().flatten()
    }

    fn boot(&self) -> Boot {
        Boot {
            sign_in: car_platform::ownprocess::sign_in(),
            booted_at: car_platform::ownprocess::booted_at(),
        }
    }

    fn watcher_memory(&self, pid: u32, started_at: f64) -> Option<u64> {
        // The program a watcher runs as: the host of the Rust installation. An older version's watcher says nothing here.
        car_platform::ownprocess::watcher_private_bytes(pid, started_at, &["CodexAutoResume.exe"])
    }

    fn compat_view(&self, state_dir: &Path, settings: &Map) -> Value {
        // Any failure is no view.
        let registry = self.compat_registry(state_dir);
        let settings = Value::Object(settings.clone());
        car_codex::compat::views::reader_view(&registry, self.now(), &settings)
            .unwrap_or(Value::Null)
    }

    fn compat_live_view(
        &self,
        state_dir: &Path,
        codex_home: &str,
        explicit: &Value,
    ) -> Result<Value, Raised> {
        let registry = self.compat_registry(state_dir);
        let explicit = match explicit {
            Value::Str(named) => named.as_str().filter(|named| !named.is_empty()),
            _ => None,
        };
        car_codex::compat::views::live_view(&registry, codex_home, None, None, explicit, self.now())
            .map_err(|error| Raised::new(error.class(), error.message()))
    }

    fn compat_import(
        &self,
        state_dir: &Path,
        target: &Str,
        origin: &Value,
    ) -> Result<Value, Raised> {
        // Written as the cache only if it passes, once the home the state folder is in is there.
        let registry = self.compat_registry(state_dir);
        let home = state_dir
            .parent()
            .map(|home| home.to_string_lossy().into_owned());
        let ensure = || {
            let env = |name: &str| std::env::var(name).ok();
            car_config::Paths::new(
                home.as_deref(),
                &self.project_root,
                &env,
                car_config::Os::here(false, Arc::new(Probe)),
            )
            .is_ok_and(|paths| paths.ensure().is_ok())
        };
        Ok(car_codex::compat::cache::import_document(
            &registry.bundled,
            &registry.cache_file,
            &ensure,
            target.as_str(),
            origin,
            &registry.product(),
            self.now(),
        ))
    }

    fn compat_refresh(&self, home: &Path) -> Result<Value, Raised> {
        // This installation's own `scripts\bootstrap.ps1 -Compatibility`, with no window. It is what reaches the network,
        // so where the network guard of a test is set it is not started, and answered as a refresh that asked nothing.
        if car_platform::realworld::network_refused("powershell.exe -Compatibility") {
            let mut map = Map::new();
            map.insert(Str::from("answer"), Value::from("unavailable"));
            map.insert(Str::from("sequence"), Value::Null);
            map.insert(Str::from("reason"), Value::Null);
            return Ok(Value::Object(map));
        }
        let env: Vec<(std::ffi::OsString, std::ffi::OsString)> = std::env::vars_os().collect();
        car_codex::compatio::run_refresh(
            &home.to_string_lossy(),
            None,
            &self.project_root,
            &env,
            None,
            &car_codex::compatio::SystemRunner,
        )
        .map_err(|error| Raised::new(error.class(), error.message()))
    }

    fn state_access(&self, path: &Path) -> String {
        car_platform::acl::state_access(path).as_str().to_owned()
    }

    fn host_app(&self, pid: Option<u32>, started_by: Option<f64>) -> Value {
        let verdict = car_platform::kernel::host_app(pid, started_by);
        let mut map = Map::new();
        map.insert(Str::from("state"), Value::from(verdict.state.as_str()));
        map.insert(Str::from("family"), Value::from(verdict.family));
        map.insert(Str::from("app"), Value::from(verdict.app));
        Value::Object(map)
    }

    /// The package beside core's `src` says which edition this build runs as.
    fn edition_name(&self) -> String {
        car_policy::plug::edition::name(&Path::new(&self.project_root).join("src"))
            .as_str()
            .to_owned()
    }

    fn superseded(&self) -> bool {
        false
    }

    fn installed(&self) -> bool {
        car_config::paths::installed_home(&self.project_root).is_some()
    }

    fn account_codex_home(&self) -> Option<String> {
        car_platform::registry_reads::codex_home(
            &car_platform::registry::WinRegistry::current_user(),
        )
    }

    fn app_homes(&self) -> Vec<Str> {
        crate::homefind::app_homes(self, std::env::var("LOCALAPPDATA").ok().as_deref())
    }

    fn local_clock(&self) -> Box<dyn car_policy::classify::clock::LocalClock> {
        Box::new(car_platform::localclock::Crt)
    }

    fn is_symlink(&self, path: &Path) -> bool {
        car_platform::links::is_symlink(path)
    }

    fn file_id(&self, path: &Path) -> Option<u128> {
        car_platform::files::file_index(path)
    }

    fn read_file(&self, path: &Path) -> std::io::Result<Vec<u8>> {
        car_machine::files::read(path)
    }

    fn open_file(&self, path: &Path) -> std::io::Result<File> {
        car_machine::files::open(path)
    }

    fn create_file(&self, path: &Path) -> std::io::Result<File> {
        car_machine::files::options()
            .read(true)
            .write(true)
            .create_new(true)
            .open(path)
    }

    fn replace(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        // Never std's retry over a held target, a folder or a junction.
        car_platform::files::replace(from, to)
    }

    fn rename(&self, from: &Path, to: &Path) -> std::io::Result<()> {
        // A name taken meanwhile is refused, never replaced.
        car_platform::files::rename(from, to)
    }

    fn lock(&self, name: &str, timeout: f64) -> Result<Box<dyn std::any::Any>, AdapterError> {
        let mut mutex = car_platform::sync::Mutex::new(name, timeout)
            .map_err(|error| AdapterError(error.0.to_owned()))?;
        mutex
            .enter()
            .map_err(|error| AdapterError(error.0.to_owned()))?;
        Ok(Box::new(Held(mutex)))
    }

    fn monotonic(&self) -> f64 {
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        START
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_secs_f64()
    }

    fn sleep(&self, seconds: f64) {
        if seconds.is_finite() && seconds > 0.0 {
            std::thread::sleep(std::time::Duration::from_secs_f64(seconds));
        }
    }

    fn signal(&self, event: Event, state_dir: &Path) -> Result<bool, Raised> {
        let name = state_dir.to_string_lossy();
        let failed = |error: car_machine::domain::errors::AdapterError| {
            Raised::of(FaultKind::Adapter, error.0)
        };
        match event {
            Event::Wake => car_platform::sync::WakeEvent::new(&name)
                .map(|found| found.signal())
                .map_err(failed),
            Event::Stop => car_platform::sync::StopEvent::new(&name)
                .map(|found| found.signal())
                .map_err(failed),
            Event::Demo => car_platform::sync::DemoEvent::new(&name)
                .map(|found| found.signal())
                .map_err(failed),
        }
    }

    fn startup_read(&self) -> Result<Option<String>, Raised> {
        car_platform::startup::current_value(&car_platform::registry::WinRegistry::current_user())
            .map_err(startup_error)
    }

    fn startup_install(&self, command: &str) -> Result<bool, Raised> {
        car_platform::startup::install(
            &car_platform::registry::WinRegistry::current_user(),
            command,
        )
        .map_err(startup_error)
    }

    fn startup_uninstall(&self) -> Result<bool, Raised> {
        car_platform::startup::uninstall(&car_platform::registry::WinRegistry::current_user())
            .map_err(startup_error)
    }

    fn protocol_value(&self) -> Result<Option<String>, Raised> {
        car_platform::startup::protocol_value(&car_platform::registry::WinRegistry::current_user())
            .map_err(startup_error)
    }

    fn notification_identity_owner(&self, home: &str) -> Result<Option<bool>, Raised> {
        car_platform::startup::notification_identity_owner(
            &car_platform::registry::WinRegistry::current_user(),
            home,
        )
        .map_err(startup_error)
    }

    fn python_launcher(&self) -> Result<PathBuf, Raised> {
        // There is no interpreter beside this program. The sentence is the one a person reads where none is found.
        let executable = std::env::current_exe()
            .map(|path| PathBuf::from(car_platform::paths::realpath(&path.to_string_lossy())))
            .unwrap_or_default();
        let windowless = executable.with_file_name("pythonw.exe");
        if windowless.is_file() {
            return Ok(windowless);
        }
        let name = executable
            .file_name()
            .map(|each| each.to_string_lossy().into_owned())
            .unwrap_or_default();
        Err(Raised::startup(format!(
            "no pythonw.exe beside {name}: nothing is registered or started with a console interpreter, \
             which would open a window"
        )))
    }

    fn launch(&self, argv: &[String], cwd: &Path, flags: u32) -> Result<Box<dyn Launched>, Raised> {
        detached_launch(argv, cwd, flags, None)
    }

    fn launch_without(
        &self,
        argv: &[String],
        cwd: &Path,
        flags: u32,
        removed: &str,
    ) -> Result<Box<dyn Launched>, Raised> {
        // Windows knows a variable by one name whatever its case.
        let env = std::env::vars_os()
            .filter(|(name, _)| !name.to_string_lossy().eq_ignore_ascii_case(removed))
            .collect();
        detached_launch(argv, cwd, flags, Some(env))
    }

    fn power_available(&self, action: &str) -> Result<(bool, Option<String>), Raised> {
        let (available, reason) = car_platform::powerdown::available_here(action);
        Ok((available, reason.map(str::to_owned)))
    }

    fn internet(&self) -> Result<Option<bool>, Raised> {
        Ok(car_platform::network::internet())
    }

    fn process_context(&self) -> Result<Value, Raised> {
        let facts = car_platform::kernel::process_context();
        let mut map = Map::new();
        let tri = |value: Option<bool>| value.map_or(Value::Null, Value::Bool);
        map.insert(Str::from("in_job"), tri(facts.in_job));
        map.insert(Str::from("kill_on_close"), tri(facts.kill_on_close));
        map.insert(Str::from("breakaway_ok"), tri(facts.breakaway_ok));
        map.insert(
            Str::from("silent_breakaway_ok"),
            tri(facts.silent_breakaway_ok),
        );
        map.insert(Str::from("packaged"), tri(facts.packaged));
        Ok(Value::Object(map))
    }

    fn process_there(&self, pid: u32) -> bool {
        car_platform::kernel::process_identity(pid).is_ok()
    }

    fn system(&self) -> Value {
        // Nothing here reads the version of Windows, and there is no Python: both are null.
        let machine = std::env::var("PROCESSOR_ARCHITEW6432")
            .ok()
            .filter(|each| !each.is_empty())
            .or_else(|| {
                std::env::var("PROCESSOR_ARCHITECTURE")
                    .ok()
                    .filter(|each| !each.is_empty())
            });
        let mut map = Map::new();
        map.insert(
            Str::from("windows"),
            self.windows_version().map_or(Value::Null, Value::from),
        );
        map.insert(Str::from("python"), Value::Null);
        map.insert(
            Str::from("machine"),
            machine.map_or(Value::Null, Value::from),
        );
        Value::Object(map)
    }
}

/// Detached: the child inherits only its three NUL streams, never this process's caller's
/// pipes, with this process's environment, or `env`.
fn detached_launch(
    argv: &[String],
    cwd: &Path,
    flags: u32,
    env: Option<Vec<(std::ffi::OsString, std::ffi::OsString)>>,
) -> Result<Box<dyn Launched>, Raised> {
    use car_platform::spawn::{Spawn, Stream, SystemStarter};
    let mut request = Spawn::new(argv.iter().cloned())
        .with_flags(flags)
        .with_streams(Stream::Null, Stream::Null, Stream::Null)
        .with_cwd(cwd);
    if let Some(env) = env {
        request = request.with_env(env);
    }
    match SystemStarter.start_detached(&request, cfg!(test)) {
        Ok(child) => Ok(Box::new(Started(child))),
        Err(car_platform::spawn::SpawnError::Os(error)) => {
            Err(Raised::of(FaultKind::Io, os_error_text(&error)))
        }
        Err(other) => Err(Raised::of(FaultKind::Io, other.to_string())),
    }
}

/// A process `SystemHost::launch` started.
struct Started(car_platform::spawn::Detached);

impl Launched for Started {
    fn pid(&self) -> u32 {
        self.0.id()
    }

    fn poll(&mut self) -> Option<i64> {
        match self.0.try_wait() {
            Ok(Some(code)) => Some(i64::from(code)),
            _ => None,
        }
    }
}

fn startup_error(error: car_platform::startup::StartupError) -> Raised {
    Raised::startup(error.0)
}

impl car_config::Links for Probe {
    fn is_symlink(&self, path: &Path) -> bool {
        car_platform::links::is_symlink(path)
    }
    fn is_name_surrogate(&self, path: &Path) -> bool {
        car_platform::links::is_name_surrogate(path)
    }
    fn engine_refused(&self, path: &str) -> bool {
        car_platform::realengine::refused(cfg!(test), path)
    }
}
