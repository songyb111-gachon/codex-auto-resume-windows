//! An archive put in its place by a process that has it unpacked: the setup programs, and the Dashboard of an installation
//! ([`place`]). It lies below the core: nothing here, and nothing it stands on, can hand a message on to a conversation.
#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::ffi::OsString;
use std::path::Path;
use std::time::Duration;

use car_deploy::cores::{Asked, Asks};
use car_deploy::entry::Call;
pub use car_deploy::transaction::Installer;
use car_platform::setup::answers::{Answers, Question};
use car_platform::spawn::Spawn;

use crate::handed::{PROGRESS_LINES, UPDATE, run_handed_after};
use crate::outside::OUTSIDE;

pub mod deploy;
mod engine;
pub mod handed;
pub mod installed;
pub mod outside;

/// Nothing could be done: no installer beside the program, a start Windows refused, an installation that failed.
pub const FAILED: i32 = 1;
/// The log the setup program keeps of what the installer printed, in the user's temporary folder: the folder it runs
/// from is deleted by the bootstrap once it ends.
pub const SETUP_LOG: &str = "CodexAutoResume-Setup.log";
/// The variable through which the bootstrap tells the installer which Dashboard waits for the update (its process
/// id): the installer's close step spares that window, and it closes itself once this program has ended.
pub const UPDATING_DASHBOARD: &str = "CODEX_AUTO_RESUME_UPDATING_DASHBOARD";

/// The questions of [`car_platform::setup::answers`], before an installation starts. `asks` answers for the archive's core;
/// without one it is started.
pub fn ask(root: &Path, home: Option<&Path>, update: bool, asks: Option<Asks>) -> Answers {
    let here = asks.map(|asks| move |word: &str| ask_word(asks, root, home, word));
    let question = Question {
        root,
        home,
        update,
        env: None,
        here: here.as_ref().map(|here| here as _),
    };
    question.ask(&|| false)
}

/// `word` asked for the archive at `root`, with this process's own variables: the code and the lines.
pub fn ask_word(asks: Asks, root: &Path, home: Option<&Path>, word: &str) -> Option<(i32, String)> {
    let environment: Vec<_> = std::env::vars_os().collect();
    let reply = asks(&Asked {
        app: &root.join("payload").join("app"),
        home,
        words: &[word.to_owned()],
        environment: &environment,
    })?;
    Some((reply.code, reply.out))
}

/// What `place` in an archive's setup-handover.json has to say: the layout this version knows how to put in its place
/// (scripts/build/rust_release.py, PLACE).
pub const LAYOUT: &str = "1";

pub(crate) const HOME: &str = "CODEX_AUTO_RESUME_PLUGIN_HOME";
pub(crate) const CORE: &str = r"app\bin\codex-auto-resume.exe";

/// An archive, unpacked and verified, and the home it goes to.
pub struct Archive<'a> {
    pub root: &'a Path,
    pub home: &'a Path,
    /// A person picked this version; otherwise it is the update of what is there.
    pub picked: bool,
    pub skip_startup: bool,
}

/// For the Dashboard of the home, on a thread of its own. No program of the archive starts before the home holds it: what an
/// installation asks of the archive's core is asked of the installed one ([`installed`]), and the first new program is the
/// new core where it stays, which the installation itself starts with the way back still open (car-deploy). The archive's
/// own setup program does the same work for every other updater, in a process that starts out of the temporary folder.
///
/// Every line goes to `said`, and the code is the installer's. `installer` is the product's own lock, or a proof's. `None`,
/// before anything was done or said: this is for the archive's own setup program. Inside an app installed as a package what
/// is registered would stay in that app, and an installation without its core has nobody to ask.
pub fn place(
    archive: &Archive<'_>,
    installer: &Installer,
    said: &mut dyn FnMut(&str),
) -> Option<i32> {
    let mut environment: Vec<(OsString, OsString)> = std::env::vars_os().collect();
    if not_here(outside::inside_an_app(&mut environment), archive.home) {
        return None;
    }
    let said = RefCell::new(said);
    let hear = |line: &str| (said.borrow_mut())(line);
    let mode = if archive.picked { "another" } else { "update" };
    let before = || {
        let asks = Some(installed::answer as Asks);
        let asked = ask(archive.root, Some(archive.home), true, asks).handed();
        let mut handed = asked.inspect_err(|lines| lines.iter().for_each(|line| hear(line)))?;
        handed.push((UPDATE.into(), mode.into()));
        Ok(handed)
    };
    let log = std::env::temp_dir().join(SETUP_LOG);
    let payload = archive.root.join("payload").join("app");
    Some(run_handed_after(
        before,
        &|environment, keep| {
            let call = Call {
                script: archive.root.join("install").join("install.ps1"),
                switches: switches(archive.skip_startup),
                environment: told(environment, archive.home),
            };
            let starts =
                |spawn: &Spawn, test: bool| engine::start(&payload, archive.home, spawn, test);
            deploy::contained(
                installer,
                &call,
                Some(installed::answer),
                &starts,
                &mut |line| {
                    keep(&line.text);
                    hear(&line.text);
                },
            )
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
