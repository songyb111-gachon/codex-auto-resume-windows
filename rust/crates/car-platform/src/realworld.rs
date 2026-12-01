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
//! * `start\t<command line>` - nothing is started, and the start answers as a started program with pid 0, as a
//!   test's `subprocess.Popen` stand-in answers.
//!
//! `CAR_NO_POWER_ACTION` (powerdown's own switch, the suite's for every Rust process) still refuses on its own; this one
//! also records.

use std::io::Write;
use std::path::PathBuf;

/// The power-action guard: set, `powerdown::act` does nothing and records the action.
pub const NO_REAL_POWER: &str = "CAR_NO_REAL_POWER";
/// The launch guard: set, the Dashboard's hand-over and the start of a window of ours do nothing and are recorded.
pub const NO_REAL_LAUNCH: &str = "CAR_NO_REAL_LAUNCH";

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
