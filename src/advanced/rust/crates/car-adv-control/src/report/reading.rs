//! `ownreport/reading.py` (core's, which the advanced report reads through): car-control's `ownreport::reading`, the
//! one port of it. Integration 8 folded S7.3c's copy into car-control: the functions `records.py` imports take the home's
//! `Paths`, the local clock and the watcher's report ([`WatcherView`], the seam S3.3's `compatio.reader_view` fills) as
//! arguments there, so no `Control` is needed here; this module re-exports them under the name `report/` uses.

pub use car_control::ownreport::reading::*;

use super::github::{Answer, Call, GhError, RunError, Runner};
use crate::vocabulary::ReportRefusal;

pub(super) fn pause_reason(paused: Option<bool>) -> Option<ReportRefusal> {
    match paused {
        None => Some(ReportRefusal::StateUnreadable),
        Some(true) => Some(ReportRefusal::Paused),
        Some(false) => None,
    }
}

/// Asked before every question to GitHub: the first `Err` ends them.
pub(super) type Stop<'a> = dyn Fn() -> Result<(), GhError> + Sync + 'a;

pub(super) struct Guard<'a> {
    pub(super) runner: &'a dyn Runner,
    pub(super) stop: &'a Stop<'a>,
}
impl Runner for Guard<'_> {
    fn run(&self, call: &Call) -> Result<Answer, RunError> {
        (self.stop)().map_err(RunError::Stopped)?;
        self.runner.run(call)
    }
}

#[test]
fn a_pause_after_auth_prevents_the_next_request() {
    use super::github::GhSession;
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Auth(AtomicUsize);
    impl Runner for Auth {
        fn run(&self, _: &Call) -> Result<Answer, RunError> {
            self.0.fetch_add(1, Ordering::Relaxed);
            Ok((0, String::new(), String::new()))
        }
    }
    let auth = Auth(AtomicUsize::new(0));
    let paused = || GhError::Refused(ReportRefusal::Paused);
    let stop = || match auth.0.load(Ordering::Relaxed) {
        0 => Ok(()),
        _ => Err(paused()),
    };
    let guard = Guard {
        runner: &auth,
        stop: &stop,
    };
    let client = GhSession {
        exe: "stub".into(),
        cwd: ".".into(),
        runner: &guard,
    };
    client.run(&["auth"], None).unwrap();
    assert_eq!(client.run(&["user"], None), Err(paused()));
    assert_eq!(auth.0.load(Ordering::Relaxed), 1);
}
