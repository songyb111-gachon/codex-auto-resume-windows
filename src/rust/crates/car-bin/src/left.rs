//! What an uninstall reads and leaves in the installation's `config` folder, beside car-config's own list of files.

use std::io::Write;
use std::path::Path;

use car_config::Paths;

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

/// Before the Run value goes: that this installation did start at sign-in, on disk. install.ps1 writes the choice down
/// from what this uninstall says once it has ended, so a restart in between lost it, and the uninstall run again found no
/// value and wrote `off` (REV-INST-10). Where it cannot be written, that is what happens still.
pub fn note_starts_at_sign_in(paths: &Paths) {
    let path = in_state_dir(paths, SIGN_IN_LEFT);
    if !paths.owns(&paths.state_dir)
        || car_config::paths::is_link(&path)
        || !paths.confined(&paths.state_dir)
    {
        return;
    }
    let _ = std::fs::File::create(&path).and_then(|mut file| {
        file.write_all(b"on\r\n")?;
        file.sync_all()
    });
}
