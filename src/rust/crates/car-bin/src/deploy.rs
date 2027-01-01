//! The installation from beginning to end ([`car_place::deploy`]), with what stands above it: the start of an engine that
//! holds its image, and the questions answered here. The archive's setup program comes here in its own process,
//! handed over ([`crate::setup_main`]) or started by `install\install.ps1` ([`crate::script`]), and so does the one-file
//! Setup.

pub use car_deploy::cores::Asks;
pub use car_deploy::entry::{Call, inside, print};
pub use car_deploy::output::{Line, Stream};
pub use car_deploy::transaction::Installer;

/// The installation, for a boundary a panic must not cross. `installer` is the product's own lock, or a proof's.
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
    let starts = &car_control::start_engine_here;
    car_place::deploy::contained(installer, call, asks, starts, said)
}
