//! `codex-auto-resume-setup.exe`, the advanced edition's setup program: Windows GUI subsystem,
//! an `asInvoker` manifest (build.rs). It installs the archive it came in, in its own process (car_bin::setup_main).
#![windows_subsystem = "windows"]

fn main() {
    std::process::exit(car_bin::setup_main("advanced", &car_bin::arguments()));
}
