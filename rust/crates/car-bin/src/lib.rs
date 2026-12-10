//! car-bin: the shared half of the binaries, so the other edition's build can reuse it (seat S5.2).
//!
//! The core's library: [`roles::main_with`] is `codex-auto-resume.exe`'s dispatcher once it is the core - the bridge
//! (`bridge`), the MCP server (`mcp`), `plugin_setup.py`'s commands ([`setup`]) and the command line ([`cli`]), every
//! word parsed as the reference's argparse parses it ([`argparse`] over the tag's own tables, `parsers_gen.rs`). The
//! advanced edition's binary passes its own [`Role`]s to [`main_with`]: the role registry seam (P7-DESIGN). car-harness's
//! `car-core-stub` (the CODEX_AR_CORE=rust shim) and `car-core-world` (the legacy shapes' diff) run it today.
//!
//! `codex-auto-resume.exe` is the real core, [`main_with`]`(&[])` (S6.2b). The **stub core** ([`core_main`]) is a binary
//! of its own, `car-core-proof.exe`, for the release's proofs alone: every command is refused with [`NOT_PORTED`], and
//! where [`TEST_CORE`] names a program the stub hands every command to it (the test double of `tests/install_double.py`)
//! and ends with its code. The proofs - the installer proofs and `rust_legacy_bootstraps.check_entry` - put the stub at
//! `app\bin\codex-auto-resume.exe` of their scratch installations, never the real core: the real core's `setup` writes
//! the Run value, the AUMID and the link handler through car-platform, and no scratch home redirects HKCU (Integration
//! 8 kept the stub as the core for that reason). The stub is never shipped (rust_release.py copies only the core, and
//! refuses a core that carries the test forward and is not the stub).
//!
//! `codex-auto-resume-setup.exe` is the setup program v0.6.26's bootstrap hands a Rust archive over to (BRIDGE.md
//! section 4, [`setup_main`]): it runs the archive's own `install\install.ps1` - the installer every route ends in -
//! with no window of any kind, waits for it, keeps what it printed in a log, and ends with its code.

use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use car_platform::pwsh;
use car_platform::spawn::{Spawn, Stream, SystemStarter};

pub mod argparse;
pub mod cli;
pub mod launcher;
#[rustfmt::skip]
pub mod parsers_gen;
pub mod roles;
pub mod seam;
pub mod setup;
pub mod uris;

pub use roles::{Role, main_for, main_with};

/// The code a command that is not ported yet ends with (as `car-core-stub` and the shim lane answer it).
pub const NOT_PORTED: i32 = 3;

/// The program the stub core hands every command to, where it is set: the installer proofs' test double (S8.2).
pub const TEST_CORE: &str = "CODEX_AUTO_RESUME_TEST_CORE";
/// An argument put before the command's words (the double's script, when [`TEST_CORE`] is an interpreter).
pub const TEST_CORE_SCRIPT: &str = "CODEX_AUTO_RESUME_TEST_CORE_SCRIPT";
/// Set for the double: the stub core that handed the command on (the payload's copy, or the installation's).
pub const TEST_CORE_EXE: &str = "CODEX_AUTO_RESUME_TEST_CORE_EXE";

/// `codex-auto-resume.exe <words>`: the test double's answer where [`TEST_CORE`] names one; otherwise one line on
/// standard error naming the words, then [`NOT_PORTED`].
pub fn core_stub(words: &[String]) -> i32 {
    if let Some(code) = test_double(words) {
        return code;
    }
    say(&format!(
        "codex-auto-resume: `{}` is not ported yet (stub core); nothing was done",
        words.join(" ")
    ));
    NOT_PORTED
}

/// The whole of `codex-auto-resume.exe`'s `main`: a panic is caught (D15) and ends with 1.
pub fn core_main() -> i32 {
    std::panic::set_hook(Box::new(|_| {}));
    // A thread with the stack for a deeply nested document (car_machine::stack): the panic it ends with is caught here.
    std::panic::catch_unwind(|| car_machine::stack::run_deep(|| core_stub(&arguments())))
        .unwrap_or(1)
}

