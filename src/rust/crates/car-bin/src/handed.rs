//! The setup program's progress window during a handover (v0.6.27-beta.4):
//! the window's line
//! ([`progress_argv`]), the installation that hands it every line and keeps them in the setup log ([`run_handed`]), and the
//! pieces they share. [`crate::setup_main`] is its one caller.

use std::ffi::OsString;
use std::io::Write;
use std::path::Path;

use car_platform::spawn::{Spawn, Stream, SystemStarter};

use crate::answers::is_answer;
use crate::{FAILED, Handover};

/// The archive's window program, at the payload's root beside app\.
pub const WINDOW_PROGRAM: &str = "CodexAutoResumeSettings.exe";
/// The window program's switch for the setup's progress window (src/gui/InstallerFlow.cs, InstallerHandover.Switch).
pub const PROGRESS_SWITCH: &str = "--setup-progress";
/// This program's last line to the progress window: this and the installer's exit code (InstallerHandover.EndLine).
pub const PROGRESS_END: &str = "codex-auto-resume-setup: ended ";
/// The variable with which install.ps1 says how much of a step is done (`progress: <step> <done>/<total>`), set for
/// the installer where a window shows it (src/gui/InstallerFlow.cs, InstallerProgress.Variable): the bar moves on counts.
pub const PROGRESS_LINES: &str = "CODEX_AUTO_RESUME_PROGRESS_LINES";
/// What the Setup program's window alone says (src/setup/window/Setup.cs): that a person has just answered "Run at Windows
/// sign-in". This program asks nobody, so the installer never hears it from here.
pub const SIGN_IN_ANSWERED: &str = "CODEX_AUTO_RESUME_SETUP_SIGN_IN_ANSWERED";
/// How long the progress window may take to close itself after an install that ended well: it closes as its bar fills.
pub const WINDOW_CLOSES: std::time::Duration = std::time::Duration::from_secs(30);
/// How long a progress window that says the install did not finish is left for the person to read and close, before
/// this program ends it (that one process, by its own handle): nothing it started may outlive it, and v0.6.26's
/// Dashboard, which waits for this program, gives the whole update 20 minutes.
pub const WINDOW_READ: std::time::Duration = std::time::Duration::from_secs(300);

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

