//! What an uninstall reads and leaves in the installation's `config` folder, beside car-config's own list of files.

use std::io::Write;
use std::path::Path;

use crate::cli::{CliError, Io};
use car_config::Paths;
use car_control::host::Host;

/// The state on its way back after another version could not be installed (scripts/bootstrap.ps1
/// `Restore-AfterFailedPick`): the whole recovery history, and left there where a restart ended that. A purge takes it
/// with the state itself (REV-INST-7).
const RESTORING: &str = "state.sqlite.restoring";
/// The start at sign-in as the uninstall found it: install.ps1 `Save-SignInLeft`, src/gui/InstallerFlow.cs `SignInLeftAt`.
const SIGN_IN_LEFT: &str = "sign-in-left.txt";

fn in_state_dir(paths: &Paths, name: &str) -> String {
    Path::new(&paths.state_dir)
        .join(name)
        .to_string_lossy()
        .into_owned()
}

/// The files a purge removes besides `owned_state_files()`, under the same proof.
pub fn also_owned(paths: &Paths) -> Vec<String> {
    if !paths.owns(&paths.state_dir) {
        return Vec::new();
    }
    vec![in_state_dir(paths, RESTORING)]
}

/// Save-SignInLeft cannot run if the machine restarts before control returns to setup.
/// An absent Run value on a retry must never overwrite an earlier `on` (REV-INST-10).
fn note_sign_in(paths: &Paths, on: bool) {
    let path = in_state_dir(paths, SIGN_IN_LEFT);
    if !paths.owns(&paths.state_dir)
        || car_config::paths::is_link(&path)
        || !paths.confined(&paths.state_dir)
    {
        return;
    }
    let opened = if on {
        std::fs::File::create(&path)
    } else {
        std::fs::File::create_new(&path)
    };
    let _ = opened.and_then(|mut file| {
        file.write_all(if on { b"on\r\n" } else { b"off\r\n" })?;
        file.sync_all()
    });
}

/// install.ps1's Write-RemovalFile, before the Run value goes. Setup recognizes the kept-data
/// reinstall even while the entire app tree is still present. Never replace an existing entry.
fn note_removal(paths: &Paths) {
    if paths.owns_home() != Ok(true) {
        return;
    }
    let note = Path::new(&paths.home).join(".codex-auto-resume-removing");
    let _ = std::fs::File::create_new(note).and_then(|mut file| {
        file.write_all(b"An uninstall of Codex Auto Resume is under way here.\r\n")?;
        file.sync_all()
    });
}

/// The installer keeps the Add or remove programs entry until the last step. Only that
/// uninstall needs the root note. A plain CLI uninstall does not remove the app tree.
pub(crate) fn remove_startup(
    host: &dyn Host,
    paths: &Paths,
    keep_state: bool,
    keep_entry: bool,
    io: &mut Io,
    removed: &mut Vec<String>,
) -> Result<Option<String>, CliError> {
    let value = match host.startup_read() {
        Ok(value) => value,
        Err(raised) => {
            io.say(&format!("warning: {}", raised.message));
            return Ok(None);
        }
    };
    if value
        .as_ref()
        .is_some_and(|value| !car_platform::startup::belongs_to(value, &paths.home))
    {
        return Ok(value);
    }
    if keep_state {
        if value.is_some() || keep_entry {
            note_sign_in(paths, value.is_some());
        }
        if keep_entry {
            note_removal(paths);
        }
    }
    if value.is_some()
        && host
            .startup_uninstall()
            .map_err(|raised| CliError(raised.message))?
    {
        removed.push("login autostart value".to_owned());
    }
    Ok(None)
}
