//! The Rust lane's guards for the calls that reach the world outside a test (seat coreport2, in seat corefix's
//! pattern): a power action of this PC (`powerdown::act`: sleep, hibernate, shut down) and a window or program the
//! notification's buttons start (`handover::hand_over`, `SystemStarter::start_inheriting_nothing`: the Dashboard, the
//! advanced edition's chat).
//!
//! A Python test stands in for these with patches (`tray.open_dashboard`, `subprocess.Popen`, `win.powerdown`), which a
//! Rust process the suite starts (tests/rustdiff/shim.py's car-core-stub) cannot see - as `winreg` was not seen on
//! 2026-11-29, when such a run wrote this PC's real protocol handler. So where [`NO_REAL_POWER`] or [`NO_REAL_LAUNCH`] is
//! set (to anything not empty) the call is refused, and where it names an absolute file, one line saying what would have
//! been done is appended to it:
//!
//! * `power\t<action>` - `act` answers false (as for a refused action), nothing is asked of Windows;
//! * `hand_over\t<exe>\t<page>\t<row>` - no window is asked to come forward (`hand_over` answers false: no window took
//!   it);
//! * `start\t<command line>` - nothing is started. `SystemStarter::start_inheriting_nothing` (the Dashboard's and the
//!   chat's opener) answers as a started program with pid 0, as a test's `subprocess.Popen` stand-in answers;
//!   `SystemStarter::start_detached` (every start that outlives its caller: the watcher from `start-watcher`, the
//!   Dashboard's Start and setup, the Dashboard after setup, the launcher's child and relaunch, the link handler's
//!   core, MW's helper) and `SystemStarter::launch` (a card's link through explorer.exe) answer the refusal as an
//!   `OSError` ([`LAUNCH_REFUSED`]): no process can be answered in their place (seat guardfix, REVIEW-gate2 FIX 1).
//!
//! Not guarded, on purpose: `SystemStarter::start` / `start_guarded` and `Starter::run` - the helpers a caller waits
//! for or whose streams it holds (Codex's engine and app server, PowerShell, the MCP and hook launchers' relay of the
//! core, the setup's installer, car-legacy's start, the install test's double), which a Rust-lane test must still be
//! able to start (the real-engine guard keeps this PC's Codex out of them; the toast's PowerShell has its own guard).
//!
//! `CAR_NO_POWER_ACTION` (powerdown's own switch, the suite's for every Rust process) still refuses on its own; this one
//! also records.

use std::io::Write;
use std::path::PathBuf;

/// The power-action guard: set, `powerdown::act` does nothing and records the action.
pub const NO_REAL_POWER: &str = "CAR_NO_REAL_POWER";
/// The launch guard: set, the Dashboard's hand-over and every start of a program of ours do nothing and are recorded.
pub const NO_REAL_LAUNCH: &str = "CAR_NO_REAL_LAUNCH";
/// The text of the `OSError` a start refused by [`NO_REAL_LAUNCH`] answers.
pub const LAUNCH_REFUSED: &str =
    "refused: CAR_NO_REAL_LAUNCH is set, so no program of ours is started here";

/// Whether `variable` is set here; where it names an absolute file, `line` is appended to it.
fn refused(variable: &str, line: &str) -> bool {
    let Some(record) = std::env::var_os(variable).filter(|value| !value.is_empty()) else {
        return false;
    };
    let record = PathBuf::from(record);
    if record.is_absolute()
        && let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&record)
    {
        let _ = file.write_all(format!("{line}\n").as_bytes());
    }
    true
}

/// Whether a power action is refused here (and recorded).
pub fn power_refused(action: &str) -> bool {
    refused(NO_REAL_POWER, &format!("power\t{action}"))
}

/// Whether asking an open window of `exe` to come forward is refused here (and recorded).
pub fn hand_over_refused(exe: &str, page: Option<&str>, row: Option<&str>) -> bool {
    refused(
        NO_REAL_LAUNCH,
        &format!(
            "hand_over\t{exe}\t{}\t{}",
            page.unwrap_or(""),
            row.unwrap_or("")
        ),
    )
}

/// Whether starting `argv` (a window of ours) is refused here (and recorded).
pub fn launch_refused(argv: &[String]) -> bool {
    refused(
        NO_REAL_LAUNCH,
        &format!("start\t{}", crate::cmdline::list2cmdline(argv)),
    )
}