/// The command handed to the test double, waited for, its code answered; `None` where no double is named.
fn test_double(words: &[String]) -> Option<i32> {
    let program = std::env::var_os(TEST_CORE).filter(|value| !value.is_empty())?;
    let program = PathBuf::from(program);
    if !program.is_file() {
        say(&format!(
            "codex-auto-resume: {TEST_CORE} names {}, which is not a file; nothing was done",
            program.display()
        ));
        return Some(1);
    }
    let mut argv = vec![program.to_string_lossy().into_owned()];
    if let Some(script) = std::env::var_os(TEST_CORE_SCRIPT).filter(|value| !value.is_empty()) {
        argv.push(script.to_string_lossy().into_owned());
    }
    argv.extend(words.iter().cloned());
    let mut env: Vec<(OsString, OsString)> = std::env::vars_os()
        .filter(|(name, _)| !name.to_string_lossy().eq_ignore_ascii_case(TEST_CORE_EXE))
        .collect();
    if let Ok(me) = std::env::current_exe() {
        env.push((TEST_CORE_EXE.into(), me.into_os_string()));
    }
    let spawn = Spawn::new(argv)
        .with_env(env)
        .with_streams(Stream::Own, Stream::Own, Stream::Own);
    match SystemStarter.start_listed(&spawn) {
        Ok(mut child) => Some(
            child
                .wait()
                .ok()
                .and_then(|status| status.code())
                .unwrap_or(1),
        ),
        Err(error) => {
            say(&format!(
                "codex-auto-resume: the test double could not be started: {error}"
            ));
            Some(1)
        }
    }
}

/// install.ps1's code for an edition change nobody asked for (`$EDITION_CHANGE_REFUSED`), which the setup program
/// also ends with when it is handed an edition other than its own (BRIDGE.md section 4).
pub const EDITION_REFUSED: i32 = 14;
/// Words the setup program does not take (argparse's code: "no such command" to whoever reads it).
pub const USAGE: i32 = 2;
/// Nothing could be run: no installer beside the program, no Windows PowerShell, a start Windows refused.
pub const FAILED: i32 = 1;
/// The log the setup program keeps of what the installer printed, in the user's temporary folder: the folder it runs
/// from is deleted by the bootstrap once it ends (BRIDGE.md section 4).
pub const SETUP_LOG: &str = "CodexAutoResume-Setup.log";

/// What the setup program was handed (BRIDGE.md section 3), in install.ps1's own words.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Handover {
    /// `update`, `another` or `install`; `None` where no `-Handover` was given.
    pub mode: Option<String>,
    /// `standard` or `advanced`, where `-Edition` was given.
    pub edition: Option<String>,
    pub skip_startup: bool,
    pub allow_edition_change: bool,
    pub delete_saved_accounts: bool,
    /// The setup program's own: no Dashboard opened at the end (a caller with no person in front of it).
    pub silent: bool,
}

/// The words as BRIDGE.md section 3 gives them: `-Handover update|another|install -Edition standard|advanced
/// [-SkipStartup] [-AllowEditionChange] [-DeleteSavedAccounts]`, and `-Silent`. Names and values are read without
/// regard to case, as PowerShell reads a script's parameters; anything else is refused.
pub fn parse_setup(words: &[String]) -> Result<Handover, String> {
    let mut handover = Handover::default();
    let mut index = 0;
    while index < words.len() {
        let word = words[index].to_ascii_lowercase();
        match word.as_str() {
            "-handover" | "-edition" => {
                let Some(value) = words.get(index + 1) else {
                    return Err(format!("{} needs a value", words[index]));
                };
                let value = value.to_ascii_lowercase();
                if word == "-handover" {
                    if !matches!(value.as_str(), "update" | "another" | "install") {
                        return Err(format!(
                            "-Handover takes update, another or install, not {value}"
                        ));
                    }
                    handover.mode = Some(value);
                } else {
                    if !matches!(value.as_str(), "standard" | "advanced") {
                        return Err(format!("-Edition takes standard or advanced, not {value}"));
                    }
                    handover.edition = Some(value);
                }
                index += 2;
                continue;
            }
            "-skipstartup" => handover.skip_startup = true,
            "-alloweditionchange" => handover.allow_edition_change = true,
            "-deletesavedaccounts" => handover.delete_saved_accounts = true,
            "-silent" => handover.silent = true,
            _ => {
                return Err(format!("{} is not a word this program takes", words[index]));
            }
        }
        index += 1;
    }
    Ok(handover)
}

