//! The installation from beginning to end, with what stands above car-deploy handed to it: the store's read-only look at
//! a database, and the start of an engine that holds its image. Both callers of `install\install.ps1` come here: a
//! program that is asked in a process of its own, and a library asked on the thread of a script that holds the lock.
//!
//! Nothing that ships calls it yet.

use std::path::PathBuf;

pub use car_deploy::entry::print;
use car_deploy::entry::{Call, Outside, install};
pub use car_deploy::output::{Line, Stream};
use car_deploy::plugin::transport::Native;
pub use car_deploy::transaction::Installer;

/// `script`, the archive's own `install\install.ps1`, asked with `switches` in this process's environment. Every line
/// goes to `said`; the code is the script's.
pub fn run(
    installer: &Installer,
    script: PathBuf,
    switches: Vec<String>,
    said: &mut dyn FnMut(&Line),
) -> i32 {
    let call = Call {
        script,
        switches,
        environment: std::env::vars_os().collect(),
    };
    let outside = Outside {
        reads: car_store::pick::readable,
        codex: Native(car_control::start_engine_here),
    };
    install(installer, &call, outside, said)
}

/// [`run`] under the product's own lock, for a boundary a panic must not cross: a panic is a failure of the run, and
/// the lock is let go as the run unwinds.
pub fn guarded(script: PathBuf, switches: Vec<String>, said: &mut dyn FnMut(&Line)) -> i32 {
    contained(&Installer::default(), script, switches, said)
}

/// [`guarded`] under another lock than the product's: a proof's.
pub fn contained(
    installer: &Installer,
    script: PathBuf,
    switches: Vec<String>,
    said: &mut dyn FnMut(&Line),
) -> i32 {
    // On this thread and no other: the lock belongs to it.
    car_machine::caught::catch(|| run(installer, script, switches, said)).unwrap_or(crate::FAILED)
}
