//! Whether this run is inside an app installed as a package: the Codex app, Claude. What such a run registers Windows keeps
//! inside that app.

use std::ffi::OsString;

use car_platform::kernel::{HostState, host_app};

/// What a run that left an app's package marks its follower with (install.ps1's Resolve-OutsideRun, the bootstrap's).
pub(crate) const OUTSIDE: &str = "CODEX_AUTO_RESUME_OUTSIDE";

/// The app Windows takes this run for a part of - a parent of it is one installed as a package. None for a run that has
/// left one already; the mark goes no further than this run.
pub fn inside_an_app(environment: &mut Vec<(OsString, OsString)>) -> Option<String> {
    let mark = |name: &OsString| name.eq_ignore_ascii_case(OUTSIDE);
    let marked = environment
        .iter()
        .any(|(name, value)| mark(name) && value == "1");
    environment.retain(|(name, _)| !mark(name));
    if marked {
        return None;
    }
    let found = host_app(None, None);
    (found.state == HostState::Inside)
        .then(|| found.app.unwrap_or_else(|| "another app".to_owned()))
}