/// install.ps1's arguments for `handover`, after `-File <install.ps1>`: install.ps1's own switches, as today's setup
/// program passes them to Install.cmd, and `-Silent`, since nothing here can answer a question.
pub fn installer_switches(handover: &Handover) -> Vec<String> {
    let mut switches = vec!["-Silent".to_string()];
    if handover.skip_startup {
        switches.push("-SkipStartup".into());
    }
    if handover.allow_edition_change {
        switches.push("-AllowEditionChange".into());
    }
    if handover.delete_saved_accounts {
        switches.push("-DeleteSavedAccounts".into());
    }
    switches
}

/// The archive this setup program came in: `<root>\payload\app\bin\codex-auto-resume-setup.exe`, so four folders up,
/// where `install\install.ps1` must be.
pub fn archive_root(program: &Path) -> Option<PathBuf> {
    let root = program.parent()?.parent()?.parent()?.parent()?;
    root.join("install")
        .join("install.ps1")
        .is_file()
        .then(|| root.to_path_buf())
}

/// Windows PowerShell 5.1, by the system folder: never a `powershell` found on PATH.
fn powershell() -> Option<PathBuf> {
    let system = std::env::var_os("SystemRoot")
        .or_else(|| std::env::var_os("windir"))
        .filter(|value| !value.is_empty())?;
    let path = pwsh::under(PathBuf::from(system));
    path.is_file().then_some(path)
}

/// The installation home, as install.ps1 reads it: CODEX_AUTO_RESUME_PLUGIN_HOME where it is set, else
/// `.codex-auto-resume` in the profile.
fn install_home() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("CODEX_AUTO_RESUME_PLUGIN_HOME")
        && !home.to_string_lossy().trim().is_empty()
    {
        return Some(PathBuf::from(home));
    }
    std::env::var_os("USERPROFILE")
        .filter(|value| !value.is_empty())
        .map(|profile| PathBuf::from(profile).join(".codex-auto-resume"))
}

/// `codex-auto-resume-setup.exe <words>` (BRIDGE.md section 4), for `edition`, the edition this program was built for.
///
/// Handed over (`-Handover`), it takes the person's yes as given and runs the archive's own installer,
/// `install\install.ps1`, with install.ps1's switches: the installer takes the install lock
/// (`Local\CodexAutoResume.Install`) itself, stops the watcher, closes this installation's Dashboards but the one
/// CODEX_AUTO_RESUME_UPDATING_DASHBOARD names, keeps the state, refuses an edition change without -AllowEditionChange
/// (14), and ends with 0 only when it installed. This program waits for it - so nothing it leaves running runs from
/// the folder the bootstrap deletes - and ends with its code; at the end of an install that succeeded it opens the
/// new Dashboard, as today's setup window does. An `-Edition` other than its own ends with 14 before anything is run.
/// Without `-Handover` nothing is run (the window that would ask first is P6's). While it installs, the archive's window
/// program shows how far it is (v0.6.27-beta.4, decision 5: [`progress_argv`], [`run_handed`]); `-Silent` shows none.
pub fn setup_main(edition: &str, words: &[String]) -> i32 {
    std::panic::set_hook(Box::new(|_| {}));
    let (edition, words) = (edition.to_owned(), words.to_vec());
    std::panic::catch_unwind(|| car_machine::stack::run_deep(move || setup(&edition, &words)))
        .unwrap_or(FAILED)
}

fn setup(edition: &str, words: &[String]) -> i32 {
    let handover = match parse_setup(words) {
        Ok(handover) => handover,
        Err(_) => return USAGE,
    };
    if handover.mode.is_none() {
        return USAGE;
    }
    if handover
        .edition
        .as_deref()
        .is_some_and(|asked| asked != edition)
    {
        return EDITION_REFUSED;
    }
    let Some(root) = std::env::current_exe()
        .ok()
        .and_then(|program| archive_root(&program))
    else {
        return FAILED;
    };
    let Some(powershell) = powershell() else {
        return FAILED;
    };
    let installer = root.join("install").join("install.ps1");
    let log = std::env::temp_dir().join(SETUP_LOG);
    let window = progress_argv(&root, &handover);
    let code = run_handed(
        installer_argv(&powershell, &installer, &handover),
        &root,
        &log,
        window,
        (WINDOW_CLOSES, WINDOW_READ),
    );
    if code == 0 && !handover.silent {
        open_dashboard();
    }
    code
}

