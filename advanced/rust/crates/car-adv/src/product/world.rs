//! The product's live hands (S7.3d): what each capability's `make` takes from the installation where the skeleton's
//! table (`capabilities::make`) made it bare, and the worlds the entry points install (`usage`, `surfaces`).
//!
//! [`maker`] is `definition.make(paths)` as an installed edition runs it: the shipped table, with the capabilities
//! whose code needs the live world made through their `make_with` (the Stop hook's Codex home by `inuse.home`, the
//! report's flow over gh, the home's mutex and the watcher's report). Nothing here is run by a test against this PC.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use car_config::Paths;

use crate::capabilities::Code;
use crate::registry::CapabilityDef;

/// This installation, as the live hands reach it.
pub struct World {
    pub paths: Paths,
    pub project_root: PathBuf,
}

impl World {
    pub fn system(paths: &Paths, project_root: &Path) -> World {
        World {
            paths: paths.clone(),
            project_root: project_root.to_path_buf(),
        }
    }

    /// `config.version()` of this installation's code.
    pub fn product_version(&self) -> String {
        car_config::codex::version(&self.project_root.to_string_lossy(), &mut |_| {})
    }

    /// `autocheck.tend`'s world: Windows' answers through car-codex, and the product's version.
    pub fn auto_check(&self) -> crate::autocheck::World {
        crate::autocheck::World {
            system: Arc::new(car_codex::system::Platform::new()),
            product_version: self.product_version(),
        }
    }
}

fn os() -> car_config::Os {
    car_config::Os::here(false, Arc::new(car_control::host::Probe))
}

/// `inuse.home(paths)`: the Codex home the watcher told, else `config.codex_home()`; None where it cannot be read.
pub fn codex_home_of(paths: &Paths) -> Option<PathBuf> {
    let env = |name: &str| std::env::var(name).ok();
    crate::codex::inuse::home(Some(&paths.home), &env, &os())
        .ok()
        .map(PathBuf::from)
}

/// `definition.make(paths)` of the installed edition.
pub fn maker(
    world: Arc<World>,
) -> impl Fn(&CapabilityDef, &Paths) -> Option<Box<dyn Code>> + Send + Sync {
    move |definition: &CapabilityDef, paths: &Paths| {
        let _ = &world;
        match definition.id.as_str() {
            "stop_hook_continuation" => {
                crate::capabilities::stophook::make_with(paths, Arc::new(codex_home_of))
            }
            _ => crate::capabilities::make(definition, paths),
        }
    }
}
