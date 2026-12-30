//! What the core's `setup-answers` looks at before it claims the home for an installation (v0.6.28-beta.2): the
//! Codex that install.ps1 would register the plugin with, by install.ps1's own rule (Get-CodexCli), and whether it takes
//! plugins. Only a yes or no comes of it: install.ps1 finds the engine again for itself.

use std::time::Duration;

use car_machine::domain::ids::codex_app_family;
use car_platform::appxstatus::package_status_ok;
use car_platform::deployment::codex::{
    newest_in_bin_with, package_engine, plugin_request, store_package,
};
use car_platform::kernel::package_records;
use car_platform::realengine;

/// How long `codex plugin --help` may take: it reads nothing and asks nothing of the network.
const HELP_LIMIT: Duration = Duration::from_secs(60);

/// Get-CodexCli: the newest `codex.exe` the desktop app put under `%LOCALAPPDATA%\OpenAI\Codex\bin`, else the one in the
/// Codex app's own Store package where this process finds OpenAI's signature on it ([`super::official_engine`], offline).
/// None where there is neither - and for this PC's real Codex while the real-engine guard is on.
pub fn engine() -> Option<String> {
    // Preflight has always tried all builds, including hidden and system folders.
    let found = newest_in_bin_with(true).or_else(store_engine)?;
    (!realengine::refused(false, &found)).then_some(found)
}

/// Exactly one package of the app's name and family, from the Store, with its engine, signed as the watcher wants it.
fn store_engine() -> Option<String> {
    let package = store_package(package_records(&codex_app_family())?, package_status_ok)?;
    let path = package_engine(&package);
    let engine = path.to_str()?.to_owned();
    (path.is_file() && !realengine::refused(false, &engine) && super::official_engine(&engine).0)
        .then_some(engine)
}

/// `codex plugin --help` ended with 0, telemetry off as in every call of ours (STANDARDS C10), no window, nothing read.
pub fn takes_plugins(engine: &str) -> bool {
    let spawn = plugin_request(engine, ["--help".into()]);
    car_codex::pairing::start_engine_here(&spawn, cfg!(test))
        .and_then(|child| child.ended_within(HELP_LIMIT))
        .is_ok_and(|code| code == 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use car_platform::kernel::{ORIGIN_STORE, PackageRecord};

    #[test]
    fn only_preflight_sees_a_hidden_build() {
        use car_platform::spawn::{Spawn, Starter, SystemStarter};

        let base = std::env::temp_dir().join(format!("car-hidden-build-{}", std::process::id()));
        let dir = base.join(r"OpenAI\Codex\bin\a");
        if let Some(folder) = std::env::var_os("CAR_TEST_HIDDEN_BUILD") {
            let path = std::path::PathBuf::from(folder).join("codex.exe");
            assert_eq!(
                (engine(), car_platform::deployment::codex::newest_in_bin()),
                (Some(path.to_str().unwrap().to_owned()), None)
            );
            return;
        }

        std::fs::create_dir(&base).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("codex.exe"), b"inert").unwrap();
        let hidden = Spawn::new(["attrib.exe", "+H", dir.to_str().unwrap()]);
        assert_eq!(SystemStarter.run(&hidden, HELP_LIMIT).unwrap(), 0);
        let mut env: Vec<_> = std::env::vars_os()
            .filter(|(key, _)| {
                !key.eq_ignore_ascii_case("LOCALAPPDATA")
                    && !key.eq_ignore_ascii_case(realengine::SWITCH)
            })
            .collect();
        env.push(("LOCALAPPDATA".into(), base.as_os_str().into()));
        env.push(("CAR_TEST_HIDDEN_BUILD".into(), dir.into_os_string()));
        env.push((realengine::SWITCH.into(), "1".into()));
        let this = std::env::current_exe().unwrap();
        let probe = Spawn::new([this.to_str().unwrap(), "only_preflight_sees_a_hidden_build"])
            .with_env(env);
        let result = SystemStarter.run(&probe, HELP_LIMIT);
        std::fs::remove_dir_all(base).unwrap();
        assert_eq!(result.unwrap(), 0);
    }

    fn record(full_name: &str, origin: i32) -> PackageRecord {
        PackageRecord {
            full_name: full_name.to_owned(),
            root: format!("X:\\WindowsApps\\{full_name}"),
            origin,
        }
    }

    /// Review finding 3 (2026-12-21): the core passes over every package install.ps1's Get-CodexCli passes over, its
    /// status included, so `setup-answers` never claims a home for a Codex the installer then does not find. Synthetic
    /// records and a stand-in status: no package of this PC is asked.
    #[test]
    fn a_store_package_is_the_installers_only_where_windows_calls_it_fine() {
        let app = "OpenAI.Codex_26.1200.1.0_x64__2p2nqsd0c76g0";
        let fine = |name: &str| name == app;
        let chosen =
            store_package(vec![record(app, ORIGIN_STORE)], fine).map(|each| each.full_name);
        assert_eq!(chosen.as_deref(), Some(app));
        // Modified, tampered with, being serviced, waiting for a licence: Status is not Ok.
        assert_eq!(
            store_package(vec![record(app, ORIGIN_STORE)], |_: &str| false),
            None
        );
        // Development mode or sideloaded, another app of the family, no folder: as before.
        assert_eq!(store_package(vec![record(app, 1)], fine), None);
        assert_eq!(
            store_package(
                vec![record("OpenAI.Other_1_x64__2p2nqsd0c76g0", ORIGIN_STORE)],
                |_: &str| true
            ),
            None
        );
        let mut bare = record(app, ORIGIN_STORE);
        bare.root.clear();
        assert_eq!(store_package(vec![bare], fine), None);
        // Two that pass is none, as install.ps1's `$packages.Count -ne 1`; one that passes beside one that does not is it.
        let other = "OpenAI.Codex_26.1100.1.0_x64__2p2nqsd0c76g0";
        assert_eq!(
            store_package(
                vec![record(app, ORIGIN_STORE), record(other, ORIGIN_STORE)],
                |_: &str| true
            ),
            None
        );
        let one = store_package(
            vec![record(other, ORIGIN_STORE), record(app, ORIGIN_STORE)],
            fine,
        );
        assert_eq!(one.map(|each| each.full_name).as_deref(), Some(app));
    }
}
