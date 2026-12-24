//! An installation whose edition changes: the new edition's plug is told which one it replaces, once it can be.
//!
//! Told twice by an installer that enters the advanced edition over advanced settings kept from before, and the same
//! both times. First by `enter-edition`, which install.ps1 asks of the archive's own core before it moves a file: from
//! the moment the advanced files are in place the sign-in value starts them, and features left armed would run in a PC
//! restarted before setup (REV-INST-2, REV-INST-3, REV-INST-4). Then by `install --edition-from`, as in v0.6.26.

use std::io::Read;

use car_config::Paths;

use crate::cli::{CliError, Io, Machine};
use crate::setup::{EXIT_ERROR, EXIT_OK, runtime_home};

/// The plug of `paths` told that this edition replaces `previous`: this edition's name, and whether it is another one.
/// A plug that could not be loaded refuses the change rather than leaving it half made.
pub fn tell(
    machine: &Machine,
    paths: &Paths,
    previous: &str,
) -> Result<(&'static str, bool), CliError> {
    let plug = machine.plugs.get(paths);
    let held = plug.held();
    if let Some(reason) = held.damaged() {
        return Err(CliError(format!(
            "the advanced package could not be loaded ({}); the edition change was not completed",
            reason.as_str()
        )));
    }
    let edition = held.edition().as_str();
    if edition == previous {
        return Ok((edition, false));
    }
    let told = car_policy::plug::Edition::parse(previous).map(|from| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| held.edition_changed(from)))
    });
    if !matches!(told, Some(Ok(Ok(())))) {
        return Err(CliError(format!(
            "the {edition} edition could not be set up after the change"
        )));
    }
    Ok((edition, true))
}

/// `enter-edition <previous>`: [`tell`] for the runtime home alone, before any of this edition's files are in it. No
/// registration is written, no watcher is asked for and no note is taken away: `setup` follows and does those.
pub fn enter(machine: &Machine, argv: &[String], io: &mut Io, _stdin: &mut dyn Read) -> i32 {
    let [previous] = argv else {
        io.warn("usage: codex-auto-resume enter-edition EDITION");
        return 2;
    };
    match entered(machine, previous) {
        Ok(edition) => {
            io.say(&format!("entered: {edition}"));
            EXIT_OK
        }
        Err(CliError(message)) => {
            io.warn(&format!("error: {message}"));
            EXIT_ERROR
        }
    }
}

fn entered(machine: &Machine, previous: &str) -> Result<&'static str, CliError> {
    let home = runtime_home(machine)?;
    let paths = machine.paths(Some(&home)).map_err(CliError)?;
    if !matches!(paths.owns_home(), Ok(true)) {
        return Err(CliError(format!("{home} is not this program's")));
    }
    tell(machine, &paths, previous).map(|(edition, _)| edition)
}
