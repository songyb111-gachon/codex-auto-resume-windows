//! `car-setup-proof.exe`: the setup program for proofs, never shipped (rust_release.py names what it copies). It stands
//! at `payload\app\bin\codex-auto-resume-setup.exe` of a scratch archive and is the setup program in everything but the
//! installation itself, which must not take this PC's own lock or write this person's own registry:
//!
//! - where CAR_PROOF_LOCK names a lock of a test's own (`Local\car-double-...`), it is the same installation under that lock;
//! - otherwise it is the `install\install.ps1` of that archive, a stand-in the test wrote, in Windows PowerShell.
#![windows_subsystem = "windows"]

use car_bin::deploy::{Asks, Call, Installer, Line, contained_by, handed};

const LOCK: &str = "CAR_PROOF_LOCK";
/// The edition it stands for, where it is not the standard one.
const EDITION: &str = "CAR_PROOF_EDITION";
/// Set where the archive's core is not to be started for its answers, as in the product.
const ANSWERS: &str = "CAR_PROOF_ANSWERS";

fn installs(call: &Call, said: &mut dyn FnMut(&str)) -> i32 {
    match std::env::var(LOCK) {
        Ok(lock) if lock.starts_with("Local\\car-double-") => {
            contained_by(&Installer::apart(&lock), call, asks(), &mut |line| {
                said(&line.text)
            })
        }
        _ => car_bin::outside::by_script(call, said).unwrap_or(car_bin::FAILED),
    }
}

/// For an archive's own script there is no stand-in: the script is the one that starts this.
fn scripted(call: &Call, event: &str, said: &mut dyn FnMut(&Line)) -> i32 {
    match std::env::var(LOCK) {
        Ok(lock) if lock.starts_with("Local\\car-double-") => {
            handed(&Installer::apart(&lock), call, asks(), event, said)
        }
        _ => car_bin::FAILED,
    }
}

/// The setup program's own answers, where the test asks for them; otherwise the stand-in core of the archive is started.
fn asks() -> Option<Asks> {
    std::env::var_os(ANSWERS).map(|_| car_bin::questions::answer as Asks)
}

fn main() {
    std::process::exit(car_machine::caught::catch(setup).unwrap_or(car_bin::FAILED));
}

fn setup() -> i32 {
    let edition = std::env::var(EDITION).unwrap_or_else(|_| "standard".into());
    let own = car_bin::Own {
        install: installs,
        script: scripted,
        // A proof stays in the process tree of its test.
        outside: |_, _| None,
        asks: asks(),
    };
    car_bin::setup_by(&edition, &car_bin::arguments(), own)
}
