//! What the core's `setup-answers` looks at before it claims the home for an installation (v0.6.28-beta.2): the
//! Codex that install.ps1 would register the plugin with, by install.ps1's own rule (Get-CodexCli), and whether it takes
//! plugins. Only a yes or no comes of it: install.ps1 finds the engine again for itself.

use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use car_codex::pairing::CODEX_APP_NAME;
use car_codex::transport::telemetry_off;
use car_machine::domain::ids::codex_app_family;
use car_platform::kernel::package_records;
use car_platform::realengine;
use car_platform::spawn::{Spawn, Starter, Stream, SystemStarter};

/// How long `codex plugin --help` may take: it reads nothing and asks nothing of the network.
const HELP_LIMIT: Duration = Duration::from_secs(60);

/// Get-CodexCli: the newest `codex.exe` the desktop app put under `%LOCALAPPDATA%\OpenAI\Codex\bin`, else the one in the
/// Codex app's own Store package where this process finds OpenAI's signature on it ([`super::official_engine`], offline).
/// None where there is neither - and for this PC's real Codex while the real-engine guard is on.
pub fn engine() -> Option<String> {
    let found = newest_in_bin().or_else(store_engine)?;
    (!realengine::refused(false, &found)).then_some(found)
}

fn newest_in_bin() -> Option<String> {
    let bin = PathBuf::from(std::env::var_os("LOCALAPPDATA").filter(|each| !each.is_empty())?)
        .join("OpenAI")
        .join("Codex")
        .join("bin");
    std::fs::read_dir(bin)
        .ok()?
        .flatten()
        .map(|entry| entry.path().join("codex.exe"))
        .filter(|path| path.is_file())
        .max_by_key(|path| path.metadata().and_then(|data| data.modified()).ok())
        .map(|path| path.to_string_lossy().into_owned())
}

/// Exactly one package of the app's name and family, from the Store, with its engine, signed as the watcher wants it.
fn store_engine() -> Option<String> {
    let mut packages = package_records(&codex_app_family());
    packages
        .retain(|each| each.from_store() && each.name() == CODEX_APP_NAME && !each.root.is_empty());
    let [package] = &packages[..] else {
        return None;
    };
    let engine = format!("{}\\app\\resources\\codex.exe", package.root);
    (PathBuf::from(&engine).is_file()
        && !realengine::refused(false, &engine)
        && super::official_engine(&engine).0)
        .then_some(engine)
}

/// `codex plugin --help` ended with 0, telemetry off as in every call of ours (STANDARDS C10), no window, nothing read.
pub fn takes_plugins(engine: &str) -> bool {
    let mut argv = telemetry_off(engine);
    argv.extend(["plugin".to_owned(), "--help".to_owned()]);
    let mut env: Vec<(OsString, OsString)> = std::env::vars_os()
        .filter(|(name, _)| !name.eq_ignore_ascii_case("OTEL_SDK_DISABLED"))
        .collect();
    env.push(("OTEL_SDK_DISABLED".into(), "true".into()));
    let spawn =
        Spawn::new(argv)
            .with_env(env)
            .with_streams(Stream::Null, Stream::Null, Stream::Null);
    matches!(SystemStarter.run(&spawn, HELP_LIMIT), Ok(0))
}
