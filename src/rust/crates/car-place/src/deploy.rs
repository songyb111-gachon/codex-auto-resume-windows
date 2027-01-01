//! The installation from beginning to end, with what stands above car-deploy handed to it: the store's read-only look at a
//! database, the registry, and the start of an engine that holds its image.

use car_deploy::cores::Asks;
use car_deploy::entry::{Call, Outside, install};
use car_deploy::output::Line;
use car_deploy::plugin::transport::{Native, Starts};
use car_deploy::transaction::Installer;
use car_platform::registry::{FakeRegistry, Registry, WinRegistry};

/// `call`: the archive's own `install\install.ps1`, its switches and the variables it is asked with. `asks` answers for
/// the archive's core. Every line goes to `said`; the code is the script's.
fn run(
    installer: &Installer,
    call: &Call,
    asks: Option<Asks>,
    starts: Starts<'_>,
    said: &mut dyn FnMut(&Line),
) -> i32 {
    // A proof has no entry of its own in Add or remove programs, and never looks at this PC's.
    let registry: Box<dyn Registry> = if installer.real() {
        Box::new(WinRegistry::current_user())
    } else {
        Box::new(FakeRegistry::new())
    };
    let outside = Outside {
        reads: car_store::pick::readable,
        codex: Native(starts),
        registry: &*registry,
        asks,
    };
    install(installer, call, outside, said)
}

/// The same for a boundary a panic must not cross: a panic is a failure of the run, and the lock is let go as the run
/// unwinds. On the calling thread and no other: the lock belongs to it.
pub fn contained(
    installer: &Installer,
    call: &Call,
    asks: Option<Asks>,
    starts: Starts<'_>,
    said: &mut dyn FnMut(&Line),
) -> i32 {
    car_machine::caught::catch(|| run(installer, call, asks, starts, said)).unwrap_or(crate::FAILED)
}
