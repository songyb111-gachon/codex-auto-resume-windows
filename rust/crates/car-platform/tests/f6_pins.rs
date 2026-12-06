//! Seat f6one (STANDARDS F6): the PowerShell lines car-platform builds, pinned as they were before the one builder
//! (`pwsh::argv`) and the one lookup (`pwsh::under`) took them over. Nothing is started and nothing is written.

use std::path::Path;

use car_platform::{addremove, pwsh};

/// The Windows folder this machine names, as the lines name it (CI's and this PC's need no tidying).
fn system_root() -> String {
    let root = std::env::var("SystemRoot").expect("SystemRoot is set on Windows");
    assert!(
        !root.contains('/') && !root.ends_with('\\'),
        "a SystemRoot the pin does not cover: {root}"
    );
    root
}

#[test]
fn the_inline_script_line_is_the_one_it_was() {
    assert_eq!(
        pwsh::script_argv(
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
            "Write-Output 'x'"
        ),
        [
            r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "Write-Output 'x'",
        ]
    );
}

#[test]
fn the_apps_entry_uninstall_line_is_the_one_it_was() {
    let shell = format!(
        r"{}\System32\WindowsPowerShell\v1.0\powershell.exe",
        system_root()
    );
    let home = Path::new(r"C:\Example Home\.codex-auto-resume-f6one-pin");
    assert!(!home.exists());
    // quote_all: every argument in double quotes, as the reference's entry has it.
    assert_eq!(
        addremove::uninstall_command(home, false),
        format!(
            r#""{shell}" "-NoLogo" "-NoProfile" "-ExecutionPolicy" "Bypass" "-File" "C:\Example Home\.codex-auto-resume-f6one-pin\uninstall\install.ps1" "-Uninstall""#
        )
    );
    assert_eq!(
        addremove::uninstall_command(home, true),
        format!(
            r#""{shell}" "-NoLogo" "-NoProfile" "-ExecutionPolicy" "Bypass" "-File" "C:\Example Home\.codex-auto-resume-f6one-pin\uninstall\install.ps1" "-Uninstall" "-Silent""#
        )
    );
    let plain = Path::new(r"C:\ExampleUser\.codex-auto-resume-f6one-pin");
    assert_eq!(
        addremove::uninstall_command(plain, true),
        format!(
            r#""{shell}" "-NoLogo" "-NoProfile" "-ExecutionPolicy" "Bypass" "-File" "C:\ExampleUser\.codex-auto-resume-f6one-pin\uninstall\install.ps1" "-Uninstall" "-Silent""#
        )
    );
}

#[test]
fn the_scripts_shell_is_under_the_system_folder() {
    let want = Path::new(&system_root())
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe");
    assert_eq!(pwsh::executable(), want.is_file().then_some(want));
}
