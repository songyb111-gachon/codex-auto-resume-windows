//! `car-install <lock> <script> [switches]`: the native installation as a program, for tests/test_native_install.py. The
//! lock is a test's own (`Local\car-double-...`), and the same variables say where it installs as say it to the script.
fn main() {
    let mut words = std::env::args().skip(1);
    let (Some(lock), Some(script)) = (words.next(), words.next()) else {
        std::process::exit(2);
    };
    if !lock.starts_with("Local\\car-double-") {
        std::process::exit(2);
    }
    let code = car_bin::deploy::contained(
        &car_bin::deploy::Installer::apart(&lock),
        &car_bin::deploy::Call::here(script.into(), words.collect()),
        &mut car_bin::deploy::print,
    );
    std::process::exit(code);
}
