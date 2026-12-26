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

/// Record the removal before Run or the data goes. Only once this is durable
/// can it supersede the record of an earlier, interrupted installation.
fn note_removal(paths: &Paths, keep_state: bool) -> Result<(), CliError> {
    if paths.owns_home() != Ok(true) {
        return Ok(());
    }
    let root = Path::new(&paths.home);
    let note = root.join(".codex-auto-resume-removing");
    let failed = |error: std::io::Error| CliError(error.to_string());
    if !note.is_file() || car_config::paths::is_link(&note.to_string_lossy()) {
        let mut file = std::fs::File::create_new(&note).map_err(failed)?;
        let text = if keep_state {
            "An uninstall of Codex Auto Resume is under way here.\r\n"
        } else {
            "purge\r\n"
        };
        file.write_all(text.as_bytes()).map_err(failed)?;
        file.sync_all().map_err(failed)?;
    }
    let pending = root.join(".codex-auto-resume-installing");
    if pending.is_file() && !car_config::paths::is_link(&pending.to_string_lossy()) {
        std::fs::remove_file(pending).map_err(failed)?;
    }
    Ok(())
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
    if keep_entry {
        note_removal(paths, keep_state)?;
    }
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
    if keep_state && (value.is_some() || keep_entry) {
        note_sign_in(paths, value.is_some());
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

/// The archive may be the opposite edition. Once app/src is gone there is
/// no installed edition to report: keep the last uninstall's note.
pub(crate) fn removed_edition(
    machine: &crate::cli::Machine,
    paths: &Paths,
    keep_entry: bool,
) -> Option<car_policy::plug::Edition> {
    if !keep_entry {
        return Some(crate::cli::edition_running(machine));
    }
    let src = Path::new(&paths.home).join("app/src");
    src.join("codex_auto_resume")
        .is_dir()
        .then(|| car_policy::plug::edition::name(&src))
}

/// A Dashboard repair does not run install.ps1. Put the saved uninstaller back
/// before register checks for it, and only for the same interrupted pick.
pub(crate) fn restore_uninstaller(home: &Path, version: &str) {
    use car_machine::json::{Value, from_str};
    use car_platform::addremove;

    let kept = addremove::kept_script(home);
    let record = home.join(".codex-auto-resume-pick.json");
    let copy = home.join(".codex-auto-resume-pick-uninstaller.ps1");
    let Some(folder) = kept.parent() else { return };
    if version.is_empty()
        || version == "unknown"
        || kept.exists()
        || !record.is_file()
        || !copy.is_file()
        || [home, folder, &record, &copy]
            .iter()
            .any(|path| car_config::paths::is_link(&path.to_string_lossy()))
    {
        return;
    }
    let Ok(text) = std::fs::read_to_string(record) else {
        return;
    };
    let Ok(Value::Object(pick)) = from_str(&text) else {
        return;
    };
    if pick.get("installed") != Some(&Value::from(version))
        || !matches!(pick.get("stopped"), Some(Value::Bool(_)))
        || !matches!(pick.get("before"), Some(Value::Array(_)))
    {
        return;
    }
    if !folder.exists() && std::fs::create_dir(folder).is_err() {
        return;
    }
    if let Ok(bytes) = std::fs::read(copy)
        && let Ok(mut file) = std::fs::File::create_new(&kept)
        && file.write_all(&bytes).is_err()
    {
        drop(file);
        let _ = std::fs::remove_file(kept);
    }
}
