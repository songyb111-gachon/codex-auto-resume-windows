//! Stand-alone program. W4b supplies the resource and the three archive constants.
#![forbid(unsafe_code)]
#![windows_subsystem = "windows"]

fn main() {
    let code = std::panic::catch_unwind(|| {
        let guarded = car_platform::setup::system32_only();
        car_machine::stack::run_deep(move || {
            car_installer::carrier::entry(guarded, car_installer::live::setup)
        })
    })
    .unwrap_or(1);
    std::process::exit(code);
}