/// The installer's line: Windows PowerShell by its full path, `-File <install.ps1>` and install.ps1's switches.
fn installer_argv(powershell: &Path, installer: &Path, handover: &Handover) -> Vec<String> {
    let switches = installer_switches(handover);
    let arguments: Vec<&str> = switches.iter().map(String::as_str).collect();
    let line = pwsh::Switches {
        no_logo: true,
        non_interactive: true,
    };
    pwsh::argv(
        &powershell.to_string_lossy(),
        line,
        pwsh::Run::File(&installer.to_string_lossy(), &arguments),
    )
}

/// The archive's window program, at the payload's root beside app\ (BRIDGE.md section 1).
pub const WINDOW_PROGRAM: &str = "CodexAutoResumeSettings.exe";
/// The window program's switch for the setup's progress window (gui/InstallerFlow.cs, InstallerHandover.Switch).
pub const PROGRESS_SWITCH: &str = "--setup-progress";
/// This program's last line to the progress window: this and the installer's exit code (InstallerHandover.EndLine).
pub const PROGRESS_END: &str = "codex-auto-resume-setup: ended ";
/// The variable with which install.ps1 says how much of a step is done (`progress: <step> <done>/<total>`), set for
/// the installer where a window shows it (gui/InstallerFlow.cs, InstallerProgress.Variable): the bar moves on counts.
pub const PROGRESS_LINES: &str = "CODEX_AUTO_RESUME_PROGRESS_LINES";
/// How long the progress window may take to close itself after an install that ended well: it closes as its bar fills.
pub const WINDOW_CLOSES: std::time::Duration = std::time::Duration::from_secs(30);
/// How long a progress window that says the install did not finish is left for the person to read and close, before
/// this program ends it (that one process, by its own handle): nothing it started may outlive it, and v0.6.26's
/// Dashboard, which waits for this program, gives the whole update 20 minutes.
pub const WINDOW_READ: std::time::Duration = std::time::Duration::from_secs(300);

/// The progress window's line (v0.6.27-beta.4, the maintainer's decision 5 of 2026-12-10; the beta's live acceptance,
/// finding 2: during a handover the person saw no window of this program's): the archive's window program,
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

type Sink = Arc<Mutex<Option<std::fs::File>>>;
/// The lines for the progress window: a channel to a thread of its own that writes them, so a window that reads slowly
/// or not at all never holds the installer's output (and so the installer) back. None where no window is shown.
type Feed = Option<std::sync::mpsc::Sender<String>>;

/// Runs the installer (`argv`, in `folder`) with its two streams kept, line by line, in `log`, and - where `window`
/// names a progress window ([`progress_argv`]) - handed to that window as well, with [`PROGRESS_END`] and the code
/// last; its exit code, or [`FAILED`]. The window is waited for before this returns (`limits`: after a run that ended
/// well, otherwise - [`WINDOW_CLOSES`] and [`WINDOW_READ`] for the setup) and ended past that. A window that cannot be
/// started, or stops reading, costs the installation nothing: it goes on, logged as before.
pub fn run_handed(
    argv: Vec<String>,
    folder: &Path,
    log: &Path,
    window: Option<Vec<String>>,
    limits: (std::time::Duration, std::time::Duration),
) -> i32 {
    let sink: Sink = Arc::new(Mutex::new(std::fs::File::create(log).ok()));
    let mut shown = window.and_then(|line| {
        let started = SystemStarter.start_listed(&Spawn::new(line).with_cwd(folder).with_streams(
            Stream::Piped,
            Stream::Null,
            Stream::Null,
        ));
        match started {
            Ok(child) => Some(child),
            Err(error) => {
                keep(
                    &sink,
                    &format!("The progress window could not be started: {error}"),
                );
                None
            }
        }
    });
    let feed: Feed = shown
        .as_mut()
        .and_then(|child| child.stdin.take())
        .map(|pipe| {
            let (lines, read) = std::sync::mpsc::channel::<String>();
            // Ends with the channel, or where the window stops reading; never joined, so a window that hangs holds
            // nothing here but itself (ended below past its limit).
            std::thread::spawn(move || write_window(pipe, &read));
            lines
        });
    let code = run_logged(argv, folder, &sink, &feed, shown.is_some());
    if let Some(mut child) = shown {
        tell(&feed, &format!("{PROGRESS_END}{code}"));
        drop(feed);
        let limit = if code == 0 { limits.0 } else { limits.1 };
        if !matches!(child.wait_timeout(limit), Ok(Some(_))) {
            keep(&sink, "The progress window was still open; it was closed.");
            let _ = child.kill();
            let _ = child.wait_timeout(std::time::Duration::from_secs(5));
        }
    }
    code
}