/// Whether `line` is one of install.ps1's counts for the window's bar (`progress: <step> <done>/<total>`), which the
/// window reads and the log leaves out, as the setup window has it (InstallerProgress.IsProgress). Pure.
pub fn is_progress_line(line: &str) -> bool {
    let Some(rest) = line.trim().strip_prefix("progress: ") else {
        return false;
    };
    let mut parts = rest.split(' ');
    let (Some(step), Some(count), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let Some((done, total)) = count.split_once('/') else {
        return false;
    };
    let whole = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    !step.is_empty()
        && step
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
        && whole(done)
        && whole(total)
        && matches!((done.parse::<u64>(), total.parse::<u64>()), (Ok(d), Ok(t)) if t > 0 && d <= t)
}

/// The lines for the progress window: a channel to a thread of its own that writes them, so a window that reads slowly
/// or not at all never holds the installation back. None where no window is shown.
type Feed = Option<std::sync::mpsc::Sender<String>>;

/// Where the run's lines go: the setup log, and the progress window where there is one.
struct Told {
    log: Option<std::fs::File>,
    feed: Feed,
}
impl Told {
    /// One line of the run. The window's counts ([`is_progress_line`]) go to the window alone.
    fn say(&mut self, line: &str) {
        self.show(line);
        if !is_progress_line(line) {
            self.keep(line);
        }
    }

    /// For the progress window, where one is shown: never waits.
    fn show(&self, line: &str) {
        if let Some(lines) = &self.feed {
            let _ = lines.send(line.to_owned());
        }
    }

    fn keep(&mut self, line: &str) {
        if let Some(file) = &mut self.log {
            let _ = writeln!(file, "{line}");
        }
    }
}

/// The installation itself: the variables it is asked with, and where each of its lines goes; its code.
pub type Installs<'a> = &'a dyn Fn(Vec<(OsString, OsString)>, &mut dyn FnMut(&str)) -> i32;

/// Installs with every line kept in `log` and - where `window` names a progress window ([`progress_argv`]), started in
/// `folder` - handed to that window as well, with [`PROGRESS_END`] and the code last; the code. The window is waited for
/// before this returns (`limits`: after a run that ended well, otherwise - [`WINDOW_CLOSES`] and [`WINDOW_READ`] for the
/// setup) and ended past that. A window that cannot be started, or stops reading, costs the installation nothing: it goes
/// on, logged as before.
pub fn run_handed(
    install: Installs<'_>,
    folder: &Path,
    log: &Path,
    window: Option<Vec<String>>,
    limits: (std::time::Duration, std::time::Duration),
) -> i32 {
    run_handed_after(|| Ok(Vec::new()), install, folder, log, window, limits)
}

pub(crate) const UPDATE: &str = "CODEX_AR_HANDOVER_UPDATE";

/// What is settled before the installation starts ([`crate::answers`]): the variables it is handed besides this
/// program's own, or the lines that end the run.
pub type Before = Result<Vec<(OsString, OsString)>, Vec<String>>;

/// [`run_handed`], with `before` asked once the progress window is up and before the installation starts. Where it
/// answers lines, they are the run's whole output - in the log and in the window, as the installation's own would be -
/// nothing is installed, and the run ends with [`FAILED`].
pub fn run_handed_after(
    before: impl FnOnce() -> Before,
    install: Installs<'_>,
    folder: &Path,
    log: &Path,
    window: Option<Vec<String>>,
    limits: (std::time::Duration, std::time::Duration),
) -> i32 {
    let mut told = Told {
        log: std::fs::File::create(log).ok(),
        feed: None,
    };
    let mut shown = window.and_then(|line| {
        let started = SystemStarter.start_listed(&Spawn::new(line).with_cwd(folder).with_streams(
            Stream::Piped,
            Stream::Null,
            Stream::Null,
        ));
        match started {
            Ok(child) => Some(child),
            Err(error) => {
                told.keep(&format!(
                    "The progress window could not be started: {error}"
                ));
                None
            }
        }
    });
    told.feed = shown
        .as_mut()
        .and_then(|child| child.stdin.take())
        .map(|pipe| {
            let (lines, read) = std::sync::mpsc::channel::<String>();
            // Ends with the channel, or where the window stops reading; never joined, so a window that hangs holds
            // nothing here but itself (ended below past its limit).
            std::thread::spawn(move || write_window(pipe, &read));
            lines
        });
    let code = match before() {
        Ok(handed) => {
            let code = install(environment(shown.is_some(), handed), &mut |line| {
                told.say(line);
            });
            told.keep(&format!("The installer ended with code {code}."));
            code
        }
        Err(lines) => {
            for line in &lines {
                told.show(line);
                told.keep(line);
            }
            FAILED
        }
    };
    if let Some(mut child) = shown {
        told.show(&format!("{PROGRESS_END}{code}"));
        told.feed = None;
        let limit = if code == 0 { limits.0 } else { limits.1 };
        if !matches!(child.wait_timeout(limit), Ok(Some(_))) {
            told.keep("The progress window was still open; it was closed.");
            let _ = child.kill();
            let _ = child.wait_timeout(std::time::Duration::from_secs(5));
        }
    }
    code
}

/// What the installation is asked with. With `counted`, it says its counts ([`PROGRESS_LINES`]). `handed` is what this
/// program answered for it: an answer that was in this program's own environment is not one.
fn environment(counted: bool, handed: Vec<(OsString, OsString)>) -> Vec<(OsString, OsString)> {
    let mut env: Vec<(OsString, OsString)> = std::env::vars_os()
        .filter(|(name, _)| {
            let name = name.to_string_lossy();
            !is_answer(&name)
                && !name.eq_ignore_ascii_case(UPDATE)
                && !name.eq_ignore_ascii_case(SIGN_IN_ANSWERED)
                && !(counted && name.eq_ignore_ascii_case(PROGRESS_LINES))
        })
        .collect();
    if counted {
        env.push((PROGRESS_LINES.into(), "1".into()));
    }
    env.extend(handed);
    env
}

/// The progress window's writer: each line, UTF-8, until the channel ends (then the pipe closes, and the window reads
/// its end) or the window stops reading.
fn write_window(mut pipe: std::process::ChildStdin, read: &std::sync::mpsc::Receiver<String>) {
    let _ = car_machine::caught::catch(|| {
        for line in read.iter() {
            if writeln!(pipe, "{line}").is_err() || pipe.flush().is_err() {
                return;
            }
        }
    });
}
