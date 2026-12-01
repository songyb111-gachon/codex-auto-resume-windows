//! The advanced edition's car-core-stub (seat coreharness): the program the CODEX_AR_CORE=rust shim starts in the
//! advanced lane (CODEX_AR_EDITION=advanced, tests/rustdiff/shim.py `executable`), with the plug the advanced edition's
//! codex-auto-resume.exe hands car-bin (src/main.rs: car-adv's `product::plug`, Windows' UI languages for its words) -
//! where the standard workspace's stub hands the NULL plug. Its body is the standard stub's own source
//! (rust/crates/car-harness/src/corestub.rs), included by path: an example of this workspace, so no standard program
//! changes with or without the advanced tree (advanced/rust/tools/check_rebuild.sh).
//!
//! The plug's installation: an installed advanced edition holds both packages in `app\src` and car-adv's
//! `product::plug` finds its own there, above the program. In the repository the advanced package is `advanced/src`
//! (the Python lane's PYTHONPATH="src;advanced/src"), so the plug is made over `advanced/` - `product::plug_in`, the
//! same factory with that root - and the core's own installation stays the repository (plugin.json, `src/`).

#[path = "../../../../../rust/crates/car-harness/src/corestub.rs"]
mod corestub;

use std::path::PathBuf;
use std::sync::Arc;

/// The folder whose `src` holds the advanced package: `CODEX_AR_PROJECT_ROOT`'s `advanced`, else the `advanced` five
/// folders above this program (`advanced/rust/target/release/examples/car-core-stub.exe`).
fn advanced_root() -> PathBuf {
    if let Ok(named) = std::env::var("CODEX_AR_PROJECT_ROOT")
        && !named.is_empty()
    {
        return PathBuf::from(named).join("advanced");
    }
    let exe = std::env::current_exe().unwrap_or_default();
    exe.ancestors()
        .nth(5)
        .map(PathBuf::from)
        .unwrap_or_default()
}

fn advanced_plug(paths: &car_config::Paths) -> car_policy::plug::Guarded {
    car_adv::product::plug_in(paths, &advanced_root())
}

fn advanced_plugs() -> Arc<car_bin::cli::Plugs> {
    car_adv::product::install_windows_languages(car_platform::languages::preferred_ui_languages);
    Arc::new(car_bin::cli::Plugs::new(advanced_plug))
}

fn main() {
    // advanced/rust/target/release/examples/car-core-stub.exe: the repository is six folders up.
    corestub::main_with(advanced_plugs, 6);
}