/// Runs the installer with its two streams kept, line by line, in the log `sink` and handed to the window's `feed`;
/// its exit code, or [`FAILED`]. With `counted`, install.ps1 is asked for its counts ([`PROGRESS_LINES`]).
fn run_logged(argv: Vec<String>, folder: &Path, sink: &Sink, feed: &Feed, counted: bool) -> i32 {
    let mut spawn =
        Spawn::new(argv)
            .with_cwd(folder)
            .with_streams(Stream::Null, Stream::Piped, Stream::Piped);
    if counted {
        let mut env: Vec<(OsString, OsString)> = std::env::vars_os()
            .filter(|(name, _)| !name.to_string_lossy().eq_ignore_ascii_case(PROGRESS_LINES))
            .collect();
        env.push((PROGRESS_LINES.into(), "1".into()));
        spawn = spawn.with_env(env);
    }
    let mut child = match SystemStarter.start_listed(&spawn) {
        Ok(child) => child,
        Err(error) => {
            keep(
                sink,
                &format!("The installer could not be started: {error}"),
            );
            return FAILED;
        }
    };
    let streams: Vec<Box<dyn Read + Send>> = [
        child
            .stdout
            .take()
            .map(|out| Box::new(out) as Box<dyn Read + Send>),
        child
            .stderr
            .take()
            .map(|err| Box::new(err) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .flatten()
    .collect();
    let readers: Vec<_> = streams
        .into_iter()
        .map(|stream| {
            let sink = Arc::clone(sink);
            let feed = feed.clone();
            std::thread::spawn(move || kept_lines(stream, &sink, &feed))
        })
        .collect();
    let code = child
        .wait()
        .ok()
        .and_then(|status| status.code())
        .unwrap_or(FAILED);
    for reader in readers {
        let _ = reader.join();
    }
    keep(sink, &format!("The installer ended with code {code}."));
    code
}

/// Each line of one of the installer's streams into the log and to the progress window (D15): a panic in the reading
/// ends that stream's logging quietly, and the setup still answers the installer's code. The window's counts
/// ([`is_progress_line`]) go to the window alone.
fn kept_lines(stream: Box<dyn Read + Send>, sink: &Sink, feed: &Feed) {
    let _ = car_machine::caught::catch(|| {
        for line in BufReader::new(stream).split(b'\n').map_while(Result::ok) {
            let line = String::from_utf8_lossy(&line);
            let line = line.trim_end_matches('\r');
            tell(feed, line);
            if !is_progress_line(line) {
                keep(sink, line);
            }
        }
    });
}

/// One line for the progress window, where one is shown: never waits.
fn tell(feed: &Feed, line: &str) {
    if let Some(lines) = feed {
        let _ = lines.send(line.to_owned());
    }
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

fn keep(sink: &Sink, line: &str) {
    if let Ok(mut guard) = sink.lock()
        && let Some(file) = guard.as_mut()
    {
        let _ = writeln!(file, "{line}");
    }
}

/// The Dashboard of the installation just made, opened as today's setup window opens it at its end: by its own file
/// in the installation, with no argument. A Dashboard that cannot be opened is no failure of the install.
/// The page the Dashboard that started the update stood on (gui/DashboardMaintenance.cs, PageArgument and
/// UpdatingPageVariable), handed to this program through the bootstrap's environment (v0.6.27-beta.4, beta.3's live
/// acceptance W5 note 12). An update started by v0.6.26 or older names none.
pub const UPDATING_PAGE: &str = "CODEX_AUTO_RESUME_UPDATING_PAGE";

/// The Dashboard's pages a new window may be opened on - install.ps1's Open-ClosedDashboard words, the advanced
/// edition's two included (a standard window ignores them).
const DASHBOARD_PAGES: [&str; 8] = [
    "overview",
    "pending",
    "history",
    "statistics",
    "diagnostics",
    "settings",
    "advanced",
    "chat",
];

/// `--page=<name>` for a page [`UPDATING_PAGE`] names, exactly as the window spells it; `None` for anything else, and the
/// new window opens on the Overview as it always did. Pure.
pub fn page_word(value: &str) -> Option<String> {
    DASHBOARD_PAGES
        .contains(&value)
        .then(|| format!("--page={value}"))
}

fn open_dashboard() {
    let Some(home) = install_home() else {
        return;
    };
    let dashboard = home.join("CodexAutoResumeSettings.exe");
    if !dashboard.is_file() {
        return;
    }
    // The waiting Dashboard's process id is the bootstrap's word to the installer, and the page it stood on this
    // program's: neither is the new window's.
    let mut page = None;
    let env: Vec<(OsString, OsString)> = std::env::vars_os()
        .filter(|(name, value)| {
            let name = name.to_string_lossy();
            if name.eq_ignore_ascii_case(UPDATING_PAGE) {
                page = page_word(&value.to_string_lossy());
                return false;
            }
            !name.eq_ignore_ascii_case("CODEX_AUTO_RESUME_UPDATING_DASHBOARD")
        })
        .collect();
    let mut argv = vec![dashboard.to_string_lossy().into_owned()];
    argv.extend(page);
    let spawn = Spawn::new(argv).with_env(env).with_cwd(home);
    // Detached: the window outlives this program and inherits none of its caller's pipes (review install2 B1, the
    // audit of every start that outlives its caller).
    let _ = SystemStarter.start_detached(&spawn, false);
}

/// One line to stderr, or nothing where it cannot be written: never a panic.
fn say(line: &str) {
    let mut stderr = std::io::stderr().lock();
    let _ = writeln!(stderr, "{line}");
    let _ = stderr.flush();
}

/// This process's arguments after the program, as text (lossy where one is not Unicode).
/// The link handler's windowless program's file name, beside the core in app\bin.
pub const LINK_PROGRAM: &str = "codex-auto-resume-link.exe";

/// `codex-auto-resume-link.exe`'s whole run: `codex-auto-resume.exe` beside it, with `words`, its three streams on NUL
/// and no window (`CREATE_NO_WINDOW`, which every start of ours carries), waited for; its exit code - or 1 where it is
/// not there or cannot be started, as a missing program ends (car-legacy's rule). A panic ends with 1 (D15).
pub fn link_main(words: &[String]) -> i32 {
    std::panic::set_hook(Box::new(|_| {}));
    let words = words.to_vec();
    std::panic::catch_unwind(move || {
        let Some(core) = std::env::current_exe()
            .ok()
            .and_then(|program| {
                program
                    .parent()
                    .map(|folder| folder.join("codex-auto-resume.exe"))
            })
            .filter(|core| core.is_file())
        else {
            return 1;
        };
        let mut argv = vec![core.to_string_lossy().into_owned()];
        argv.extend(words);
        let mut spawn = Spawn::new(argv);
        if let Some(folder) = core.parent() {
            spawn = spawn.with_cwd(folder);
        }
        match SystemStarter.start_detached(&spawn, false) {
            Ok(mut child) => child.wait().unwrap_or(1),
            Err(_) => 1,
        }
    })
    .unwrap_or(1)
}

pub fn arguments() -> Vec<String> {
    std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<String> {
        text.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn the_updating_page_is_passed_on_only_as_a_page_of_the_window() {
        assert_eq!(page_word("pending").as_deref(), Some("--page=pending"));
        assert_eq!(page_word("advanced").as_deref(), Some("--page=advanced"));
        for refused in [
            "",
            "Pending",
            "pending ",
            "--page=pending",
            "pending --maximized",
            "repair",
        ] {
            assert_eq!(page_word(refused), None, "{refused:?}");
        }
    }

    #[test]
    fn the_bridge_words_are_read_as_install_ps1_reads_its_switches() {
        let handover = parse_setup(&words(
            "-Handover another -Edition advanced -SkipStartup -AllowEditionChange -DeleteSavedAccounts",
        ))
        .unwrap();
        assert_eq!(handover.mode.as_deref(), Some("another"));
        assert_eq!(handover.edition.as_deref(), Some("advanced"));
        assert!(
            handover.skip_startup
                && handover.allow_edition_change
                && handover.delete_saved_accounts
        );
        assert_eq!(
            installer_switches(&handover),
            words("-Silent -SkipStartup -AllowEditionChange -DeleteSavedAccounts")
        );
        let plain = parse_setup(&words("-handover UPDATE -edition Standard")).unwrap();
        assert_eq!(
            (plain.mode.as_deref(), plain.edition.as_deref()),
            (Some("update"), Some("standard"))
        );
        assert_eq!(installer_switches(&plain), words("-Silent"));
    }

    /// Seat f6one (STANDARDS F6): the setup program's line, pinned as it was before the one builder took it over.
    #[test]
    fn the_installer_line_is_the_one_it_was() {
        let shell = Path::new(r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe");
        let installer = Path::new(r"C:\Example Archive\install\install.ps1");
        let handover = parse_setup(&words(
            "-Handover update -Edition standard -SkipStartup -DeleteSavedAccounts",
        ))
        .unwrap();
        assert_eq!(
            installer_argv(shell, installer, &handover),
            [
                r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                r"C:\Example Archive\install\install.ps1",
                "-Silent",
                "-SkipStartup",
                "-DeleteSavedAccounts",
            ]
        );
        let plain = parse_setup(&words("-Handover install")).unwrap();
        assert_eq!(
            installer_argv(shell, installer, &plain)[1..],
            [
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
                r"C:\Example Archive\install\install.ps1",
                "-Silent",
            ]
        );
    }

    /// The setup program's PowerShell: under SystemRoot where it is set, and only a file that is there.
    #[test]
    fn the_setup_shell_is_under_the_system_folder() {
        let root = std::env::var_os("SystemRoot").expect("SystemRoot is set on Windows");
        let want = PathBuf::from(root)
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe");
        assert_eq!(powershell(), want.is_file().then_some(want));
    }

    #[test]
    fn anything_else_is_refused() {
        for given in [
            "-Handover",
            "-Handover later",
            "-Edition other",
            "-Force",
            "update",
            "-Handover update -Edition",
        ] {
            assert!(parse_setup(&words(given)).is_err(), "{given}");
        }
    }

    #[test]
    fn another_edition_ends_with_fourteen_and_no_handover_with_two_before_anything_runs() {
        assert_eq!(
            setup("standard", &words("-Handover update -Edition advanced")),
            EDITION_REFUSED
        );
        assert_eq!(setup("advanced", &words("-Edition advanced")), USAGE);
        assert_eq!(setup("standard", &words("-Handover nope")), USAGE);
    }

    /// A stream that panics at its first read.
    struct Panicking;

    impl Read for Panicking {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            panic!("IndexError: a read that fails")
        }
    }

    /// D15: an installer stream whose reading panics ends its logging quietly, on a thread that joins clean.
    #[test]
    fn an_installer_stream_that_panics_ends_its_logging_quietly() {
        let sink: Sink = Arc::new(Mutex::new(None));
        let reader = std::thread::spawn(move || kept_lines(Box::new(Panicking), &sink, &None));
        assert!(reader.join().is_ok(), "the reader's panic was not caught");
    }

    #[test]
    fn the_archive_root_is_four_folders_up_where_its_installer_is() {
        let base = std::env::temp_dir().join(format!("car-bin-root-{}", std::process::id()));
        let program = base
            .join("payload")
            .join("app")
            .join("bin")
            .join("codex-auto-resume-setup.exe");
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        assert_eq!(archive_root(&program), None);
        std::fs::create_dir_all(base.join("install")).unwrap();
        std::fs::write(base.join("install").join("install.ps1"), b"#").unwrap();
        assert_eq!(archive_root(&program), Some(base.clone()));
        let _ = std::fs::remove_dir_all(&base);
    }
}
