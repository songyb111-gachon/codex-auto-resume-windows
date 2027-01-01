//! An archive put in its place by the installation that is there: the Dashboard of the home calls this on a thread of its
//! own, and no program of the archive starts before the home holds it. Its first one is the new core where it stays, which
//! the installation itself starts with the way back still open (car-deploy). The archive's own setup program does the same
//! work for every other updater, in a process that starts out of the temporary folder ([`crate::setup_main`]).

use std::cell::RefCell;
use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

use crate::deploy::{self, Asks, Call, Installer};
use crate::handed::{PROGRESS_LINES, UPDATE, run_handed_after};
use crate::outside::OUTSIDE;
use crate::{SETUP_LOG, UPDATING_DASHBOARD, answers};

/// What `place` in an archive's setup-handover.json has to say: the layout this version knows how to put in its place
/// (scripts/build/rust_release.py, PLACE).
pub const LAYOUT: &str = "1";

const HOME: &str = "CODEX_AUTO_RESUME_PLUGIN_HOME";
const CORE: &str = r"app\bin\codex-auto-resume.exe";

/// The archive, unpacked and verified, and the home it goes to.
pub struct Archive<'a> {
    pub root: &'a Path,
    pub home: &'a Path,
    /// A person picked this version; otherwise it is the update of what is there.
    pub picked: bool,
    pub skip_startup: bool,
}

/// Whose lock it is done under, and who answers for the archive's core: the product's own, or a proof's.
pub struct With {
    pub installer: Installer,
    pub asks: Option<Asks>,
}
impl Default for With {
    fn default() -> Self {
        Self {
            installer: Installer::default(),
            asks: Some(crate::questions::answer),
        }
    }
}

/// Every line goes to `said`, and the code is the installer's. `None`, before anything was done or said: this is for the
/// archive's own setup program. Inside an app installed as a package what is registered would stay in that app, and an
/// installation without its core would be asked to stop its watcher by the archive's.
pub fn place(archive: &Archive<'_>, with: With, said: &mut dyn FnMut(&str)) -> Option<i32> {
    let mut environment: Vec<(OsString, OsString)> = std::env::vars_os().collect();
    if not_here(crate::inside_an_app(&mut environment), archive.home) {
        return None;
    }
    let said = RefCell::new(said);
    let hear = |line: &str| (said.borrow_mut())(line);
    let mode = if archive.picked { "another" } else { "update" };
    let before = || {
        let asked = answers::ask(archive.root, Some(archive.home), true, with.asks).handed();
        let mut handed = asked.inspect_err(|lines| lines.iter().for_each(|line| hear(line)))?;
        handed.push((UPDATE.into(), mode.into()));
        Ok(handed)
    };
    let log = std::env::temp_dir().join(SETUP_LOG);
    Some(run_handed_after(
        before,
        &|environment, keep| {
            let call = Call {
                script: archive.root.join("install").join("install.ps1"),
                switches: switches(archive.skip_startup),
                environment: told(environment, archive.home),
            };
            deploy::contained_by(&with.installer, &call, with.asks, &mut |line| {
                keep(&line.text);
                hear(&line.text);
            })
        },
        archive.root,
        &log,
        None,
        (Duration::ZERO, Duration::ZERO),
    ))
}

fn not_here(app: Option<String>, home: &Path) -> bool {
    app.is_some() || !home.join(CORE).is_file()
}

fn switches(skip_startup: bool) -> Vec<String> {
    let skip = skip_startup.then_some("-SkipStartup");
    ["-Silent"]
        .into_iter()
        .chain(skip)
        .map(str::to_owned)
        .collect()
}

/// The variables a setup program is started with for an update, and the counts for the window that reads the lines.
fn told(environment: Vec<(OsString, OsString)>, home: &Path) -> Vec<(OsString, OsString)> {
    let own: [(&str, OsString); 3] = [
        (HOME, home.as_os_str().to_owned()),
        (UPDATING_DASHBOARD, std::process::id().to_string().into()),
        (PROGRESS_LINES, "1".into()),
    ];
    environment
        .into_iter()
        .filter(|(name, _)| {
            !name.eq_ignore_ascii_case(OUTSIDE)
                && !own.iter().any(|(each, _)| name.eq_ignore_ascii_case(each))
        })
        .chain(own.iter().map(|(name, value)| (name.into(), value.clone())))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inside_an_app_and_without_its_core_an_installation_leaves_it_to_the_setup_program() {
        let home = std::env::temp_dir().join(format!("car-place-home-{}", std::process::id()));
        let core = home.join(CORE);
        assert!(not_here(None, &home));
        std::fs::create_dir_all(core.parent().unwrap()).unwrap();
        std::fs::write(&core, "core").unwrap();
        assert!(!not_here(None, &home));
        assert!(not_here(Some("another app".to_owned()), &home));
        std::fs::remove_dir_all(&home).unwrap();
    }
}
