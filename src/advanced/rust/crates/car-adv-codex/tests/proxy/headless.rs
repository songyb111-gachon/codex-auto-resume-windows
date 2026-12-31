//! Call-time overrides used by advserve.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

/// INTERRUPT_SECONDS and APP_LOOK_SECONDS as a test has the reference module's patched, as f64 bits (NONE: unpatched).
static INTERRUPT_SET: AtomicU64 = AtomicU64::new(NONE);
static APP_LOOK_SET: AtomicU64 = AtomicU64::new(NONE);
const NONE: u64 = u64::MAX;
/// How a wait on the caller's thread passes (`stop_all`'s): `std::thread::sleep` unless a harness set its own.
static WAITER: OnceLock<fn(std::time::Duration)> = OnceLock::new();

/// **Test seam** (seat proxy5a): the reference module's INTERRUPT_SECONDS and APP_LOOK_SECONDS as a test set them
/// (`setattr(headless, "INTERRUPT_SECONDS", 0.5)`), None where it set none - read where the follower reads them.
pub fn set_timing(interrupt: Option<f64>, app_look: Option<f64>) {
    INTERRUPT_SET.store(interrupt.map_or(NONE, f64::to_bits), Ordering::SeqCst);
    APP_LOOK_SET.store(app_look.map_or(NONE, f64::to_bits), Ordering::SeqCst);
}

fn timing(set: &AtomicU64, constant: f64) -> f64 {
    match set.load(Ordering::SeqCst) {
        NONE => constant,
        bits => f64::from_bits(bits),
    }
}

/// **Test seam** (seat proxy5a): how `stop_all` waits between its looks - a harness whose follower's thread asks the
/// caller's thread back (advserve's pipe) answers those asks there. Set once; the product never sets it.
pub fn set_waiter(waiter: fn(std::time::Duration)) {
    let _ = WAITER.set(waiter);
}

pub(super) fn wait(duration: std::time::Duration) {
    match WAITER.get() {
        Some(waiter) => waiter(duration),
        None => std::thread::sleep(duration),
    }
}

pub(super) fn interrupt() -> f64 {
    timing(&INTERRUPT_SET, super::INTERRUPT_SECONDS)
}

pub(super) fn app_look() -> f64 {
    timing(&APP_LOOK_SET, super::APP_LOOK_SECONDS)
}
