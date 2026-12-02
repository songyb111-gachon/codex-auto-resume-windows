//! The setup program (`codex-auto-resume-setup.exe`, car_bin::setup_main) and the link handler's windowless program
//! (`codex-auto-resume-link.exe`, car_bin::link_main), run as built (seat covinst, COVERAGE-unreached.md T3: neither had
//! a run). v0.6.26 has no entry point to diff them against - its setup was the C# window and Install.cmd, its link
//! handler the Python launcher - so these are Rust tests, by BRIDGE.md section 4 and the programs' own documents.
//!
//! Each program is copied into a scratch archive of its own. The installer the setup program runs is a stand-in
//! install.ps1 of this test (Windows PowerShell 5.1 runs it, as it runs the real one): it writes the switches it was
//! given and the folder it ran in, prints a line to each stream and ends with the code its folder names. Every start of
//! a program of ours (the Dashboard after setup, the link program's core) is refused by the launch guard
//! (CAR_NO_REAL_LAUNCH, a file here) and recorded, and every run has the other CAR_NO_REAL_* guards and the engine's
//! path at a missing file. Nothing reads or writes this PC's installation, registry or Start menu.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const NO_WINDOW: u32 = 0x0800_0000;
const STANDIN: &str = r#"param([switch]$Silent, [switch]$SkipStartup, [switch]$AllowEditionChange, [switch]$DeleteSavedAccounts)
$here = Split-Path -Parent $PSScriptRoot
$given = @()
if ($Silent) { $given += '-Silent' }
if ($SkipStartup) { $given += '-SkipStartup' }
if ($AllowEditionChange) { $given += '-AllowEditionChange' }
if ($DeleteSavedAccounts) { $given += '-DeleteSavedAccounts' }
Set-Content -LiteralPath (Join-Path $here 'given.txt') -Value (($given -join ' ') + '|' + (Get-Location).Path) -Encoding UTF8
[Console]::Out.WriteLine('installing into the scratch home')
[Console]::Error.WriteLine('one line on the error stream')
exit [int](Get-Content -LiteralPath (Join-Path $here 'code.txt'))
"#;

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!(
            "car-v0627-covinst-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|elapsed| elapsed.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&folder).expect("a scratch folder");
        Scratch(folder)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `program` copied to `<root>\payload\app\bin\<name>` (where the archive has it), with `install\install.ps1` beside
/// the payload when `installer` is true; the copy's path.
fn archive(root: &Path, program: &str, name: &str, installer: bool, code: i32) -> PathBuf {
    let bin = root.join("payload").join("app").join("bin");
    std::fs::create_dir_all(&bin).expect("the archive's bin folder");
    let copy = bin.join(name);
    std::fs::copy(program, &copy).expect("the program copied");
    if installer {
        std::fs::create_dir_all(root.join("install")).expect("the install folder");
        std::fs::write(root.join("install").join("install.ps1"), STANDIN).expect("install.ps1");
    }
    std::fs::write(root.join("code.txt"), code.to_string()).expect("code.txt");
    copy
}

/// The program at `path` with `words`, in a scratch environment of `scratch`: (code, launch record).
fn run(
    scratch: &Path,
    path: &Path,
    words: &[&str],
    change: &[(&str, Option<&str>)],
) -> (i32, String) {
    let record = scratch.join("launches.txt");
    let temp = scratch.join("temp");
    std::fs::create_dir_all(&temp).expect("a temp folder");
    let mut command = Command::new(path);
    command
        .args(words)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .env("TEMP", &temp)
        .env("TMP", &temp)
        .env("USERPROFILE", scratch.join("profile"))
        .env("LOCALAPPDATA", scratch.join("local"))
        .env("APPDATA", scratch.join("appdata"))
        .env("CODEX_HOME", scratch.join("codex"))
        .env("CODEX_AUTO_RESUME_HOME", scratch.join("home"))
        .env("CODEX_AUTO_RESUME_PLUGIN_HOME", scratch.join("home"))
        .env(
            "CODEX_AUTO_RESUME_CODEX_EXE",
            scratch.join("no-codex-here").join("codex.exe"),
        )
        .env("CAR_NO_REAL_LAUNCH", &record)
        .env("CAR_NO_REAL_POWER", scratch.join("power.txt"))
        .env("CAR_NO_REAL_TOAST", scratch.join("toasts.txt"))
        .env("CAR_NO_REAL_REGISTRY", scratch.join("hives"))
        .env("CAR_NO_POWER_ACTION", "1");
    for name in ["ENGINE", "PROCESSES", "SECRETS", "NETWORK", "IPC"] {
        command.env(format!("CAR_NO_REAL_{name}"), "1");
    }
    for (name, value) in change {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    let status = command.status().expect("the program ran");
    let launches = std::fs::read_to_string(&record).unwrap_or_default();
    let _ = std::fs::remove_file(&record);
    (status.code().unwrap_or(-1), launches)
}

const SETUP: &str = env!("CARGO_BIN_EXE_codex-auto-resume-setup");
const LINK: &str = env!("CARGO_BIN_EXE_codex-auto-resume-link");

#[test]
fn the_setup_program_refuses_what_it_does_not_take_before_running_anything() {
    let scratch = Scratch::new("setup-words");
    let program = archive(&scratch.0, SETUP, "codex-auto-resume-setup.exe", true, 0);
    for (words, want) in [
        (&[][..], car_bin::USAGE),
        (&["-Silent"][..], car_bin::USAGE),
        (&["-Handover"][..], car_bin::USAGE),
        (&["-Handover", "later"][..], car_bin::USAGE),
        (&["-Handover", "install", "-Unknown"][..], car_bin::USAGE),
        (
            &["-Handover", "install", "-Edition", "plain"][..],
            car_bin::USAGE,
        ),
        (
            &["-Handover", "install", "-Edition", "advanced", "-Silent"][..],
            car_bin::EDITION_REFUSED,
        ),
    ] {
        let (code, launches) = run(&scratch.0, &program, words, &[]);
        assert_eq!(code, want, "{words:?}");
        assert_eq!(launches, "", "{words:?}: nothing started");
        assert!(
            !scratch.0.join("given.txt").exists(),
            "{words:?}: the installer did not run"
        );
    }
}

#[test]
fn the_setup_program_runs_the_archives_installer_keeps_its_lines_and_ends_with_its_code() {
    let scratch = Scratch::new("setup-run");
    let program = archive(&scratch.0, SETUP, "codex-auto-resume-setup.exe", true, 7);
    let (code, launches) = run(
        &scratch.0,
        &program,
        &[
            "-handover",
            "UPDATE",
            "-Edition",
            "Standard",
            "-SkipStartup",
            "-DeleteSavedAccounts",
        ],
        &[],
    );
    assert_eq!(code, 7, "the installer's own code");
    assert_eq!(launches, "", "a failed install opens no Dashboard");
    let given = std::fs::read_to_string(scratch.0.join("given.txt")).expect("the installer ran");
    let given = given.trim_start_matches('\u{feff}').trim_end();
    assert_eq!(
        given,
        format!(
            "-Silent -SkipStartup -DeleteSavedAccounts|{}",
            scratch.0.display()
        ),
        "install.ps1's own switches, run in the archive's folder"
    );
    let log = std::fs::read_to_string(scratch.0.join("temp").join(car_bin::SETUP_LOG))
        .expect("the setup log in TEMP");
    let lines: Vec<&str> = log.lines().collect();
    assert!(lines.contains(&"installing into the scratch home"), "{log}");
    assert!(lines.contains(&"one line on the error stream"), "{log}");
    assert_eq!(
        lines.last(),
        Some(&"The installer ended with code 7."),
        "{log}"
    );
}

#[test]
fn the_setup_program_opens_the_new_dashboard_only_after_an_install_that_succeeded_and_was_not_silent()
 {
    let scratch = Scratch::new("setup-dashboard");
    let program = archive(&scratch.0, SETUP, "codex-auto-resume-setup.exe", true, 0);
    let home = scratch.0.join("home");
    // No Dashboard in the home: nothing to open.
    let (code, launches) = run(&scratch.0, &program, &["-Handover", "install"], &[]);
    assert_eq!((code, launches.as_str()), (0, ""));
    std::fs::create_dir_all(&home).expect("the home");
    let dashboard = home.join("CodexAutoResumeSettings.exe");
    std::fs::write(&dashboard, b"MZ").expect("a Dashboard file");
    let (code, launches) = run(
        &scratch.0,
        &program,
        &["-Handover", "another"],
        &[("CODEX_AUTO_RESUME_UPDATING_DASHBOARD", Some("4242"))],
    );
    assert_eq!(code, 0);
    assert_eq!(
        launches,
        format!("start\t{}\n", dashboard.display()),
        "the Dashboard, by its own file and no argument (refused by the launch guard)"
    );
    let (code, launches) = run(
        &scratch.0,
        &program,
        &["-Handover", "install", "-Silent"],
        &[],
    );
    assert_eq!((code, launches.as_str()), (0, ""), "silent: no Dashboard");
    // No home named: the profile's .codex-auto-resume, where there is no Dashboard.
    let (code, launches) = run(
        &scratch.0,
        &program,
        &["-Handover", "install"],
        &[("CODEX_AUTO_RESUME_PLUGIN_HOME", Some("  "))],
    );
    assert_eq!((code, launches.as_str()), (0, ""));
}

#[test]
fn the_setup_program_fails_with_one_where_nothing_can_be_run() {
    let scratch = Scratch::new("setup-nothing");
    // No install\install.ps1 four folders up.
    let program = archive(&scratch.0, SETUP, "codex-auto-resume-setup.exe", false, 0);
    let (code, launches) = run(&scratch.0, &program, &["-Handover", "install"], &[]);
    assert_eq!((code, launches.as_str()), (car_bin::FAILED, ""));
    // No Windows PowerShell by the system folder: SystemRoot and windir both gone, or empty.
    let other = Scratch::new("setup-no-system");
    let program = archive(&other.0, SETUP, "codex-auto-resume-setup.exe", true, 0);
    for change in [
        [("SystemRoot", None), ("windir", None)],
        [("SystemRoot", Some("")), ("windir", Some(""))],
        [
            ("SystemRoot", Some(r"Z:\no windows here")),
            ("windir", None),
        ],
    ] {
        let (code, launches) = run(&other.0, &program, &["-Handover", "install"], &change);
        assert_eq!(
            (code, launches.as_str()),
            (car_bin::FAILED, ""),
            "{change:?}"
        );
        assert!(!other.0.join("given.txt").exists(), "{change:?}");
    }
}

#[test]
fn the_link_program_starts_the_core_beside_it_with_its_words_or_ends_with_one() {
    let scratch = Scratch::new("link");
    let bin = scratch.0.join("app").join("bin");
    std::fs::create_dir_all(&bin).expect("the bin folder");
    let program = bin.join(car_bin::LINK_PROGRAM);
    std::fs::copy(LINK, &program).expect("the link program copied");
    // No core beside it: 1, and nothing started.
    let (code, launches) = run(
        &scratch.0,
        &program,
        &["activate", "codex-auto-resume:x"],
        &[],
    );
    assert_eq!((code, launches.as_str()), (1, ""));
    // A folder of the core's name is no core.
    std::fs::create_dir_all(bin.join("codex-auto-resume.exe")).expect("a folder");
    let (code, launches) = run(&scratch.0, &program, &["activate", "x"], &[]);
    assert_eq!((code, launches.as_str()), (1, ""));
    std::fs::remove_dir(bin.join("codex-auto-resume.exe")).expect("the folder gone");
    // The core beside it: started with the words as given (refused by the launch guard, so 1, as a start that failed).
    let core = bin.join("codex-auto-resume.exe");
    std::fs::write(&core, b"MZ").expect("a core file");
    let words = [
        "--home",
        r"C:\a home\with space",
        "activate",
        "codex-auto-resume:open?row=1&x=\"q\"",
    ];
    let (code, launches) = run(&scratch.0, &program, &words, &[]);
    assert_eq!(code, 1);
    let mut argv = vec![core.to_string_lossy().into_owned()];
    argv.extend(words.iter().map(|each| (*each).to_owned()));
    assert_eq!(
        launches,
        format!("start\t{}\n", car_platform::cmdline::list2cmdline(&argv))
    );
}
