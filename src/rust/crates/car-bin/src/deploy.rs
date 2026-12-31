//! The installation from beginning to end, with what stands above car-deploy handed to it: the store's read-only look at
//! a database, and the start of an engine that holds its image. Three come here in place of `install\install.ps1`: the
//! archive's setup program in its own process ([`crate::setup_main`]), a program that is asked in a process of its own,
//! and a library asked on the thread of a script that holds the lock.

pub use car_deploy::cores::Asks;
pub use car_deploy::entry::{Call, inside, print};
use car_deploy::entry::{Outside, install};
pub use car_deploy::output::{Line, Stream};
use car_deploy::plugin::transport::Native;
pub use car_deploy::transaction::Installer;
use car_platform::registry::{FakeRegistry, Registry, WinRegistry};

/// `call`: the archive's own `install\install.ps1`, its switches and the variables it is asked with. `asks` answers for
/// the archive's core. Every line goes to `said`; the code is the script's.
pub fn run(
    installer: &Installer,
    call: &Call,
    asks: Option<Asks>,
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
        codex: Native(car_control::start_engine_here),
        registry: &*registry,
        asks,
    };
    install(installer, call, outside, said)
}

/// [`run`] for a boundary a panic must not cross: a panic is a failure of the run, and the lock is let go as the run
/// unwinds. `installer` is the product's own lock, or a proof's.
pub fn contained(installer: &Installer, call: &Call, said: &mut dyn FnMut(&Line)) -> i32 {
    // The programs of a proof answer for themselves.
    let asks = installer.real().then_some(crate::questions::answer as Asks);
    contained_by(installer, call, asks, said)
}

/// [`contained_by`] for the archive's script, which waits for `event` before it lets go of a lock its own thread holds
/// ([`Installer::let_in`]).
pub fn handed(
    installer: &Installer,
    call: &Call,
    asks: Option<Asks>,
    event: &str,
    said: &mut dyn FnMut(&Line),
) -> i32 {
    let _held = installer.let_in(event);
    contained_by(installer, call, asks, said)
}

/// [`contained`], and who answers for the archive's core.
pub fn contained_by(
    installer: &Installer,
    call: &Call,
    asks: Option<Asks>,
    said: &mut dyn FnMut(&Line),
) -> i32 {
    // On this thread and no other: the lock belongs to it.
    car_machine::caught::catch(|| run(installer, call, asks, said)).unwrap_or(crate::FAILED)
}
