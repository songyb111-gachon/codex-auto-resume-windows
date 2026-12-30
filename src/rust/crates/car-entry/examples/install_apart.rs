//! `car_install` under the lock the request's first line names, for tests/test_native_install.py: this PC's own lock is
//! never taken by a proof.
use car_install::{Said, answer, bytes};

/// # Safety
/// As `car_install`.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn car_install_apart(
    request: *const u8,
    length: usize,
    said: Option<Said>,
) -> i32 {
    // SAFETY: the caller's promise.
    let request = unsafe { bytes(request, length) };
    let end = request.iter().position(|b| *b == b'\n').unwrap_or(0);
    match std::str::from_utf8(&request[..end]) {
        Ok(lock) if lock.starts_with("Local\\car-double-") => answer(
            &car_bin::deploy::Installer::apart(lock),
            &request[end + 1..],
            said,
        ),
        _ => car_bin::USAGE,
    }
}
