//! Seat covhost: the three small programs of car-bin's library that no test ran - `codex-auto-resume-setup.exe`
//! (`setup_main`: `run_logged`, `keep`, `powershell`, `install_home`, `open_dashboard`), `codex-auto-resume-link.exe`
//! (`link_main`) and the proof core `car-core-proof.exe` (`core_main`, `test_double`). None has a v0.6.26 entry point to
//! diff against: the setup program and the link program are new in the Rust line (BRIDGE.md section 4, review install2
//! note 3) and the proof core stands in for the tag's test double, so each is held to its own documented rule here.
//!
//! Every program is a copy of the built one in a scratch folder laid out as the archive or the installation lays it
//! out; every run names a scratch TEMP, profile and installation home, so nothing reaches this PC's install. The
//! installer is a scratch `install.ps1` of the test's own. A start that would outlive its caller (the Dashboard after
//! setup, the link program's core) runs under `CAR_NO_REAL_LAUNCH` naming a scratch record - refused and written there,
//! never started - except the one link run that starts a scratch copy of the proof core on purpose, as car-platform's
//! own start tests run without that guard.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const LAUNCH: &str = "CAR_NO_REAL_LAUNCH";

/// A fresh scratch folder of this test's own.
fn scratch(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos());
    let folder = std::env::temp_dir().join(format!(
        "car-covhost-{label}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&folder).expect("a scratch folder");
    folder
}

fn copy_program(built: &str, to: &Path) {
    std::fs::create_dir_all(to.parent().expect("a folder")).expect("the program's folder");
    std::fs::copy(built, to).expect("a copy of the built program");
}

fn powershell() -> PathBuf {
    let system = std::env::var_os("SystemRoot").expect("SystemRoot");
    PathBuf::from(system).join(r"System32\WindowsPowerShell\v1.0\powershell.exe")
}

/// The archive's layout: `<root>\payload\app\bin\codex-auto-resume-setup.exe` and `<root>\install\install.ps1`
/// (`script`, or none). The setup program's path.
fn archive(root: &Path, script: Option<&str>) -> PathBuf {
    let program = root.join(r"payload\app\bin\codex-auto-resume-setup.exe");
    copy_program(env!("CARGO_BIN_EXE_codex-auto-resume-setup"), &program);
    if let Some(script) = script {
        let install = root.join("install");
        std::fs::create_dir_all(&install).expect("install");
        std::fs::write(install.join("install.ps1"), script).expect("install.ps1");
    }
    program
}

/// A command for `program` with every per-user place in `root`: TEMP/TMP, the profile, the installation home.
fn sealed(program: &Path, root: &Path) -> Command {
    let temp = root.join("temp");
    let profile = root.join("profile");
    let home = root.join("home");
    for folder in [&temp, &profile, &home] {
        std::fs::create_dir_all(folder).expect("a scratch place");
    }
    let mut command = Command::new(program);
    command
        .env("TEMP", &temp)
        .env("TMP", &temp)
        .env("USERPROFILE", &profile)
        .env("CODEX_AUTO_RESUME_PLUGIN_HOME", &home)
        .env(LAUNCH, root.join("launch.txt"))
        .env_remove("CODEX_AUTO_RESUME_TEST_CORE")
        .env_remove("CODEX_AUTO_RESUME_TEST_CORE_SCRIPT");
    command
}

fn code_of(command: &mut Command) -> i32 {
    command
        .status()
        .expect("the program ran")
        .code()
        .expect("an exit code")
}

fn text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

const PRINTS: &str = "Write-Output 'out one'\r\nWrite-Output 'out two'\r\n[Console]::Error.WriteLine('err one')\r\nexit 7\r\n";
const SUCCEEDS: &str = "Write-Output 'installed'\r\nexit 0\r\n";

#[test]
fn setup_runs_the_archives_installer_and_keeps_what_it_printed() {
    let root = scratch("setup-log");
    let program = archive(&root, Some(PRINTS));
    let code = code_of(sealed(&program, &root).args([
        "-Handover",
        "install",
        "-Edition",
        "standard",
        "-Silent",
    ]));
    assert_eq!(code, 7, "the installer's own code");
    let log = text(&root.join(r"temp\CodexAutoResume-Setup.log"));
    let lines: Vec<&str> = log.lines().collect();
    for line in ["out one", "out two", "err one"] {
        assert!(lines.contains(&line), "{line:?} kept, in {log:?}");
    }
    assert_eq!(
        lines.last(),
        Some(&"The installer ended with code 7."),
        "{log:?}"
    );
    assert_eq!(
        lines.len(),
        4,
        "every line once, no carriage return left: {log:?}"
    );
    assert!(!log.contains('\r'));
    // A failed install opens no Dashboard, even without -Silent.
    std::fs::write(root.join(r"home\CodexAutoResumeSettings.exe"), b"MZ").expect("a Dashboard");
    let code = code_of(sealed(&program, &root).args(["-Handover", "update"]));
    assert_eq!(code, 7);
    assert_eq!(
        text(&root.join("launch.txt")),
        "",
        "no Dashboard after a failure"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn setup_opens_the_new_dashboard_after_an_install_that_succeeded() {
    let root = scratch("setup-dashboard");
    let program = archive(&root, Some(SUCCEEDS));
    // No Dashboard in the installation: nothing is started, the install still succeeded.
    let code = code_of(sealed(&program, &root).args(["-Handover", "another"]));
    assert_eq!(code, 0);
    assert_eq!(text(&root.join("launch.txt")), "");
    // The installation's Dashboard, by its own file, with no argument (refused and recorded by the launch guard).
    let dashboard = root.join(r"home\CodexAutoResumeSettings.exe");
    std::fs::write(&dashboard, b"MZ").expect("a Dashboard");
    let code = code_of(
        sealed(&program, &root)
            .args([
                "-HANDOVER",
                "Install",
                "-edition",
                "STANDARD",
                "-SkipStartup",
            ])
            .env("CODEX_AUTO_RESUME_UPDATING_DASHBOARD", "4242"),
    );
    assert_eq!(code, 0);
    assert_eq!(
        text(&root.join("launch.txt")),
        format!("start\t{}\n", dashboard.display())
    );
    // -Silent: no Dashboard.
    let code = code_of(sealed(&program, &root).args(["-Handover", "install", "-Silent"]));
    assert_eq!(code, 0);
    assert_eq!(text(&root.join("launch.txt")).lines().count(), 1);
    let log = text(&root.join(r"temp\CodexAutoResume-Setup.log"));
    assert_eq!(log, "installed\nThe installer ended with code 0.\n");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn setup_finds_the_installation_in_the_profile_where_no_home_is_named() {
    let root = scratch("setup-profile");
    let program = archive(&root, Some(SUCCEEDS));
    let dashboard = root.join(r"profile\.codex-auto-resume\CodexAutoResumeSettings.exe");
    std::fs::create_dir_all(dashboard.parent().expect("a folder")).expect("the profile's home");
    std::fs::write(&dashboard, b"MZ").expect("a Dashboard");
    // A home named by blanks is no home: the profile's `.codex-auto-resume`.
    let code = code_of(
        sealed(&program, &root)
            .args(["-Handover", "install"])
            .env("CODEX_AUTO_RESUME_PLUGIN_HOME", "  "),
    );
    assert_eq!(code, 0);
    assert_eq!(
        text(&root.join("launch.txt")),
        format!("start\t{}\n", dashboard.display())
    );
    // No profile and no home: nowhere to look, nothing started.
    let code = code_of(
        sealed(&program, &root)
            .args(["-Handover", "install"])
            .env_remove("CODEX_AUTO_RESUME_PLUGIN_HOME")
            .env("USERPROFILE", ""),
    );
    assert_eq!(code, 0);
    assert_eq!(text(&root.join("launch.txt")).lines().count(), 1);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn setup_refuses_before_it_runs_anything() {
    let root = scratch("setup-refusals");
    let program = archive(&root, Some(SUCCEEDS));
    let cases: [(&[&str], i32); 8] = [
        (&[], 2),
        (&["-Edition", "standard"], 2),
        (&["-Handover"], 2),
        (&["-Handover", "repair"], 2),
        (&["-Handover", "install", "-Edition", "pro"], 2),
        (&["-Handover", "install", "-Quiet"], 2),
        (&["-Handover", "install", "-Edition", "advanced"], 14),
        (
            &["-Handover", "update", "-Edition", "Advanced", "-Silent"],
            14,
        ),
    ];
    for (words, expected) in cases {
        let code = code_of(sealed(&program, &root).args(words));
        assert_eq!(code, expected, "{words:?}");
    }
    assert!(
        !root.join(r"temp\CodexAutoResume-Setup.log").exists(),
        "nothing ran"
    );
    // Windows PowerShell is found by the system folder alone: SystemRoot where it is set (an empty one is none, and
    // windir is not asked then), else windir, else nothing (1, and no installer run: no log).
    let log = root.join(r"temp\CodexAutoResume-Setup.log");
    let code = code_of(
        sealed(&program, &root)
            .args(["-Handover", "install", "-Silent"])
            .env("SystemRoot", "")
            .env(
                "windir",
                std::env::var_os("SystemRoot").expect("SystemRoot"),
            ),
    );
    assert_eq!(code, 1, "an empty SystemRoot is no system folder");
    assert!(!log.exists());
    sealed(&program, &root)
        .args(["-Handover", "install", "-Silent"])
        .env_remove("SystemRoot")
        .env(
            "windir",
            std::env::var_os("SystemRoot").expect("SystemRoot"),
        )
        .status()
        .expect("ran");
    assert!(
        text(&log).contains("The installer ended with code"),
        "windir in SystemRoot's place: the installer ran"
    );
    std::fs::remove_file(&log).expect("the log");
    let code = code_of(
        sealed(&program, &root)
            .args(["-Handover", "install", "-Silent"])
            .env_remove("SystemRoot")
            .env("windir", ""),
    );
    assert_eq!(code, 1, "no system folder: no PowerShell");
    let code = code_of(
        sealed(&program, &root)
            .args(["-Handover", "install", "-Silent"])
            .env("SystemRoot", root.join("nowhere"))
            .env_remove("windir"),
    );
    assert_eq!(code, 1, "a system folder with no PowerShell");
    assert!(!log.exists());
    // Out of the archive's layout (no install\install.ps1 four folders up): 1, nothing run.
    let flat = scratch("setup-flat");
    let lone = flat.join("codex-auto-resume-setup.exe");
    copy_program(env!("CARGO_BIN_EXE_codex-auto-resume-setup"), &lone);
    assert_eq!(
        code_of(sealed(&lone, &flat).args(["-Handover", "install"])),
        1
    );
    let bare = scratch("setup-bare");
    let program = archive(&bare, None);
    assert_eq!(
        code_of(sealed(&program, &bare).args(["-Handover", "install"])),
        1
    );
    for folder in [root, flat, bare] {
        let _ = std::fs::remove_dir_all(folder);
    }
}

/// The proof core's test double as a recorder: Windows PowerShell running `& { ... }` over the words it is handed,
/// writing them (and the program the double was handed by) to `marker` and ending with 5.
fn recorder(marker: &Path) -> String {
    format!(
        "& {{ Set-Content -LiteralPath '{}' -Value (($args -join '|') + '#' + [IO.Path]::GetFileName($env:CODEX_AUTO_RESUME_TEST_CORE_EXE)) -Encoding Ascii; exit 5 }}",
        marker.display()
    )
}

#[test]
fn the_link_program_hands_its_words_to_the_core_beside_it() {
    let root = scratch("link");
    let bin = root.join(r"app\bin");
    let link = bin.join("codex-auto-resume-link.exe");
    copy_program(env!("CARGO_BIN_EXE_codex-auto-resume-link"), &link);
    // No core beside it: 1, nothing started.
    assert_eq!(code_of(sealed(&link, &root).args(["activate", "x"])), 1);
    assert_eq!(text(&root.join("launch.txt")), "");
    // A core beside it, under the launch guard: refused (1) and recorded with the words.
    let core = bin.join("codex-auto-resume.exe");
    copy_program(env!("CARGO_BIN_EXE_car-core-proof"), &core);
    assert_eq!(
        code_of(sealed(&link, &root).args(["activate", "two words"])),
        1
    );
    assert_eq!(
        text(&root.join("launch.txt")),
        format!("start\t{} activate \"two words\"\n", core.display())
    );
    // Started on purpose (this one run without the launch guard): the scratch proof core, whose test double records
    // the words and ends with 5 - the link program's own code.
    let marker = root.join("marker.txt");
    let code = code_of(
        sealed(&link, &root)
            .args(["activate", "row"])
            .env_remove(LAUNCH)
            .env("CODEX_AUTO_RESUME_TEST_CORE", powershell())
            .env("CODEX_AUTO_RESUME_TEST_CORE_SCRIPT", recorder(&marker)),
    );
    assert_eq!(code, 5);
    assert_eq!(
        text(&marker).trim_end(),
        "activate|row#codex-auto-resume.exe"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn the_proof_core_answers_through_its_test_double_or_refuses() {
    let root = scratch("proof");
    let proof = root.join("codex-auto-resume.exe");
    copy_program(env!("CARGO_BIN_EXE_car-core-proof"), &proof);
    // No double: one line naming the words, and NOT_PORTED.
    let out = sealed(&proof, &root)
        .args(["status", "--json"])
        .output()
        .expect("ran");
    assert_eq!(out.status.code(), Some(3));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr).replace("\r\n", "\n"),
        "codex-auto-resume: `status --json` is not ported yet (stub core); nothing was done\n"
    );
    // A double that is not a file: 1, and why.
    let out = sealed(&proof, &root)
        .arg("status")
        .env("CODEX_AUTO_RESUME_TEST_CORE", root.join("missing.exe"))
        .output()
        .expect("ran");
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("which is not a file; nothing was done"));
    // A double that is a file: its code, the words after its script, TEST_CORE_EXE naming the proof core.
    let marker = root.join("marker.txt");
    let code = code_of(
        sealed(&proof, &root)
            .args(["install", "now"])
            .env("CODEX_AUTO_RESUME_TEST_CORE", powershell())
            .env("CODEX_AUTO_RESUME_TEST_CORE_SCRIPT", recorder(&marker))
            .env("CODEX_AUTO_RESUME_TEST_CORE_EXE", "stale"),
    );
    assert_eq!(code, 5);
    assert_eq!(
        text(&marker).trim_end(),
        "install|now#codex-auto-resume.exe"
    );
    let _ = std::fs::remove_dir_all(&root);
}
