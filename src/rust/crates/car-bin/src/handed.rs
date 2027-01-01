//! The line of the setup program's progress window during a handover; what runs the installation and hands that window its
//! lines is car-place's.

use std::path::Path;

pub use car_place::handed::*;

use crate::Handover;

/// The progress window's line (v0.6.27-beta.4:
/// during a handover the person saw no window of this program's): the archive's window program,
/// `<root>\payload\CodexAutoResumeSettings.exe`, with [`PROGRESS_SWITCH`] and the handover's mode. None for `-Silent`
/// (no person in front of it), without a mode, or where the archive carries no window program. Pure but for the one
/// file it looks for.
pub fn progress_argv(root: &Path, handover: &Handover) -> Option<Vec<String>> {
    if handover.silent {
        return None;
    }
    let mode = handover.mode.as_deref()?;
    let program = root.join("payload").join(WINDOW_PROGRAM);
    program.is_file().then(|| {
        vec![
            program.to_string_lossy().into_owned(),
            PROGRESS_SWITCH.to_owned(),
            mode.to_owned(),
        ]
    })
}
