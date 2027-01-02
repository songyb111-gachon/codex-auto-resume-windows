//! What the one-file Setup installs with: the same installation the archive's own setup program does, in the process the
//! person started. No program out of the temporary folder it unpacks into is started for it, and no PowerShell.
#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::path::Path;

use car_bin::deploy::{Asks, Call, Installer, Stream, contained_by};
use car_installer::own::{Given, Own, Work};

/// This program's installation, for car-installer's windows and its silent run.
pub const OWN: Own = Own { install, answers };

/// What Install.cmd says once its script has ended in anything but success, kept for whoever reads this program's lines.
const NOT_FINISHED: &[u8] = b"Installation did not finish. Read the messages above.\r\n";

fn install(given: &Given<'_>) -> Option<Work> {
    // Taking the installation away is the installed version's own work, which the script hands it to.
    if given
        .switches
        .iter()
        .any(|word| word.eq_ignore_ascii_case("-Uninstall"))
    {
        return None;
    }
    let mut environment: Vec<(OsString, OsString)> = given.environment.to_vec();
    // Inside an app installed as a package Windows would keep what is registered in that app. The script gets out.
    if car_bin::inside_an_app(&mut environment).is_some() {
        return None;
    }
    let (installer, asks) = lock()?;
    let call = Call {
        script: given.folder.join("install").join("install.ps1"),
        switches: given.switches.to_vec(),
        environment,
    };
    Some(Box::new(move |said| {
        let code = contained_by(&installer, &call, asks, &mut |line| {
            said(line.stream == Stream::Error, line.wire().as_bytes());
        });
        said(false, b"\r\n");
        if code != 0 {
            said(false, NOT_FINISHED);
        }
        code
    }))
}

fn answers(folder: &Path, word: &str) -> Option<(i32, String)> {
    let (_, asks) = lock()?;
    car_bin::questions::ask(asks?, folder, None, word)
}

/// The installer's own lock, and who answers for the archive's core.
#[cfg(not(feature = "proof"))]
fn lock() -> Option<(Installer, Option<Asks>)> {
    Some((
        Installer::default(),
        Some(car_bin::questions::answer as Asks),
    ))
}

/// A lock of the test's own. Without one its archive's Install.cmd, a stand-in, is what installs.
#[cfg(feature = "proof")]
fn lock() -> Option<(Installer, Option<Asks>)> {
    let name = std::env::var("CAR_PROOF_LOCK").ok()?;
    name.starts_with("Local\\car-double-").then(|| {
        let asks = std::env::var_os("CAR_PROOF_ANSWERS");
        (
            Installer::apart(&name),
            asks.map(|_| car_bin::questions::answer as Asks),
        )
    })
}
