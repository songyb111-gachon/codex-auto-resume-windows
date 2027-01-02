//! `codex-auto-resume-setup.exe`, the standard edition's setup program: Windows GUI subsystem,
//! an `asInvoker` manifest (build.rs). It installs the archive it came in, in its own process (car_bin::setup_main).
#![windows_subsystem = "windows"]

fn main() {
    std::process::exit(car_bin::setup_main("standard", &car_bin::arguments()));
}
